//! C153 Stamp LoRa-1262 diagnostics. The board's SPI3, M5PM1 G2 rail,
//! M5IOE1 PYG10 reset and PYG2 antenna controls are described by the official
//! PinMap and the [M5PaperMono-UserDemo LoRa HAL](https://github.com/m5stack/M5PaperMono-UserDemo/blob/main/main/hal/hal_lora.cpp).
//! GPIO21 BUSY and SPI commands yield cooperatively. System I2C is lent only
//! for startup, shutdown and mandatory antenna verification before every TX.

use core::cell::Cell;
#[cfg(feature = "panel")]
use core::mem::DropGuard;
use embassy_sync::blocking_mutex::CriticalSectionMutex;
use embassy_time::{Duration, Instant, Timer};
#[cfg(feature = "panel")]
use esp_hal::gpio::{Event, Flex};
use esp_hal::gpio::{Input, Output};
use esp_hal::spi::master::Spi;
use m5stack_papermono::lora::{
    self, AntennaCheck, AntennaFailure, CheckPhase, ChipMode, PacketStatus, RadioContext,
    RadioHooks, RadioStatus, ReceivePoll, SessionError, StartupFailure, Sx1262, SxError,
    CAL_IMG_902_MHZ, CAL_IMG_928_MHZ, IRQ_ALL, IRQ_CRC_ERR, IRQ_HEADER_ERR, IRQ_RX_DONE,
    IRQ_TIMEOUT, IRQ_TX_DONE, MESHCORE_FREQ_HZ, MESHCORE_SYNC_WORD, OCP_60_MA, PACKET_TYPE_LORA,
    PA_DEVICE_SEL_SX1262, PA_DUTY_CYCLE_14DBM, PA_HP_MAX_14DBM, PA_LUT_DEFAULT, RAMP_40_US,
    REGULATOR_LDO, RX_CONTINUOUS, STDBY_CONFIG_RC, TCXO_CTRL_3_0V, TCXO_DEFAULT_DELAY_TICKS,
};
use papermono_log::{LoraFailure, LoraPhase, LoraStatusSample};
use rand_chacha::rand_core::{Rng, SeedableRng};
use rand_chacha::ChaCha12Rng;

use crate::ioe;
use crate::meshcore::{self, AdvertClock, Mode, Peers, Replay, Trace, TraceToken, FRAME_BYTES};

/// MeshCore Listen and Test windows are bounded to one minute.
pub(crate) const WINDOW: Duration = Duration::from_secs(60);
/// Maximum wait for each host opt-in direct ping, within the test window.
const PING_WAIT: Duration = Duration::from_secs(3);
/// Cooperative spacing for RX and TX IRQ polls on SPI3.
const RX_POLL: Duration = Duration::from_millis(10);
/// Allow oscillator, PA ramp and IRQ latency beyond calculated TX airtime.
const TX_MARGIN_MS: u64 = 50;
/// SX1262 RTC steps per ms, catalog sx1262 §13.1.4 “SetTx”.
const RTC_TICKS_PER_MS: u32 = 64;
/// Shared TX and RX FIFO base for the SX1262's half-duplex modem.
const FIFO_BASE: u8 = 0;
/// Retain the existing +14 dBm PA command. This is not the radiated power.
const TX_POWER_DBM: i8 = 14;

/// One operation failure with a stable CDC token and the displayable reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fault {
    /// SPI3 command, lifecycle hook, or session step at which the fault occurred.
    pub(crate) operation: &'static str,
    /// Why that step failed, in the firmware's control or transport vocabulary.
    pub(crate) reason: &'static str,
    /// Original GetStatus byte, when the chip replied with an invalid status.
    raw: Option<u8>,
    /// Transport or status failures that may retry after confirmed shutdown.
    transient: bool,
}

impl Fault {
    /// Construct a local session error, with no raw SX1262 status available.
    const fn new(operation: &'static str, reason: &'static str, transient: bool) -> Self {
        Self {
            operation,
            reason,
            raw: None,
            transient,
        }
    }

    /// Keep SPI and BUSY failures distinct when explaining an SX1262 operation.
    fn chip(operation: &'static str, error: ChipError) -> Self {
        let (reason, transient) = match error {
            SxError::Spi(_) => ("spi", true),
            SxError::Busy(_) => ("busy_input", true),
            SxError::BusyTimeout => ("busy_timeout", true),
            SxError::InvalidParam => ("invalid_param", false),
            SxError::Upstream(_) => ("chip_command", true),
            SxError::UnsupportedCommand => ("unsupported_command", false),
            SxError::ContextRequired => ("context_required", false),
        };
        Self::new(operation, reason, transient)
    }

    /// Emit a named diagnostic immediately. A separate cached result is replayed at boot intervals.
    fn log(self, attempt: u8) {
        crate::cdc::line(format_args!(
            "lora_fault operation={} reason={} attempt={attempt} raw={:?}",
            self.operation, self.reason, self.raw
        ));
    }
}

