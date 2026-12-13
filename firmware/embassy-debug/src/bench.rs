//! Unattended C153 diagnostics. Results stay in RAM for CDC replays.

use core::cell::{Cell, RefCell};
use core::fmt::{self, Write};
use core::future::pending;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_futures::select::select;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::CriticalSectionMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use esp_hal::gpio::{Flex, Input};
use esp_hal::rtc_cntl::sleep::{LightSleep, LowPower, RtcSleepConfig};
use esp_hal::rtc_cntl::{wakeup_cause, WakeupSource};
use m5stack_papermono_lite::display::OtpRefresh;
use m5stack_papermono_lite::{addresses, ioe1, pmic};
use papermono_log::LOG_PREFIX;

use crate::{bench_gate, ioe, lora, panel, touch_bus};

/// Number of timed light sleeps in each of the two retention states.
const SLEEP_TRIALS: u8 = 5;
/// RTC alarm interval measured against the HAL monotonic clock.
const SLEEP_PERIOD: esp_hal::time::Duration = esp_hal::time::Duration::from_millis(250);
/// Awake time between RTC trials so tasks and the CDC peripheral can run.
const SLEEP_SPACING: Duration = Duration::from_millis(50);
/// Software budget for one SX1262 passive receive window.
const LORA_WINDOW: Duration = Duration::from_secs(5);
/// Time to poll the isolated touch-stop guard before intentionally dropping it.
const GUARD_CANCEL_DELAY: Duration = Duration::from_millis(10);
/// Room for all scheduled phases and failed attempts in a single boot.
const MAX_RECORDS: usize = 32;
/// Length of one phase line including BUSY timeout or transport error details.
const RECORD_BYTES: usize = 160;

/// One formatted CDC result. Only diagnostic measurements go into this cache.
#[derive(Clone, Copy)]
struct Record {
    bytes: [u8; RECORD_BYTES],
    len: usize,
}

impl Record {
    /// Creates an empty stack buffer for one phase report.
    const fn new() -> Self {
        Self {
            bytes: [0; RECORD_BYTES],
            len: 0,
        }
    }

    /// Returns the UTF-8 written by the formatter.
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
}

