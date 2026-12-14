//! Background heartbeat, telemetry emission, and periodic banner reporting task.
//!
//! # Architecture & Responsibilities
//! This module runs as an autonomous Embassy asynchronous task (`run`), driving the
//! periodic telemetry streams that mirror the [`simple-debug`] protocol:
//!
//! - **Button Polling & Edge Telemetry (50 ms)**: If the interactive UI is disabled,
//!   this task directly samples tactile buttons `GPIO2` and `GPIO3` and emits edge events.
//!   When the interactive UI is active, the UI task owns those pins, and this task reads
//!   the lock-free atomic mirrors in [`crate::share`].
//! - **Liveness Heartbeat (1 Hz)**: Emits `heartbeat` lines displaying instantaneous
//!   button states.
//! - **Periodic Metadata Banner (10 s)**: Emits `hello`, `git`, and comprehensive `gpio`
//!   logic levels, plus reprinting cached peripheral statuses:
//!   - Leftover unassigned radio pins on Lite hardware (`leftover`).
//!   - Wi-Fi and BLE discovery counts (`wifi`, `ble`).
//!   - I2C peripheral discovery matrix (`i2c`).
//!   - IP2315 battery charger telemetry (`charge`).
//!   - Frontlight LED PWM duty cycle (`lamp`).
//!   - PDM microphone energy metrics (`mic`).
//!   - E-paper panel refresh waveform and geometry stamps (`panel`).
//!   - Active UI card scene (`scene`).

use embassy_time::{Duration, Instant, Timer};
use esp_hal::gpio::{Flex, Input};
use papermono_log::{
    Edge, GpioSample, Hello, LeftoverSample, Snapshot, HEARTBEAT_PERIOD_MS, HELLO_PERIOD_MS,
    POLL_PERIOD_MS,
};

use crate::cdc;
use crate::timing::{cdc_timestamp, PeriodicDeadline};

/// Peripheral input pins passed to the heartbeat worker.
///
/// Pins marked as `Option` are set to `None` when the interactive UI task
/// takes ownership of them, falling back to shared atomic state.
pub struct Inputs {
    /// Tactile BUTTON A (`GPIO2` / UP).
    pub btn_a: Option<Input<'static>>,
    /// Tactile BUTTON B (`GPIO3` / DOWN).
    pub btn_b: Option<Input<'static>>,
    /// PMIC boot mode output (`GPIO0`).
    pub boot: Input<'static>,
    /// PMIC interrupt line (`GPIO1`).
    pub pmic_irq: Input<'static>,
    /// FT6336G capacitive touch interrupt (`GPIO4`).
    pub tp: Option<Flex<'static>>,
    /// M5IOE1 I/O expander interrupt (`GPIO7`).
    pub ioe: Input<'static>,
    /// SSD1677 e-paper busy flag (`GPIO18`).
    pub busy: Option<Input<'static>>,
    /// Leftover LoRa IRQ pin on Lite (`GPIO5`).
    pub lora_irq: Input<'static>,
    /// Leftover NFC IRQ pin on Lite (`GPIO6`).
    pub nfc_irq: Input<'static>,
    /// Leftover SX1262 BUSY pin on Lite (`GPIO21`).
    pub sx_busy: Option<Input<'static>>,
}

/// Helper function to read either a directly owned hardware pin or fall back to an atomic mirror.
fn pin_or_shared(pin: Option<&Input<'static>>, shared: bool) -> bool {
    if let Some(p) = pin {
        return p.is_high();
    }
    shared
}