/// Discovery evidence kept for CDC monitors that attach after startup.
#[derive(Clone, Copy)]
struct BootReport {
    /// Final probe outcome, including an invalid RC status or shutdown failure.
    result: Result<RadioStatus, Fault>,
    /// One initial attempt and, on a transient error, one verified retry.
    attempts: u8,
    /// Original transient failure when the boot probe recovered on retry.
    first_fault: Option<Fault>,
    /// Whether the shutdown controls were confirmed after the probe.
    parked: bool,
}

/// Last boot result and current session fault. No mutex spans a peripheral await.
static BOOT_REPORT: CriticalSectionMutex<Cell<Option<BootReport>>> =
    CriticalSectionMutex::new(Cell::new(None));
/// Visible failure retained until a new session starts safely or the board reboots.
static LAST_FAULT: CriticalSectionMutex<Cell<Option<Fault>>> =
    CriticalSectionMutex::new(Cell::new(None));

/// Physical SPI3 nets are initialized only after detecting C153.
struct LoraHardware {
    /// Blocking ownership at rest, leased in async mode for each session.
    spi: Option<Spi<'static, esp_hal::Blocking>>,
    /// SPI3 NSS retained so ExclusiveDevice can recover it high after cancellation.
    nss: Output<'static>,
    /// GPIO21 SX1262 BUSY as a floating input.
    busy: Input<'static>,
}

/// Boot-local protocol state with no filesystem, NVS or external RAM dependency.
struct Protocol {
    /// Signing identity from the ESP32-S3 hardware entropy source.
    key: ed25519_dalek::SigningKey,
    /// Boot UTC estimate as refined by the host.
    clock: AdvertClock,
    /// Crypto RNG seeded independently of the signing key.
    rng: ChaCha12Rng,
    /// Recently heard and verified peer keys.
    peers: Peers,
    /// Correlations already answered in the currently active window.
    replay: Replay,
}

/// SPI3 and protocol state are always borrowed through a single session slot.
struct Module {
    /// Board and chip I/O.
    hw: LoraHardware,
    /// MeshCore observations and test identity.
    protocol: Protocol,
    /// True until a shutdown has been confirmed following a startup attempt.
    needs_cleanup: bool,
}

/// One SX1262 owner at a time. Each caller awaits the complete rail lifecycle.
static MODULE: embassy_sync::mutex::Mutex<
    embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex,
    Option<Module>,
> = embassy_sync::mutex::Mutex::new(None);

/// Register the physical C153 SPI3 peripheral and initialize the test identity.
/// Only the RAM-backed protocol state retains these keys.
pub(crate) async fn init_hardware(
    spi: Spi<'static, esp_hal::Blocking>,
    nss: Output<'static>,
    busy: Input<'static>,
    mut key_seed: [u8; 32],
    rng_seed: [u8; 32],
) {
    let epoch = env!("PAPERMONO_SOURCE_EPOCH")
        .parse()
        .expect("validated source epoch");
    let mut rng = ChaCha12Rng::from_seed(rng_seed);
    let key = loop {
        let candidate = ed25519_dalek::SigningKey::from_bytes(&key_seed);
        // MeshCore's companion identity generator reserves these prefixes.
        if !matches!(candidate.verifying_key().as_bytes()[0], 0x00 | 0xff) {
            break candidate;
        }
        rng.fill_bytes(&mut key_seed);
    };
    *MODULE.lock().await = Some(Module {
        hw: LoraHardware {
            spi: Some(spi),
            nss,
            busy,
        },
        protocol: Protocol {
            key,
            clock: AdvertClock::new(epoch),
            rng,
            peers: Peers::new(),
            replay: Replay::new(),
        },
        needs_cleanup: false,
    });
}

/// Current fault for both MeshCore cards.
#[cfg(feature = "panel")]
pub(crate) fn fault() -> Option<Fault> {
    LAST_FAULT.lock(|cell| cell.get())
}

/// Whether the boot probe could park an operational SX1262.
pub(crate) fn boot_available() -> bool {
    BOOT_REPORT
        .lock(|cell| cell.get())
        .is_some_and(|probe| probe.result.is_ok() && probe.parked)
}

/// Replay the initial discovery result with the regular CDC heartbeat. The
/// existing lora line remains available for tools expecting raw status bits.
pub(crate) fn report_boot() {
    let Some(boot) = BOOT_REPORT.lock(|cell| cell.get()) else {
        return;
    };
    match boot.result {
        Ok(status) => {
            crate::cdc::lora(&LoraStatusSample {
                ack: true,
                raw: status.raw,
                mode: (status.raw >> 4) & 7,
                cmd: (status.raw >> 1) & 7,
            });
            if let Some(first) = boot.first_fault {
                crate::cdc::line(format_args!(
                    "lora_boot result=recovered attempts={} parked={} operation={} reason={} raw={:?}",
                    boot.attempts, u8::from(boot.parked), first.operation, first.reason, first.raw,
                ));
            } else {
                crate::cdc::line(format_args!(
                    "lora_boot result=ok attempts={} parked={}",
                    boot.attempts,
                    u8::from(boot.parked)
                ));
            }
        }
        Err(fault) => crate::cdc::line(format_args!(
            "lora_boot result=fault operation={} reason={} raw={:?} attempts={} parked={}",
            fault.operation,
            fault.reason,
            fault.raw,
            boot.attempts,
            u8::from(boot.parked)
        )),
    }
}