impl Write for Record {
    /// Appends a complete UTF-8 fragment, reporting insufficient capacity.
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let end = self.len + value.len();
        let slot = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        slot.copy_from_slice(value.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// Results indexed in publication order. The mutex protects the producer tasks
/// from the heartbeat reader. CDC output happens outside the critical section.
static RECORDS: CriticalSectionMutex<RefCell<([Record; MAX_RECORDS], usize)>> =
    CriticalSectionMutex::new(RefCell::new(([Record::new(); MAX_RECORDS], 0)));

/// Set when the Wi-Fi manager has restored its normal idle state or has failed.
static FINISHED: AtomicBool = AtomicBool::new(false);

/// Coordinates coexistence initialization before Wi-Fi starts its scan.
static BLE_INIT: Signal<CriticalSectionRawMutex, bool> = Signal::new();

/// Allow Wi-Fi to proceed once the BLE controller constructor has returned.
pub(crate) fn ble_initialized(ok: bool) {
    BLE_INIT.signal(ok);
}

/// Report the controller result and let Wi-Fi proceed independently on error.
pub(crate) async fn wait_for_ble() {
    let ok = BLE_INIT.wait().await;
    record(format_args!("phase=ble_init ok={}", u8::from(ok)));
}

/// Read the build opt-in and the model identified by system I2C.
pub(crate) fn enabled() -> bool {
    bench_gate::enabled(true, option_env!("PAPERMONO_BENCH"), crate::board::model())
}

/// Keeps the UI on the BLE card until the unattended SoftAP phase ends.
pub(crate) fn active() -> bool {
    enabled() && !FINISHED.load(Ordering::Acquire)
}

/// Emit a phase immediately and store a copy for USB reconnects without reset.
pub(crate) fn record(result: fmt::Arguments<'_>) {
    let mut line = Record::new();
    if line.write_fmt(result).is_err() {
        esp_println::println!("{LOG_PREFIX}: bench result=record_overflow");
        return;
    }
    RECORDS.lock(|cell| {
        let (lines, count) = &mut *cell.borrow_mut();
        if let Some(slot) = lines.get_mut(*count) {
            *slot = line;
            *count += 1;
        }
    });
    esp_println::println!("{LOG_PREFIX}: bench {}", line.as_str());
}

/// Replay available results alongside the regular ten-second USB banner.
pub(crate) fn replay() {
    let len = RECORDS.lock(|cell| cell.borrow().1);
    for index in 0..len {
        let line = RECORDS.lock(|cell| cell.borrow().0[index]);
        esp_println::println!("{LOG_PREFIX}: bench {}", line.as_str());
    }
}

/// Publish the final Wi-Fi totals and return presentation to the regular UI.
pub(crate) fn finish(result: &str, elapsed_ms: u64, requests: u32) {
    record(format_args!(
        "phase=done result={result} hotspot_ms={elapsed_ms} requests={requests}"
    ));
    FINISHED.store(true, Ordering::Release);
}

/// Report one normal SSD1677 paint after the driver has verified all required
/// GPIO18 BUSY edges. Monochrome full is the two-activation OTP sequence.
pub(crate) fn panel_paint(scene: &str, started: Instant, result: &Result<(), panel::PanelError>) {
    let elapsed_ms = started.elapsed().as_millis();
    match result {
        Ok(()) => {
            let stamp = panel::last().expect("a complete paint publishes an OTP stamp");
            let pulses = if stamp.mode == OtpRefresh::MonoFull.title() {
                2
            } else {
                1
            };
            record(format_args!(
                "phase=panel scene={scene} result=ok mode={} busy_pulses={pulses} elapsed_ms={elapsed_ms}",
                stamp.mode
            ));
        }
        Err(error) => record(format_args!(
            "phase=panel scene={scene} result=error elapsed_ms={elapsed_ms} error={error:?}"
        )),
    }
}

/// Read the expander's sampled EPD_VDD_ENABLE and compare M5PM1 PWM0
/// registers with the commanded duty. These are digital I2C readbacks.
pub(crate) fn lamp(i2c: &mut ioe::SysI2c, stage: &str) {
    let epd_vdd = ioe::read_input(i2c, ioe1::EPD_VDD_ENABLE)
        .ok()
        .map(u8::from);
    let pwm = (|| {
        let mut pm1 = m5stack_papermono_lite::m5pm1::M5pm1::new(i2c, addresses::M5PM1);
        Ok::<_, esp_hal::i2c::master::Error>((
            pm1.read_at(pmic::PWM0_L)?,
            pm1.read_at(pmic::PWM0_HC)?,
        ))
    })()
    .ok();
    let duty = touch_bus::last_lamp();
    let readback_ok = duty
        .zip(pwm)
        .is_some_and(|(duty, pwm)| pmic::pwm0_bytes(duty) == pwm);
    record(format_args!(
        "phase=lamp stage={stage} duty={duty:?} pwm_ok={} epd_vdd={epd_vdd:?}",
        u8::from(readback_ok)
    ));
}

/// Run five light sleeps with only the ESP32-S3 RTC timer enabled. Retention
/// is selected by the caller's HAL setup. Disarm the standing RTC alarm after
/// every try so it cannot interrupt the interactive wake path.
pub(crate) async fn sleep_trials(lpwr: &mut LowPower<'static>, retention: &str) {
    for trial in 1..=SLEEP_TRIALS {
        let started = esp_hal::time::Instant::now();
        lpwr.set_wakeup_deadline(started + SLEEP_PERIOD);
        let result = lpwr.sleep_light(RtcSleepConfig::default());
        let elapsed_us = started.elapsed().as_micros();
        let cause = wakeup_cause();
        lpwr.clear_wakeup_deadline();
        let wake = match result {
            LightSleep::Refused => "refused",
            LightSleep::Ended if cause.iter().eq([WakeupSource::Timer]) => "timer",
            LightSleep::Ended if cause.is_empty() => "none",
            LightSleep::Ended => "other",
        };
        let overshoot_us = elapsed_us as i64 - SLEEP_PERIOD.as_micros() as i64;
        record(format_args!(
            "phase=sleep retention={retention} trial={trial} wake={wake} elapsed_us={elapsed_us} overshoot_us={overshoot_us}"
        ));
        Timer::after(SLEEP_SPACING).await;
    }
}

/// Exercise passive SX1262 receive and one channel sweep. The two sessions
/// finish their chip commands and await shutdown before sampling GPIO4 and
/// GPIO21. Only the standalone GPIO4 guard future is cancelled.
pub(crate) async fn lora(
    i2c: &mut ioe::SysI2c,
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    tp: &mut Flex<'static>,
) {
    let started = Instant::now();
    let rx = match lora::listen_rx_for(i2c, btn_a, btn_b, tp, LORA_WINDOW, false).await {
        Ok(Some(_)) => "packet",
        Ok(None) => "no_packet",
        Err(lora::ListenError::Unavailable) => "unavailable",
        Err(lora::ListenError::SessionFailed) => "failed",
    };
    report_lora(tp, "lora_rx", rx, started).await;

    let started = Instant::now();
    let sweep = {
        let touch_irq = lora::arm_touch_stop(tp);
        lora::run_scan_sweep(i2c, btn_a, btn_b, &touch_irq, false).await
    };
    lora::set_scanning(false);
    report_lora(
        tp,
        "lora_sweep",
        if sweep { "ok" } else { "incomplete" },
        started,
    )
    .await;

    let armed = Cell::new(false);
    let guard = async {
        let touch_irq = lora::arm_touch_stop(tp);
        armed.set(touch_irq.is_listening());
        pending::<()>().await;
        drop(touch_irq);
    };
    select(guard, Timer::after(GUARD_CANCEL_DELAY)).await;
    record(format_args!(
        "phase=gpio4_cancel armed={} listening={} pending={} level={}",
        u8::from(armed.get()),
        u8::from(tp.is_listening()),
        u8::from(tp.is_interrupt_set()),
        u8::from(tp.is_high())
    ));
}

/// Capture the parked radio and GPIO4 interrupt state for the completed phase.
async fn report_lora(tp: &Flex<'static>, phase: &str, result: &str, started: Instant) {
    let (busy, parked) = lora::parked_status().await;
    record(format_args!(
        "phase={phase} result={result} elapsed_ms={} parked={} sx_busy={busy:?} gpio4_listening={} gpio4_pending={} gpio4_level={}",
        started.elapsed().as_millis(), u8::from(parked), u8::from(tp.is_listening()),
        u8::from(tp.is_interrupt_set()), u8::from(tp.is_high())
    ));
}