/// Main telemetry polling and emission loop running as an Embassy background task.
#[embassy_executor::task]
pub async fn run(pins: Inputs, hello: Hello) {
    let Inputs {
        btn_a,
        btn_b,
        boot,
        pmic_irq,
        tp,
        ioe,
        busy,
        lora_irq,
        nfc_irq,
        sx_busy,
    } = pins;
    let started = Instant::now();
    let mut banner = PeriodicDeadline::new(HELLO_PERIOD_MS, 0);
    let mut heartbeat = PeriodicDeadline::new(HEARTBEAT_PERIOD_MS, 0);
    let mut prev_a = pin_or_shared(btn_a.as_ref(), true);
    let mut prev_b = pin_or_shared(btn_b.as_ref(), true);
    #[cfg(feature = "touch")]
    let mut prev_tp = tp.as_ref().is_none_or(Flex::is_high);

    loop {
        let elapsed = Instant::now().duration_since(started);
        let elapsed_ms = elapsed.as_millis();

        // Read shared atomic mirrors if the UI task owns the physical pins.
        #[cfg(feature = "panel")]
        let shared_a = crate::share::BTN_A.load(core::sync::atomic::Ordering::Relaxed);
        #[cfg(feature = "panel")]
        let shared_b = crate::share::BTN_B.load(core::sync::atomic::Ordering::Relaxed);
        #[cfg(feature = "panel")]
        let shared_tp = crate::share::TP.load(core::sync::atomic::Ordering::Relaxed);
        #[cfg(feature = "panel")]
        let shared_busy = crate::share::BUSY.load(core::sync::atomic::Ordering::Relaxed);
        #[cfg(not(feature = "panel"))]
        let shared_a = true;
        #[cfg(not(feature = "panel"))]
        let shared_b = true;
        #[cfg(not(feature = "panel"))]
        let shared_tp = true;
        #[cfg(not(feature = "panel"))]
        let shared_busy = false;

        let now_a = pin_or_shared(btn_a.as_ref(), shared_a);
        let now_b = pin_or_shared(btn_b.as_ref(), shared_b);
        let now_tp = tp.as_ref().map_or(shared_tp, Flex::is_high);
        let now_busy = pin_or_shared(busy.as_ref(), shared_busy);
        let ui = btn_a.is_none();

        #[cfg(feature = "touch")]
        {
            if now_tp != prev_tp {
                cdc::touch(&crate::touch_bus::empty_touch(now_tp));
                prev_tp = now_tp;
            }
        }
        // If the UI is not running, handle button edges and trigger audio test on button press.
        if !ui && (now_a != prev_a || now_b != prev_b) {
            cdc::edge(&Edge {
                t_ms: cdc_timestamp(elapsed_ms),
                btn_a: (now_a != prev_a).then_some((prev_a, now_a)),
                btn_b: (now_b != prev_b).then_some((prev_b, now_b)),
            });
            // When interactive UI is disabled, BUTTON A press edge triggers the audio tone
            // test immediately; when UI is active, BUTTON A requires a 1 s hold to distinguish
            // tone requests from card-previous navigation taps.
            if prev_a && !now_a {
                #[cfg(feature = "mic")]
                crate::mic::ask_tone();
            }
            prev_a = now_a;
            prev_b = now_b;
        } else if ui {
            prev_a = now_a;
            prev_b = now_b;
        }

        // 10-second periodic banner emission.
        if banner.take_due(elapsed_ms) {
            cdc::hello(&Hello {
                t_s: cdc_timestamp(elapsed.as_secs()),
                ..hello
            });
            cdc::git();
            cdc::gpio(&GpioSample {
                boot: boot.is_high(),
                pmic_irq: pmic_irq.is_high(),
                tp: now_tp,
                ioe: ioe.is_high(),
                busy: now_busy,
            });
            cdc::leftover(&LeftoverSample {
                lora_irq: lora_irq.is_high(),
                nfc_irq: nfc_irq.is_high(),
                sx_busy: sx_busy.as_ref().map(|p| p.is_high()).unwrap_or(false),
            });
            #[cfg(feature = "radio")]
            if let Some(n) = crate::radio::last_wifi() {
                cdc::wifi(n);
            }
            #[cfg(feature = "radio")]
            if let Some(n) = crate::radio::last_ble() {
                cdc::ble(n);
            }
            #[cfg(feature = "touch")]
            if let Some(sample) = crate::touch_bus::last_i2c() {
                cdc::i2c(&sample);
            }
            #[cfg(all(feature = "touch", feature = "c153"))]
            if let Some(nfc) = crate::touch_bus::last_nfc() {
                cdc::nfc(&nfc);
            }
            #[cfg(all(feature = "touch", feature = "c153"))]
            crate::lora::report_boot();
            #[cfg(feature = "touch")]
            if let Some(sample) = crate::touch_bus::last_charge() {
                cdc::charge(&sample);
            }
            #[cfg(feature = "touch")]
            cdc::touch(&crate::touch_bus::empty_touch(now_tp));
            #[cfg(feature = "touch")]
            crate::touch_bus::report_boot_lamp();
            #[cfg(feature = "touch")]
            if let Some(duty) = crate::touch_bus::last_lamp() {
                cdc::lamp(duty);
            }
            #[cfg(feature = "mic")]
            if let Some(sample) = crate::mic::last() {
                cdc::mic(&sample);
            }
            #[cfg(feature = "panel")]
            if let Some(stamp) = crate::panel::last() {
                cdc::panel(&stamp);
            }
            #[cfg(feature = "panel")]
            if let Some(scene) = crate::share::last_scene() {
                cdc::scene(scene);
            }
            #[cfg(feature = "bench")]
            crate::bench::replay();
        }

        // 1-second periodic liveness heartbeat.
        if heartbeat.take_due(elapsed_ms) {
            cdc::heartbeat(&Snapshot {
                t_s: cdc_timestamp(elapsed.as_secs()),
                btn_a: now_a,
                btn_b: now_b,
            });
        }

        // Yield between input samples. Reporting deadlines use the sampled
        // clock so time spent in other tasks counts toward them.
        Timer::after(Duration::from_millis(POLL_PERIOD_MS.into())).await;
    }
}