/// Async SPI3 with GPIO41 NSS scoped to one driver lease.
type RadioDevice<'a> = embedded_hal_bus::spi::ExclusiveDevice<
    AsyncSpiLease<'a>,
    &'a mut Output<'static>,
    embassy_time::Delay,
>;
/// Borrowed async SPI device, BUSY, cooperative delay and board lifecycle hooks.
/// The device owns NSS only for this session; LoraHardware retains the pin.
type Radio<'a> = Sx1262<RadioDevice<'a>, &'a mut Input<'static>, embassy_time::Delay, RadioHooks>;
/// Complete SPI-device error, including NSS, retained by the chip wrapper.
type ChipError =
    SxError<embedded_hal_bus::spi::DeviceError<esp_hal::spi::Error, core::convert::Infallible>>;

/// Re-establishes NSS high before recovery and composes borrowed async SPI/NSS.
/// The SPI3 mutex excludes other callers. No command future is raced against a
/// timer: user stop requests are checked only between completed sequences.
fn session(hw: &mut LoraHardware) -> Radio<'_> {
    // ExclusiveDevice::new drives NSS high even if a previous future was dropped
    // mid-transaction. The retained cleanup flag then forces shutdown/startup.
    let device = embedded_hal_bus::spi::ExclusiveDevice::new(
        AsyncSpiLease::new(&mut hw.spi),
        &mut hw.nss,
        embassy_time::Delay,
    )
    .expect("infallible NSS output");
    Sx1262::with_hooks(
        device,
        &mut hw.busy,
        embassy_time::Delay,
        RadioHooks::new(report_antenna),
    )
}

/// Owns async SPI3 for one session and restores idle mode on Drop, including
/// cancellation. This mode conversion follows esp-hal's single-core async
/// ownership rule; it does not run a command or change antenna/power controls.
struct AsyncSpiLease<'a> {
    /// Async peripheral, always Some until Drop transfers it back to the slot.
    spi: Option<Spi<'static, esp_hal::Async>>,
    /// Vacant caller-owned storage behind the already-held SPI3 mutex guard.
    slot: &'a mut Option<Spi<'static, esp_hal::Blocking>>,
}
impl<'a> AsyncSpiLease<'a> {
    /// Takes the idle peripheral. Exclusivity guarantees the slot is populated.
    fn new(slot: &'a mut Option<Spi<'static, esp_hal::Blocking>>) -> Self {
        let spi = slot
            .take()
            .expect("SPI3 lease returned by previous session")
            .into_async();
        Self {
            spi: Some(spi),
            slot,
        }
    }
    /// Borrows the active async peripheral; the lease keeps it alive until Drop.
    fn spi(&mut self) -> &mut Spi<'static, esp_hal::Async> {
        self.spi.as_mut().expect("active SPI3 lease")
    }
}
impl Drop for AsyncSpiLease<'_> {
    /// Returns ownership to the mutex's idle slot. NSS is re-established at the
    /// next session boundary, before the remembered shutdown recovery runs.
    fn drop(&mut self) {
        if let Some(spi) = self.spi.take() {
            *self.slot = Some(spi.into_blocking());
        }
    }
}
impl embedded_hal::spi::ErrorType for AsyncSpiLease<'_> {
    type Error = esp_hal::spi::Error;
}
impl embedded_hal_async::spi::SpiBus for AsyncSpiLease<'_> {
    /// Reads SPI3 asynchronously; returns the original HAL error.
    async fn read(&mut self, data: &mut [u8]) -> Result<(), Self::Error> {
        embedded_hal_async::spi::SpiBus::read(self.spi(), data).await
    }
    /// Writes SPI3 asynchronously; device-level NSS remains in ExclusiveDevice.
    async fn write(&mut self, data: &[u8]) -> Result<(), Self::Error> {
        embedded_hal_async::spi::SpiBus::write(self.spi(), data).await
    }
    /// Exchanges separate slices asynchronously without allocating a buffer.
    async fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        embedded_hal_async::spi::SpiBus::transfer(self.spi(), read, write).await
    }
    /// Exchanges one caller-owned slice asynchronously, propagating HAL failures.
    async fn transfer_in_place(&mut self, data: &mut [u8]) -> Result<(), Self::Error> {
        embedded_hal_async::spi::SpiBus::transfer_in_place(self.spi(), data).await
    }
    /// Awaits idle SPI3 before ExclusiveDevice raises NSS, including on errors.
    async fn flush(&mut self) -> Result<(), Self::Error> {
        embedded_hal_async::spi::SpiBus::flush(self.spi()).await
    }
}

/// Lends system I2C for one control operation and uses Embassy's upstream DelayNs
/// implementation. Once the future completes, touch and PMIC may borrow I2C again.
fn context(i2c: &mut ioe::SysI2c) -> RadioContext<'_, ioe::SysI2c, embassy_time::Delay> {
    RadioContext {
        i2c,
        delay: embassy_time::Delay,
        ioe_address: ioe::active_address(),
    }
}

/// Converts board readback evidence to bounded serial telemetry. A mismatch or bus
/// error marks the card failed; sampled high confirms only the digital control net.
fn report_antenna(check: AntennaCheck) {
    let phase = match check.request.phase {
        CheckPhase::Startup => papermono_log::LoraPhase::Startup,
        CheckPhase::BeforeTx => papermono_log::LoraPhase::BeforeTx,
        CheckPhase::Shutdown => papermono_log::LoraPhase::Shutdown,
    };
    let failure = match check.failure {
        AntennaFailure::None => papermono_log::LoraFailure::None,
        AntennaFailure::Bus => papermono_log::LoraFailure::Bus,
        AntennaFailure::Mismatch => papermono_log::LoraFailure::Mismatch,
    };
    crate::cdc::lora_control(&papermono_log::LoraControlSample {
        phase,
        interval: check.request.interval,
        attempts: check.request.attempt,
        checks: check.request.check,
        expected_high: check.expected_high,
        output: check.evidence.output,
        push_pull: check.evidence.push_pull,
        latch: check.evidence.latch,
        level: check.evidence.level,
        failure,
    });
}

/// Emits a typed warning for a control or chip operation whose register evidence
/// is unavailable. The caller always follows this path with explicit cleanup.
fn report_failure(
    sx: &Radio<'_>,
    phase: papermono_log::LoraPhase,
    failure: papermono_log::LoraFailure,
) {
    let stats = sx.session_stats();
    crate::cdc::lora_control(&papermono_log::LoraControlSample {
        phase,
        interval: sx.verification_interval().get(),
        attempts: stats.tx_attempts,
        checks: stats.verifications,
        expected_high: phase != papermono_log::LoraPhase::Shutdown,
        output: None,
        push_pull: None,
        latch: None,
        level: None,
        failure,
    });
}

/// Classifies lifecycle errors without discarding the original readback reason.
/// Board bus errors are distinguished from chip SPI/BUSY failures on serial.
fn session_failure<S, H, B>(error: &SessionError<S, H, B>) -> papermono_log::LoraFailure {
    use papermono_log::LoraFailure;
    match error {
        SessionError::TxDenied | SessionError::NotActive | SessionError::RecoveryRequired => {
            LoraFailure::Denied
        }
        SessionError::ReadinessMismatch => LoraFailure::Mismatch,
        SessionError::Verification(_) => LoraFailure::Bus,
        SessionError::Chip(_) => LoraFailure::Chip,
        SessionError::Startup { cause, .. } => match cause {
            StartupFailure::Control(_) => LoraFailure::Control,
            StartupFailure::Chip(_) => LoraFailure::Chip,
            StartupFailure::Verification(_) => LoraFailure::Bus,
            StartupFailure::Mismatch => LoraFailure::Mismatch,
        },
        SessionError::Shutdown(failure) => {
            if failure.control.is_some() {
                LoraFailure::Control
            } else if failure.verification.is_some() {
                LoraFailure::Bus
            } else {
                LoraFailure::Mismatch
            }
        }
    }
}

/// Latches the FT6336G active-low GPIO4 edge while LoRa owns the UI task.
///
/// Clear any old edge before listening so a previous touch cannot stop the
/// new session. Dropping the guard disables and clears the interrupt, even
/// if the task's future is cancelled. SX1262 shutdown still requires the
/// caller to await the radio lifecycle operations.
#[cfg(feature = "panel")]
pub(crate) fn arm_touch_stop<'a>(
    tp: &'a mut Flex<'static>,
) -> DropGuard<&'a mut Flex<'static>, impl FnOnce(&'a mut Flex<'static>)> {
    tp.clear_interrupt();
    tp.listen(Event::FallingEdge);
    DropGuard::new(tp, |tp| {
        tp.unlisten();
        tp.clear_interrupt();
    })
}

/// Report verification totals, including startup, pre-TX and shutdown checks.
fn report_summary(sx: &Radio<'_>, parked: bool) {
    let stats = sx.session_stats();
    crate::cdc::lora_session(&papermono_log::LoraSessionSample {
        interval: sx.verification_interval().get(),
        attempts: stats.tx_attempts,
        checks: stats.verifications,
        failures: stats.failures,
        cleanup_ok: parked,
    });
}

/// Always assert reset, disconnect PYG2 and disable G2, then verify the
/// disabled controls even when an earlier SPI or control operation failed.
async fn shutdown(sx: &mut Radio<'_>, i2c: &mut ioe::SysI2c, needs_cleanup: &mut bool) -> bool {
    let result = sx.shutdown(&mut context(i2c)).await;
    *needs_cleanup = result.is_err();
    if let Err(error) = result {
        let reason = session_failure(&error);
        report_failure(sx, LoraPhase::Shutdown, reason);
        Fault::new("shutdown", reason.token(), false).log(0);
    }
    report_summary(sx, !*needs_cleanup);
    !*needs_cleanup
}

/// Start the board controls, leave SX1262 reset default in RC standby
/// explicitly, and accept only a response that confirms RC standby.
async fn start_once(
    sx: &mut Radio<'_>,
    i2c: &mut ioe::SysI2c,
    needs_cleanup: &mut bool,
) -> Result<RadioStatus, Fault> {
    *needs_cleanup = true;
    if let Err(error) = sx.startup(&mut context(i2c)).await {
        // The driver's rollback already attempted shutdown and readback.
        *needs_cleanup = !matches!(&error, SessionError::Startup { cleanup: None, .. });
        let reason = session_failure(&error);
        report_failure(sx, LoraPhase::Startup, reason);
        if let SessionError::Startup {
            cause: StartupFailure::Chip(chip),
            ..
        } = error
        {
            return Err(Fault::chip("startup_busy", chip));
        }
        return Err(Fault::new(
            "startup_controls",
            reason.token(),
            matches!(reason, LoraFailure::Bus | LoraFailure::Control),
        ));
    }
    sx.set_standby(STDBY_CONFIG_RC)
        .await
        .map_err(|error| Fault::chip("set_standby_rc", error))?;
    let status = sx
        .get_status()
        .await
        .map_err(|error| Fault::chip("get_status", error))?;
    if status.chip_mode != ChipMode::StbyRc || !status.is_ok() {
        return Err(Fault {
            raw: Some(status.raw),
            ..Fault::new("verify_rc_status", "unexpected_status", true)
        });
    }
    Ok(status)
}

/// Verify a clean disabled state after an interrupted prior session, then
/// give a transient startup failure exactly one retry with a full power cycle.
async fn startup(
    sx: &mut Radio<'_>,
    i2c: &mut ioe::SysI2c,
    needs_cleanup: &mut bool,
    may_retry: impl Fn() -> bool,
) -> (Result<RadioStatus, Fault>, u8, Option<Fault>) {
    if *needs_cleanup && !shutdown(sx, i2c, needs_cleanup).await {
        return (
            Err(Fault::new("recovery_shutdown", "unverified", false)),
            0,
            None,
        );
    }
    let mut attempt = 1;
    let mut first_fault = None;
    loop {
        match start_once(sx, i2c, needs_cleanup).await {
            Ok(status) => return (Ok(status), attempt, first_fault),
            Err(fault) => {
                fault.log(attempt);
                let parked = if *needs_cleanup {
                    shutdown(sx, i2c, needs_cleanup).await
                } else {
                    report_summary(sx, true);
                    true
                };
                if !meshcore::retry_startup(attempt, fault.transient, parked) || !may_retry() {
                    return (Err(fault), attempt, first_fault);
                }
                first_fault = Some(fault);
                crate::cdc::line(format_args!("lora_startup event=retry parked=1"));
                attempt += 1;
            }
        }
    }
}

/// Non-transmitting boot discovery, followed by verified shutdown. A boot
/// fault remains on both cards for the boot and prevents RF sessions.
pub(crate) async fn probe_and_park(i2c: &mut ioe::SysI2c) {
    let mut slot = MODULE.lock().await;
    let report = if let Some(module) = slot.as_mut() {
        let mut sx = session(&mut module.hw);
        let (mut result, attempts, first_fault) =
            startup(&mut sx, i2c, &mut module.needs_cleanup, || true).await;
        let parked = if result.is_ok() {
            shutdown(&mut sx, i2c, &mut module.needs_cleanup).await
        } else {
            !module.needs_cleanup
        };
        if result.is_ok() && !parked {
            result = Err(Fault::new("shutdown", "unverified", false));
        }
        BootReport {
            result,
            attempts,
            first_fault,
            parked,
        }
    } else {
        BootReport {
            result: Err(Fault::new("init_spi3", "unavailable", false)),
            attempts: 0,
            first_fault: None,
            parked: false,
        }
    };
    BOOT_REPORT.lock(|probe| probe.set(Some(report)));
    LAST_FAULT.lock(|fault| fault.set(report.result.err()));
    report_boot();
}

/// Why a session ended. Navigation and sleep share the normal verified park
/// path with an on-screen Stop or a host cancellation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The monotonic listen or test deadline elapsed.
    Expired,
    /// A fresh GPIO4 touch arrived while Stop was shown.
    Touch,
    /// Button A/B requested another card.
    Navigation,
    /// A Button A hold requested sleep.
    Sleep,
    /// The host sent Stop with the currently active command ID.
    Host,
    /// The session could not continue safely.
    Fault,
}

impl End {
    /// Stable termination token for the USB summary.
    pub(crate) const fn token(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Touch => "touch",
            Self::Navigation => "navigation",
            Self::Sleep => "sleep",
            Self::Host => "host",
            Self::Fault => "fault",
        }
    }
}

/// Completed receive totals and the most recent SX1262 signal readings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// CRC-checked LoRa frames, including traffic outside the MeshCore protocol.
    pub(crate) packets: u32,
    /// CRC-checked frames parsed by the pinned MeshCore codec.
    pub(crate) mesh: u32,
    /// Successfully transmitted terminal TRACE replies.
    pub(crate) replies: u32,
    /// Most recent lossless RSSI and SNR of a CRC-checked packet.
    pub(crate) last: Option<(i16, i8)>,
}

/// The result visible on screen and in the final USB result. Completion always
/// includes the explicit shutdown outcome, even after a transport error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Finished {
    /// Reason why radio activity stopped.
    pub(crate) end: End,
    /// Antenna output mode, drive, latch and sampled level were verified parked.
    pub(crate) parked: bool,
    /// Packet, reply and signal summary.
    pub(crate) counts: Counts,
}

/// Configure the shared C153 MeshCore profile. SPI3 stays in RC standby
/// during setup. Only an explicit test configures the transmit PA path.
async fn configure(sx: &mut Radio<'_>, mode: Mode) -> Result<(), ChipError> {
    sx.set_regulator_mode(REGULATOR_LDO).await?;
    sx.set_dio3_as_tcxo_ctrl(TCXO_CTRL_3_0V, TCXO_DEFAULT_DELAY_TICKS)
        .await?;
    sx.calibrate_image(CAL_IMG_902_MHZ, CAL_IMG_928_MHZ).await?;
    sx.set_dio2_as_rf_switch_ctrl(true).await?;
    sx.set_packet_type(PACKET_TYPE_LORA).await?;
    sx.set_rf_frequency(MESHCORE_FREQ_HZ).await?;
    sx.configure_lora_modulation(&lora::meshcore_modulation())
        .await?;
    sx.set_lora_sync_word(MESHCORE_SYNC_WORD).await?;
    sx.set_buffer_base_address(FIFO_BASE, FIFO_BASE).await?;
    if mode.transmits() {
        sx.set_pa_config(
            PA_DUTY_CYCLE_14DBM,
            PA_HP_MAX_14DBM,
            PA_DEVICE_SEL_SX1262,
            PA_LUT_DEFAULT,
        )
        .await?;
        sx.set_tx_params(TX_POWER_DBM, RAMP_40_US).await?;
        sx.set_ocp(OCP_60_MA).await?;
        sx.configure_tx_clamp().await?;
    }
    Ok(())
}

/// Arm continuous RX and CRC/header status for one bounded software window.
/// PYG2 remains enabled until verified board shutdown.
async fn arm_rx(sx: &mut Radio<'_>) -> Result<(), Fault> {
    async {
        let mask = IRQ_RX_DONE | IRQ_CRC_ERR | IRQ_HEADER_ERR | IRQ_TIMEOUT;
        sx.configure_lora_packet(&lora::meshcore_packet(u8::MAX))
            .await?;
        sx.clear_irq_status(IRQ_ALL).await?;
        sx.set_dio_irq_params(mask, IRQ_RX_DONE, 0, 0).await?;
        sx.set_rx(RX_CONTINUOUS).await
    }
    .await
    .map_err(|error| Fault::chip("arm_rx", error))
}

/// Prepare the FIFO and IRQ mask in standby. Check the stop request again
/// after configuration and before SetTx. Once SetTx is in flight, wait for
/// its hardware expiry or completion without cancelling the SPI sequence.
async fn transmit(
    sx: &mut Radio<'_>,
    i2c: &mut ioe::SysI2c,
    frame: &[u8],
    stop: &impl Fn() -> Option<End>,
) -> Result<bool, Fault> {
    if stop().is_some() {
        return Ok(false);
    }
    let packet = lora::meshcore_packet(frame.len() as u8);
    let airtime_us = lora::lora_airtime_us(&lora::meshcore_modulation(), &packet);
    let timeout_ms = airtime_us.div_ceil(1_000) + TX_MARGIN_MS;
    async {
        sx.stop_rx().await?;
        sx.configure_lora_packet(&packet).await?;
        sx.write_buffer(FIFO_BASE, frame).await?;
        sx.clear_irq_status(IRQ_ALL).await?;
        sx.set_dio_irq_params(IRQ_TX_DONE | IRQ_TIMEOUT, IRQ_TX_DONE, 0, 0)
            .await
    }
    .await
    .map_err(|error| Fault::chip("prepare_tx", error))?;
    if stop().is_some() {
        return Ok(false);
    }
    // RadioHooks samples PYG2 before every SetTx. A failed check denies TX and
    // invalidates readiness before this caller proceeds to the shutdown path.
    sx.set_tx(&mut context(i2c), timeout_ms as u32 * RTC_TICKS_PER_MS)
        .await
        .map_err(|error| {
            let reason = session_failure(&error);
            report_failure(sx, LoraPhase::BeforeTx, reason);
            match error {
                SessionError::Chip(error) => Fault::chip("guarded_set_tx", error),
                _ => Fault::new("guarded_set_tx", reason.token(), false),
            }
        })?;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms) + RX_POLL;
    loop {
        let irq = sx
            .get_irq_status()
            .await
            .map_err(|error| Fault::chip("tx_irq", error))?;
        if irq & IRQ_TIMEOUT != 0 || Instant::now() >= deadline && irq & IRQ_TX_DONE == 0 {
            return Err(Fault::new("tx_complete", "timeout", false));
        }
        if irq & IRQ_TX_DONE != 0 {
            return Ok(true);
        }
        Timer::after(RX_POLL).await;
    }
}

/// The one direct ping currently waiting for a matching terminal TRACE.
#[derive(Clone, Copy)]
struct PendingPing {
    /// Unique, boot-random correlation fields.
    token: TraceToken,
    /// First byte of the verified peer key.
    prefix: u8,
    /// Bounded reply deadline on the monotonic clock.
    deadline: Instant,
}

/// Count and log a CRC-checked packet without exposing its payload.
fn record_rx(id: u32, counts: &mut Counts, status: PacketStatus, parsed: bool) {
    counts.packets += 1;
    counts.mesh += u32::from(parsed);
    counts.last = Some((status.rssi_pkt_half_dbm, status.snr_pkt_quarter_db));
    crate::cdc::lora_metrics(&papermono_log::LoraMetricsSample {
        freq_khz: MESHCORE_FREQ_HZ / 1_000,
        rssi_half_dbm: status.rssi_pkt_half_dbm,
        snr_quarter_db: status.snr_pkt_quarter_db,
        signal_rssi_half_dbm: status.signal_rssi_pkt_half_dbm,
    });
    crate::cdc::line(format_args!(
        "meshcore id={id} event=rx packets={} mesh={} rssi_half_dbm={} snr_quarter_db={}",
        counts.packets, counts.mesh, status.rssi_pkt_half_dbm, status.snr_pkt_quarter_db,
    ));
}

/// Execute the shared screen/host RF window. The caller owns GPIO4/button
/// cancellation and always follows this future with verified shutdown.
#[allow(clippy::too_many_arguments)]
async fn run_window(
    sx: &mut Radio<'_>,
    i2c: &mut ioe::SysI2c,
    protocol: &mut Protocol,
    id: u32,
    mode: Mode,
    duration: Duration,
    stop: &impl Fn() -> Option<End>,
    counts: &mut Counts,
) -> Result<End, Fault> {
    if let Some(end) = stop() {
        return Ok(end);
    }
    configure(sx, mode)
        .await
        .map_err(|error| Fault::chip("configure_meshcore", error))?;
    let mut tx = [0; FRAME_BYTES];
    let own_key = protocol.key.verifying_key().to_bytes();
    if mode.transmits() {
        protocol.replay.clear();
        let timestamp = protocol.clock.next(Instant::now().as_secs());
        let len = meshcore::advert(&protocol.key, timestamp, &mut tx).ok_or(Fault::new(
            "encode_advert",
            "invalid_frame",
            false,
        ))?;
        if !transmit(sx, i2c, &tx[..len], stop).await? {
            return Ok(stop().unwrap_or(End::Host));
        }
        crate::cdc::line(format_args!(
            "meshcore id={id} event=advert hops=0 prefix={:02x} epoch={timestamp}",
            own_key[0]
        ));
    }
    let deadline = Instant::now() + duration.min(WINDOW);
    let stop = || stop().or_else(|| (Instant::now() >= deadline).then_some(End::Expired));
    if let Some(end) = stop() {
        return Ok(end);
    }
    arm_rx(sx).await?;
    let (candidates, ambiguous) = if mode == Mode::Active {
        protocol
            .peers
            .candidates(own_key[0], Instant::now().as_secs())
    } else {
        ([None; meshcore::MAX_PINGS], 0)
    };
    if mode == Mode::Active {
        crate::cdc::line(format_args!(
            "meshcore id={id} event=targets eligible={} ambiguous={ambiguous}",
            candidates.iter().flatten().count()
        ));
    }
    let mut candidates = candidates.into_iter().flatten();
    let mut pending: Option<PendingPing> = None;
    let mut rx = [0; FRAME_BYTES];
    let end = loop {
        if let Some(end) = stop() {
            break end;
        }
        if let Some(ping) = pending.filter(|ping| Instant::now() >= ping.deadline) {
            crate::cdc::line(format_args!(
                "meshcore id={id} event=ping_result prefix={:02x} result=timeout",
                ping.prefix
            ));
            pending = None;
        }
        if pending.is_none() {
            if let Some(prefix) = candidates.next() {
                if protocol
                    .peers
                    .unique_recent(prefix, own_key[0], Instant::now().as_secs())
                {
                    let token = TraceToken {
                        tag: protocol.rng.next_u32(),
                        auth: protocol.rng.next_u32(),
                    };
                    let len = Trace::ping(token, &[prefix], &mut tx).ok_or(Fault::new(
                        "encode_ping",
                        "invalid_frame",
                        false,
                    ))?;
                    if transmit(sx, i2c, &tx[..len], &stop).await? {
                        pending = Some(PendingPing {
                            token,
                            prefix,
                            deadline: Instant::now() + PING_WAIT,
                        });
                        crate::cdc::line(format_args!(
                            "meshcore id={id} event=ping prefix={prefix:02x}"
                        ));
                        if stop().is_none() {
                            arm_rx(sx).await?;
                        }
                    }
                    if stop().is_some() {
                        continue;
                    }
                } else {
                    crate::cdc::line(format_args!(
                        "meshcore id={id} event=ping_result prefix={prefix:02x} result=skipped"
                    ));
                }
            }
        }

        // Poll and acknowledge one complete IRQ/FIFO transaction before
        // considering a second TX or releasing SPI3 for shutdown.
        let received = sx
            .poll_receive(&mut rx)
            .await
            .map_err(|error| Fault::chip("rx_poll", error))?;
        if let ReceivePoll::Packet { copied, status, .. } = received {
            let frame = &rx[..copied];
            let packet = meshpkt_rs::decode_packet(frame);
            record_rx(id, counts, status, packet.is_ok());
            if let Ok(packet) = packet {
                if let Some(key) =
                    meshcore::verified_peer(frame, &packet).filter(|key| key != &own_key)
                {
                    protocol.peers.observe(key, Instant::now().as_secs());
                }
                if mode.transmits() {
                    if let Some(trace) = Trace::decode(&packet) {
                        if let Some(ping) =
                            pending.filter(|ping| trace.matches_ping(ping.token, ping.prefix))
                        {
                            if let Some(snr) = trace.reply_snr {
                                crate::cdc::line(format_args!(
                                    "meshcore id={id} event=ping_result prefix={:02x} result=reply snr_quarter_db={snr}",
                                    ping.prefix
                                ));
                                pending = None;
                            }
                        } else if let Some(len) =
                            trace.reply(&own_key, status.snr_pkt_quarter_db, &mut tx)
                        {
                            if protocol.replay.allow(trace.token)
                                && transmit(sx, i2c, &tx[..len], &stop).await?
                            {
                                counts.replies += 1;
                                crate::cdc::line(format_args!(
                                    "meshcore id={id} event=trace_reply count={}",
                                    counts.replies
                                ));
                                if stop().is_none() {
                                    arm_rx(sx).await?;
                                }
                            }
                        }
                    }
                }
            }
        }
        Timer::after(RX_POLL).await;
    };
    if let Some(ping) = pending {
        let result = if end == End::Expired {
            "timeout"
        } else {
            "stopped"
        };
        crate::cdc::line(format_args!(
            "meshcore id={id} event=ping_result prefix={:02x} result={result}",
            ping.prefix
        ));
    }
    Ok(end)
}

/// Run a complete session with one SPI3 lease. Both normal completion and
/// faults return only after the shutdown hook has verified PYG2 low.
pub(crate) async fn run(
    i2c: &mut ioe::SysI2c,
    id: u32,
    mode: Mode,
    duration: Duration,
    utc: Option<u32>,
    stop: impl Fn() -> Option<End>,
) -> Finished {
    crate::cdc::line(format_args!(
        "meshcore id={id} event=begin mode={} freq_hz={MESHCORE_FREQ_HZ}",
        mode.token()
    ));
    let mut counts = Counts::default();
    let mut slot = MODULE.lock().await;
    let (end, parked) = if let Some(end) = stop() {
        (
            end,
            slot.as_ref().is_some_and(|module| !module.needs_cleanup),
        )
    } else if let Some(module) = slot.as_mut().filter(|_| boot_available()) {
        if let Some(utc) = utc {
            module.protocol.clock.set_utc(utc, Instant::now().as_secs());
        }
        let mut sx = session(&mut module.hw);
        let (started, _, _) =
            startup(&mut sx, i2c, &mut module.needs_cleanup, || stop().is_none()).await;
        match started {
            Ok(_) => {
                LAST_FAULT.lock(|fault| fault.set(None));
                let mut result = run_window(
                    &mut sx,
                    i2c,
                    &mut module.protocol,
                    id,
                    mode,
                    duration,
                    &stop,
                    &mut counts,
                )
                .await;
                // On a chip error the wrapper may already require shutdown.
                // In the success path, stop reception before touching board rails.
                if result.is_ok() {
                    if let Err(error) = sx.stop_rx().await {
                        result = Err(Fault::chip("stop_rx", error));
                    }
                }
                let (result, parked) = meshcore::park_after(
                    result,
                    shutdown(&mut sx, i2c, &mut module.needs_cleanup),
                    Fault::new("shutdown", "unverified", false),
                )
                .await;
                let end = result.unwrap_or_else(|fault| {
                    fault.log(0);
                    LAST_FAULT.lock(|last| last.set(Some(fault)));
                    End::Fault
                });
                (end, parked)
            }
            Err(fault) => {
                LAST_FAULT.lock(|last| last.set(Some(fault)));
                (End::Fault, !module.needs_cleanup)
            }
        }
    } else {
        (
            End::Fault,
            BOOT_REPORT
                .lock(|cell| cell.get())
                .is_some_and(|probe| probe.parked),
        )
    };
    crate::cdc::line(format_args!(
        "meshcore id={id} event=end mode={} reason={} parked={} packets={} mesh={} replies={}",
        mode.token(),
        end.token(),
        u8::from(parked),
        counts.packets,
        counts.mesh,
        counts.replies
    ));
    Finished {
        end,
        parked,
        counts,
    }
}

/// Bench diagnostics sample the now-unborrowed GPIO21 and verified rail state.
#[cfg(feature = "bench")]
pub(crate) async fn parked_status() -> (Option<bool>, bool) {
    let slot = MODULE.lock().await;
    let busy = slot.as_ref().map(|module| module.hw.busy.is_high());
    (
        busy,
        busy.is_some() && !slot.as_ref().is_some_and(|module| module.needs_cleanup),
    )
}
