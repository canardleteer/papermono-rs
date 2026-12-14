//! USB-Serial/JTAG snapshot lines for PaperMono proof-of-life images.
//!
//! The firmware owns pins. This crate owns the **strings** it prints so
//! the log contract can be tested on the host. Every line starts with
//! [`LOG_PREFIX`]. Kinds: `hello`, `git=`, `hb`, `edge`, `gpio`,
//! `leftover`, `i2c`, `touch`, `mic`, `pcm`, `panel`, `scene=`,
//! `lamp=`, `wifi`, `ble`, `charge`, `sleep`, `wake`, `snowflake`. No MAC /
//! BSSID / IRK / USB serial fields.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod parse;

use core::fmt::{self, Write};
use core::str;

/// Token before every log line (`simple-debug: …`).
pub const LOG_PREFIX: &str = "simple-debug";

/// Image name for the blocking proof-of-life firmware.
pub const IMAGE: &str = "simple-debug";

/// Image name for the Embassy staged firmware.
pub const IMAGE_EMBASSY: &str = "embassy-debug";

/// Chip this image is built for. Not a unique unit id.
pub const CHIP: &str = "esp32s3";

/// Bytes reserved for a heartbeat (`hb` plus two button bits).
pub const HEARTBEAT_CAPACITY: usize = 64;

/// Bytes reserved for a git identity line (`git=<40 hex> dirty=0`).
pub const GIT_CAPACITY: usize = 80;

/// Bytes reserved for a repeating hello line.
pub const HELLO_CAPACITY: usize = 192;

/// Bytes reserved for a button-edge line.
pub const EDGE_CAPACITY: usize = 80;

/// Bytes reserved for a GPIO sample line.
pub const GPIO_CAPACITY: usize = 80;

/// Bytes reserved for a leftover-pad input line.
pub const LEFTOVER_CAPACITY: usize = 80;

/// Bytes reserved for a Wi-Fi scan-count line (`wifi n=`).
pub const WIFI_CAPACITY: usize = 40;

/// Bytes reserved for a BLE scan-count line (`ble n=`).
pub const BLE_CAPACITY: usize = 40;

/// Bytes reserved for a gated charge line (`charge vbat=`).
pub const CHARGE_CAPACITY: usize = 80;

/// Bytes reserved for a sleep-arm line (`sleep rtc=`).
pub const SLEEP_CAPACITY: usize = 40;

/// Bytes reserved for a wake-source line (`wake src=`).
pub const WAKE_CAPACITY: usize = 40;

/// Bytes reserved for an I2C ACK line.
pub const I2C_CAPACITY: usize = 192;

/// Bytes reserved for a touch line (INT, n, optional XY).
pub const TOUCH_CAPACITY: usize = 128;

/// Bytes reserved for a mic energy line.
pub const MIC_CAPACITY: usize = 64;

/// Bytes reserved for a PCM dump header (`mic pcm hz=… n=…`).
pub const PCM_HEADER_CAPACITY: usize = 80;

/// Bytes reserved for one PCM row (`pcm` plus 16 i16 samples).
pub const PCM_ROW_CAPACITY: usize = 192;

/// Bytes reserved for a panel stamp line.
pub const PANEL_CAPACITY: usize = 80;

/// Bytes reserved for a scene token (`scene=splash`).
pub const SCENE_CAPACITY: usize = 48;

/// Bytes reserved for a lamp duty line (`lamp=1024`).
pub const LAMP_CAPACITY: usize = 40;

/// Bytes reserved for a volume level line (`volume=50`).
pub const VOLUME_CAPACITY: usize = 40;

/// Bytes reserved for an NFC identity line (`nfc ack=1 id=05 rev=1`).
pub const NFC_CAPACITY: usize = 48;

/// Bytes reserved for a LoRa status line (`lora ack=1 raw=02 mode=2 cmd=1`).
pub const LORA_CAPACITY: usize = 64;

/// Capacity for control evidence with maximum u64 counters.
pub const LORA_CONTROL_CAPACITY: usize = 256;
/// Capacity for a session summary with maximum u64 counters.
pub const LORA_SESSION_CAPACITY: usize = 192;

/// Bytes reserved for a LoRa transmission result line (`lora_tx freq=...`).
pub const LORA_TX_CAPACITY: usize = 96;

/// Bytes reserved for a LoRa packet reception report line (`lora_rx freq=...`).
pub const LORA_RX_CAPACITY: usize = 96;

/// Capacity for lossless LoRa metrics with maximum field widths.
pub const LORA_METRICS_CAPACITY: usize = 128;

/// Bytes reserved for a LoRa channel scan report line (`lora_scan slot=...`).
pub const LORA_SCAN_CAPACITY: usize = 96;

/// Bytes reserved for an NFC tag detection line (`nfc_tag type=iso14443a ...`).
pub const NFC_TAG_CAPACITY: usize = 96;

/// Bytes reserved for an NFC smart card application line (`nfc_app app=fido ver=2.0`).
pub const NFC_APP_CAPACITY: usize = 96;

/// Bytes reserved for a snowflake render timing line (`snowflake us=12345`).
pub const SNOWFLAKE_CAPACITY: usize = 48;

/// Bytes reserved for a BLE pairing line (`pair pin=123456`).
pub const PAIR_CAPACITY: usize = 64;

/// Bytes reserved for a Wi-Fi channel survey line (`wifi_survey count=...`).
pub const WIFI_SURVEY_CAPACITY: usize = 96;

/// Bytes reserved for a Wi-Fi SoftAP line (`wifi_ap state=...`).
pub const WIFI_AP_CAPACITY: usize = 96;

/// Bytes reserved for a Wi-Fi HTTP line (`wifi_http req=...`).
pub const WIFI_HTTP_CAPACITY: usize = 96;

/// Bytes reserved for an IMU pose line (`imu pose=... x=...`).
pub const IMU_CAPACITY: usize = 96;

/// How long BUTTON A must stay low to dump PCM (page-prev is a tap).
pub const BUTTON_HOLD_PCM_MS: u32 = 1_000;

/// Phone-band A the human may hold on the hole. Not printed on CDC.
pub const TONE_A4_HZ: u32 = 440;

/// `mic pcm hz=` when the board plays nothing. Period is read from the rows.
pub const PCM_DUMP_NO_TONE_HZ: u32 = 0;

/// PDM window length in i16 samples.
pub const PCM_WINDOW_SAMPLES: usize = 256;

/// Samples per `pcm` CDC row.
pub const PCM_ROW_SAMPLES: usize = 16;

/// Windows to dump at each known-tone mark.
pub const TONE_DUMP_WINDOWS: u32 = 2;

/// Live energy period while `PYG12` is up.
pub const MIC_REPORT_MS: u32 = 250;

/// How often the firmware polls buttons, in milliseconds.
pub const POLL_PERIOD_MS: u32 = 50;

/// Heartbeat period used by the Xtensa image, in milliseconds.
pub const HEARTBEAT_PERIOD_MS: u32 = 1000;

/// How often hello / git / gpio repeat, in seconds.
pub const HELLO_PERIOD_S: u32 = 10;

/// Milliseconds in one second. Heartbeat `t=` is `t_ms` divided by this.
pub const MILLIS_PER_SEC: u32 = 1000;

/// [`HELLO_PERIOD_S`] in milliseconds.
pub const HELLO_PERIOD_MS: u32 = HELLO_PERIOD_S * MILLIS_PER_SEC;

const _: () = {
    assert!(HEARTBEAT_PERIOD_MS.is_multiple_of(POLL_PERIOD_MS));
    assert!(HELLO_PERIOD_MS.is_multiple_of(HEARTBEAT_PERIOD_MS));
};

/// Why a format into a caller buffer failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatError {
    /// The buffer was shorter than the formatted line.
    Truncated,
}

/// One sample of the raw BUTTON A / BUTTON B levels the image may print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    /// Seconds since the poll loop started.
    pub t_s: u32,
    /// BUTTON A (UP), GPIO2. `true` is high. Lite: idle high, press low.
    pub btn_a: bool,
    /// BUTTON B (DOWN), GPIO3. `true` is high. Lite: idle high, press low.
    pub btn_b: bool,
}

/// Identity fields that repeat so a late CDC attach still sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hello {
    /// Seconds since the poll loop started.
    pub t_s: u32,
    /// Firmware image token (`simple-debug` / `embassy-debug`).
    pub image: &'static str,
    /// Board SKU token (`C153-Lite`). Not a unique unit id.
    pub sku: &'static str,
    /// CPU clock from `esp_hal::clock::cpu_clock`, in MHz.
    pub cpu_mhz: u32,
    /// XTAL clock from `esp_hal::clock::xtal_clock`, in MHz.
    pub xtal_mhz: u32,
    /// Stable reset-reason token. Firmware maps `SocResetReason`.
    pub reset: &'static str,
}

/// One button transition. Omit a field when that key did not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// Milliseconds since the poll loop started.
    pub t_ms: u32,
    /// BUTTON A (UP) `(was_high, is_high)` when it changed.
    pub btn_a: Option<(bool, bool)>,
    /// BUTTON B (DOWN) `(was_high, is_high)` when it changed.
    pub btn_b: Option<(bool, bool)>,
}

/// Input-only GPIO sample. No I2C, no EPD, no PDM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpioSample {
    /// GPIO0 M5PM1 `BOOT_OUT`. High means high.
    pub boot: bool,
    /// GPIO1 M5PM1 IRQ.
    pub pmic_irq: bool,
    /// GPIO4 FT6336G INT.
    pub tp: bool,
    /// GPIO7 M5IOE1 IRQ.
    pub ioe: bool,
    /// GPIO18 EPD BUSY. Panel is not inited.
    pub busy: bool,
}

/// Lite leftover MCU inputs. PaperMono (`C153`) NFC/LoRa nets. Do not drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftoverSample {
    /// GPIO5 LoRa IRQ net. High means high.
    pub lora_irq: bool,
    /// GPIO6 ST25R3916 IRQ net. High means high.
    pub nfc_irq: bool,
    /// GPIO21 SX1262 BUSY net. High means high.
    pub sx_busy: bool,
}

/// ST25R3916 NFC IC identity report on PaperMono (`C153`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NfcIdentitySample {
    /// Controller responded to identity query (`1` = ACK).
    pub ack: bool,
    /// IC type byte (`0x05` for ST25R3916).
    pub id: u8,
    /// Silicon revision number (`1`..=7).
    pub rev: u8,
}

/// Stamp LoRa-1262 (SX1262) status report on PaperMono (`C153`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraStatusSample {
    /// Transceiver responded to SPI `GetStatus` (`1` = ACK).
    pub ack: bool,
    /// Raw `GetStatus` status byte.
    pub raw: u8,
    /// Decoded 3-bit chip mode (`2` = STDBY_RC).
    pub mode: u8,
    /// Decoded 3-bit command status.
    pub cmd: u8,
}

/// Detected ISO/IEC 14443-A contactless card or synthetic tag summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NfcTagSample {
    /// 2-byte Answer To Request (ATQA).
    pub atqa: u16,
    /// 1-byte Select Acknowledge (SAK).
    pub sak: u8,
    /// Valid UID length in bytes (typically 4 or 7).
    pub uid_len: u8,
    /// First byte of UID.
    pub uid_first: u8,
    /// Last byte of UID.
    pub uid_last: u8,
}

/// High-level smart card application kind detected over ISO-DEP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NfcAppKind {
    /// FIDO2 / CTAP / U2F security key.
    Fido,
    /// NIST SP 800-73-4 Personal Identity Verification.
    Piv,
    /// OpenPGP smart card application.
    OpenPgp,
    /// YubiKey authenticator (detected via ATS historical bytes).
    YubiKey,
    /// Generic or unidentified ISO-DEP application.
    IsoDep,
}

/// Discovered smart card application summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NfcAppSample {
    /// Application kind.
    pub kind: NfcAppKind,
    /// Major version (e.g. 2 for FIDO2, 3 for OpenPGP 3.4).
    pub ver_major: u8,
    /// Minor version (e.g. 0 for FIDO2.0, 4 for OpenPGP 3.4).
    pub ver_minor: u8,
}

/// Phase of a LoRa control confirmation or control failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoraPhase {
    /// Startup confirmation after power/reset sequencing.
    Startup,
    /// Fresh confirmation before a scheduled TX attempt.
    BeforeTx,
    /// Disabled-state confirmation after shutdown.
    Shutdown,
}

impl LoraPhase {
    /// Stable serial token for this phase.
    pub const fn token(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::BeforeTx => "tx",
            Self::Shutdown => "shutdown",
        }
    }
}

/// Failure reason in a LoRa control diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoraFailure {
    /// Confirmed expected digital state.
    None,
    /// System I2C readback unavailable.
    Bus,
    /// Mode, drive, latch or sample disagrees.
    Mismatch,
    /// Power/reset control operation failed.
    Control,
    /// Chip SPI, GPIO, parameter or BUSY operation failed.
    Chip,
    /// Hardware IRQ timeout or the diagnostic completion budget elapsed.
    Timeout,
    /// TX permission denied.
    Denied,
}

impl LoraFailure {
    /// Stable serial token for this reason.
    pub const fn token(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Bus => "bus",
            Self::Mismatch => "mismatch",
            Self::Control => "control",
            Self::Chip => "chip",
            Self::Timeout => "timeout",
            Self::Denied => "denied",
        }
    }
}

/// Digital antenna-control confirmation. `None` fields mean unavailable evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraControlSample {
    /// Lifecycle or TX phase.
    pub phase: LoraPhase,
    /// Number of attempts between fresh confirmations.
    pub interval: u32,
    /// TX attempts in the session so far.
    pub attempts: u64,
    /// Verification calls in the session so far.
    pub checks: u64,
    /// Expected antenna-control signal level.
    pub expected_high: bool,
    /// Output mode evidence.
    pub output: Option<bool>,
    /// Push-pull drive evidence.
    pub push_pull: Option<bool>,
    /// Output latch evidence.
    pub latch: Option<bool>,
    /// GPIO sampled level evidence.
    pub level: Option<bool>,
    /// Failure reason; these fields cannot validate the RF path.
    pub failure: LoraFailure,
}

/// Summary emitted after LoRa shutdown or startup rollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraSessionSample {
    /// Attempt cadence used by the session.
    pub interval: u32,
    /// TX guard attempts.
    pub attempts: u64,
    /// Verification calls, including lifecycle confirmations.
    pub checks: u64,
    /// Denials and failed confirmations.
    pub failures: u64,
    /// Whether cleanup completed with disabled-state confirmation.
    pub cleanup_ok: bool,
}

/// Stamp LoRa-1262 (SX1262) packet transmission result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraTxSample {
    /// Frequency in thousands of hertz (e.g. 915000 for 915.000 MHz).
    pub freq_khz: u32,
    /// Configured output power in dBm (e.g. 14).
    pub pwr_dbm: i8,
    /// LoRa spreading factor (e.g. 7).
    pub sf: u8,
    /// LoRa bandwidth in kHz (e.g. 125).
    pub bw_khz: u16,
    /// Airtime / execution duration in milliseconds.
    pub time_ms: u32,
    /// Success flag (`true` if TxDone IRQ was confirmed).
    pub ok: bool,
}

/// Stamp LoRa-1262 (SX1262) packet reception report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraRxSample {
    /// Frequency in thousands of hertz (e.g. 917625 for 917.625 MHz).
    pub freq_khz: u32,
    /// Packet RSSI in dBm (e.g. -84).
    pub rssi: i16,
    /// Packet SNR in dB (e.g. 7).
    pub snr: i8,
    /// Payload length in bytes.
    pub len: u8,
    /// First byte of payload preview.
    pub first_byte: u8,
    /// Last byte of payload preview.
    pub last_byte: u8,
}

/// Lossless LoRa readings: integers scaled by two for RSSI and four for SNR.
/// Existing lora_rx and lora_scan lines retain their whole-unit wire formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraMetricsSample {
    /// Frequency in thousands of hertz.
    pub freq_khz: u32,
    /// Packet RSSI multiplied by two, in half-dBm units.
    pub rssi_half_dbm: i16,
    /// Signed SNR multiplied by four, in quarter-dB units.
    pub snr_quarter_db: i8,
    /// Signal RSSI multiplied by two, in half-dBm units.
    pub signal_rssi_half_dbm: i16,
}

/// Stamp LoRa-1262 (SX1262) US915 channel scan activity report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraScanSample {
    /// Channel slot number (0..103).
    pub slot: u8,
    /// Frequency in thousands of hertz (e.g. 917625 for 917.625 MHz).
    pub freq_khz: u32,
    /// Measured RSSI in dBm.
    pub rssi: i16,
    /// Channel hit count or total packets detected.
    pub packets: u16,
}

/// One gated M5PM1 / IP2315 charge sample. Millivolts only.
///
/// `ip` is ACK while the gate is on (expect `false` under permanent bus
/// isolation). `then` is ACK after park (expect `false`). No IP2315 register payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChargeSample {
    /// M5PM1 `VBAT` millivolts, or `0` if the read NAKed.
    pub vbat: u16,
    /// M5PM1 `VIN` millivolts, or `0` if the read NAKed.
    pub vin: u16,
    /// M5PM1 `PWR_SRC` payload, or `0` if the read NAKed.
    pub src: u8,
    /// M5PM1 `PWR_CFG` `CHG_EN`.
    pub chg_en: bool,
    /// IP2315 ACK while `PYG11` is high (parked off-bus, expect `false`).
    pub ip: bool,
    /// IP2315 ACK after `PYG11` is low again.
    pub then: bool,
}

/// On-unit radio scan counts. No BSSID / MAC / IRK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioSample {
    /// Wi-Fi 2.4 GHz AP count from one scan.
    pub wifi_n: u16,
    /// BLE advertisement reports in the scan window.
    pub ble_n: u16,
}

/// I2C ACK bits (`1` = ACK). Lite NFC at `0x50` must be `0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct I2cSample {
    /// M5PM1 `0x6E`.
    pub pm1: bool,
    /// M5IOE1 ACK (board `0x4F` or UM `0x6F`).
    pub ioe: bool,
    /// 7-bit address that answered official `begin`, or `0`.
    pub ioe_addr: u8,
    /// RX8130CE `0x32`.
    pub rtc: bool,
    /// RX8130CE `FLAG` (`0x1D`) payload, or `0` when the read NAKed.
    ///
    /// Read-only. Do not write `SEC`.
    pub rtc_flag: u8,
    /// BMI270 `0x68`.
    pub imu: bool,
    /// BMI270 `CHIP_ID` payload, or `0` when the read NAKed.
    pub imu_id: u8,
    /// FT6336G `0x38`.
    pub tp: bool,
    /// ST25R3916 `0x50` (expect NAK on Lite).
    pub nfc: bool,
    /// IP2315 `0x75` (expect NAK when parked).
    pub chg: bool,
    /// M5IOE1 library / UM address `0x6F`.
    pub ioe_um: bool,
    /// M5IOE1 `PYG1` `TF_DET` after `PYG14` high. High = `1`.
    pub tf: bool,
}

/// Touch INT sample. XY is M5GFX `getTouchRaw` intent when `n>0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchSample {
    /// GPIO4 level (idle high on Lite). `/INT` data-ready is low.
    pub int_ready: bool,
    /// Contacts from M5GFX status byte, 0–2.
    pub n: u8,
    /// Point 0 X (official portrait) when `n>=1`.
    pub x: u16,
    /// Point 0 Y (official portrait) when `n>=1`.
    pub y: u16,
    /// Point 1 X when `n>=2`.
    pub x2: u16,
    /// Point 1 Y when `n>=2`.
    pub y2: u16,
}

/// PDM window energy. USB-Serial/JTAG only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MicSample {
    /// RMS of the PCM window (absolute i16 / 256, saturating).
    pub rms: u32,
    /// Peak absolute sample.
    pub peak: u32,
}

/// Cards the Embassy image can show. Cycle wraps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// Ferris + `papermono-rs` + A/B hints.
    Splash,
    /// Procedural 3-degree Koch snowflake with microsecond benchmark and test patterns.
    Shapes,
    /// Physical buttons, sleep/wake controls, and right lamp gutter legend.
    Legend,
    /// BLE peripheral pairing card with 6-digit passkey display and status.
    Bluetooth,
    /// 2.4 GHz channel survey with AP counts and channel histogram.
    WifiSurvey,
    /// WPA2-Personal SoftAP with embedded JSON status web server.
    WifiAp,
    /// ST25R3916 near field communication tag detection and polling.
    Nfc,
    /// MeshCore signed advert and directed TRACE response card.
    MeshCoreTest,
    /// Passive MeshCore packet counts and signal metrics.
    MeshCoreListen,
    /// Four OTP gray boxes.
    Tones,
    /// Dots + midline slides + mono-full white clear.
    Targets,
}

impl Scene {
    /// Walk order for BUTTON B (next).
    ///
    /// The carousel starts at `Splash` (index 0). When walking forward
    /// (`next()` / BUTTON B / down), newer interactive feature cards appear
    /// first in reverse chronological order (`MeshCoreListen`, `MeshCoreTest`, `Nfc`, `WifiAp`,
    /// `WifiSurvey`, `Bluetooth`, `Legend`, `Shapes`), followed by baseline
    /// display calibration cards (`Tones`, `Targets`), wrapping back to `Splash`.
    pub const ALL: [Self; 11] = [
        Self::Splash,
        Self::MeshCoreListen,
        Self::MeshCoreTest,
        Self::Nfc,
        Self::WifiAp,
        Self::WifiSurvey,
        Self::Bluetooth,
        Self::Legend,
        Self::Shapes,
        Self::Tones,
        Self::Targets,
    ];

    /// Token after `scene=`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Splash => "splash",
            Self::MeshCoreListen => "meshcore_listen",
            Self::MeshCoreTest => "meshcore_test",
            Self::Nfc => "nfc",
            Self::WifiAp => "wifi_ap",
            Self::WifiSurvey => "wifi_survey",
            Self::Bluetooth => "bluetooth",
            Self::Legend => "legend",
            Self::Shapes => "shapes",
            Self::Tones => "tones",
            Self::Targets => "targets",
        }
    }

    /// Next card, wrapping.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Splash => Self::MeshCoreListen,
            Self::MeshCoreListen => Self::MeshCoreTest,
            Self::MeshCoreTest => Self::Nfc,
            Self::Nfc => Self::WifiAp,
            Self::WifiAp => Self::WifiSurvey,
            Self::WifiSurvey => Self::Bluetooth,
            Self::Bluetooth => Self::Legend,
            Self::Legend => Self::Shapes,
            Self::Shapes => Self::Tones,
            Self::Tones => Self::Targets,
            Self::Targets => Self::Splash,
        }
    }

    /// Previous card, wrapping.
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::Splash => Self::Targets,
            Self::MeshCoreListen => Self::Splash,
            Self::MeshCoreTest => Self::MeshCoreListen,
            Self::Nfc => Self::MeshCoreTest,
            Self::WifiAp => Self::Nfc,
            Self::WifiSurvey => Self::WifiAp,
            Self::Bluetooth => Self::WifiSurvey,
            Self::Legend => Self::Bluetooth,
            Self::Shapes => Self::Legend,
            Self::Tones => Self::Shapes,
            Self::Targets => Self::Tones,
        }
    }

    /// Whether this card is only supported on the standard PaperMono (`C153`)
    /// model (requires ST25R3916 NFC or Stamp LoRa-1262 transceiver hardware).
    #[inline]
    #[must_use]
    pub const fn is_c153_only(self) -> bool {
        matches!(self, Self::MeshCoreListen | Self::MeshCoreTest | Self::Nfc)
    }

    /// Next card for a given board model profile, wrapping.
    ///
    /// When `has_radios` is `true` (standard PaperMono `C153`), advances through the
    /// full 11-card carousel including `MeshCoreListen`, `MeshCoreTest`, and `Nfc`.
    /// When `false` (PaperMono-Lite `C153-Lite`), bypasses those cards and advances
    /// directly from `Splash` to `WifiAp`.
    #[must_use]
    pub const fn next_for_model(self, has_radios: bool) -> Self {
        if has_radios {
            self.next()
        } else {
            match self {
                Self::Splash | Self::MeshCoreListen | Self::MeshCoreTest | Self::Nfc => {
                    Self::WifiAp
                }
                Self::WifiAp => Self::WifiSurvey,
                Self::WifiSurvey => Self::Bluetooth,
                Self::Bluetooth => Self::Legend,
                Self::Legend => Self::Shapes,
                Self::Shapes => Self::Tones,
                Self::Tones => Self::Targets,
                Self::Targets => Self::Splash,
            }
        }
    }

    /// Previous card for a given board model profile, wrapping.
    ///
    /// When `has_radios` is `true` (standard PaperMono `C153`), steps backward through
    /// the full 11-card carousel including `MeshCoreListen`, `MeshCoreTest`, and `Nfc`.
    /// When `false` (PaperMono-Lite `C153-Lite`), bypasses those cards and steps
    /// directly from `WifiAp` to `Splash`.
    #[must_use]
    pub const fn prev_for_model(self, has_radios: bool) -> Self {
        if has_radios {
            self.prev()
        } else {
            match self {
                Self::Splash => Self::Targets,
                Self::MeshCoreListen | Self::MeshCoreTest | Self::Nfc | Self::WifiAp => {
                    Self::Splash
                }
                Self::WifiSurvey => Self::WifiAp,
                Self::Bluetooth => Self::WifiSurvey,
                Self::Legend => Self::Bluetooth,
                Self::Shapes => Self::Legend,
                Self::Tones => Self::Shapes,
                Self::Targets => Self::Tones,
            }
        }
    }

    /// OTP 4-gray `0xD7` on the tones card only.
    ///
    /// Splash is 1-bit Ferris line art (same 360×240
    /// canvas). Shapes / legend / splash stay black/white:
    /// `MonoFull` then `Partial`. Targets stay mono.
    /// Leaving a gray card rebuilds the mono baseline
    /// before any `0xFF`.
    #[must_use]
    pub const fn uses_gray(self) -> bool {
        matches!(self, Self::Tones)
    }
}

/// One OTP refresh stamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelStamp {
    /// OTP sequence title (`otp_gray` / `otp_mono` /
    /// `otp_partial`). Not an M5GFX `epd_*` title.
    pub mode: &'static str,
    /// RAM width used for this refresh.
    pub w: u16,
    /// RAM height used for this refresh.
    pub h: u16,
    /// BUSY went high after Master Activation.
    pub busy_rose: bool,
}

/// Writes `snapshot` into `buf` as a heartbeat line without a trailing newline.
pub fn format_heartbeat<'a>(
    snapshot: &Snapshot,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: hb t={} btn_a={} btn_b={}",
            LOG_PREFIX,
            snapshot.t_s,
            u8::from(snapshot.btn_a),
            u8::from(snapshot.btn_b),
        ),
    )
}

/// Writes a repeating identity line without a trailing newline.
pub fn format_hello<'a>(hello: &Hello, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: hello t={} image={} sku={} chip={} cpu_mhz={} xtal_mhz={} reset={}",
            LOG_PREFIX,
            hello.t_s,
            hello.image,
            hello.sku,
            CHIP,
            hello.cpu_mhz,
            hello.xtal_mhz,
            hello.reset,
        ),
    )
}

/// Writes `simple-debug: git=<hash> dirty=<0|1>` into `buf` without a trailing newline.
pub fn format_git<'a>(hash: &str, dirty: bool, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{}: git={hash} dirty={}", LOG_PREFIX, u8::from(dirty)),
    )
}

/// Writes a button-edge line without a trailing newline.
pub fn format_edge<'a>(edge: &Edge, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    let pos = {
        let mut writer = SliceWriter { buf, pos: 0 };
        write!(writer, "{}: edge t_ms={}", LOG_PREFIX, edge.t_ms)
            .map_err(|_| FormatError::Truncated)?;
        append_btn_edge(&mut writer, "btn_a", edge.btn_a)?;
        append_btn_edge(&mut writer, "btn_b", edge.btn_b)?;
        writer.pos
    };
    finish(buf, pos)
}

/// Writes a GPIO sample line without a trailing newline.
pub fn format_gpio<'a>(sample: &GpioSample, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: gpio boot={} pmic_irq={} tp={} ioe={} busy={}",
            LOG_PREFIX,
            u8::from(sample.boot),
            u8::from(sample.pmic_irq),
            u8::from(sample.tp),
            u8::from(sample.ioe),
            u8::from(sample.busy),
        ),
    )
}

/// Writes leftover-pad input levels without a trailing newline.
pub fn format_leftover<'a>(
    sample: &LeftoverSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: leftover lora_irq={} nfc_irq={} sx_busy={}",
            LOG_PREFIX,
            u8::from(sample.lora_irq),
            u8::from(sample.nfc_irq),
            u8::from(sample.sx_busy),
        ),
    )
}

/// Writes `nfc` IC identity without a trailing newline.
pub fn format_nfc<'a>(
    sample: &NfcIdentitySample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: nfc ack={} id={:02x} rev={}",
            LOG_PREFIX,
            u8::from(sample.ack),
            sample.id,
            sample.rev,
        ),
    )
}

/// Writes `lora` status without a trailing newline.
pub fn format_lora<'a>(
    sample: &LoraStatusSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: lora ack={} raw={:02x} mode={} cmd={}",
            LOG_PREFIX,
            u8::from(sample.ack),
            sample.raw,
            sample.mode,
            sample.cmd,
        ),
    )
}

/// Writes `nfc_tag` detection without a trailing newline.
///
/// Middle UID bytes are masked on serial for privacy.
pub fn format_nfc_tag<'a>(
    sample: &NfcTagSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: nfc_tag type=iso14443a atqa={:04x} sak={:02x} len={} uid={:02x}..{:02x}",
            LOG_PREFIX, sample.atqa, sample.sak, sample.uid_len, sample.uid_first, sample.uid_last,
        ),
    )
}

/// Writes `nfc_app` smart card application discovery report without a trailing newline.
pub fn format_nfc_app<'a>(
    sample: &NfcAppSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    let app_str = match sample.kind {
        NfcAppKind::Fido => "fido",
        NfcAppKind::Piv => "piv",
        NfcAppKind::OpenPgp => "openpgp",
        NfcAppKind::YubiKey => "yubikey",
        NfcAppKind::IsoDep => "isodep",
    };
    write_into(
        buf,
        format_args!(
            "{}: nfc_app app={} ver={}.{}",
            LOG_PREFIX, app_str, sample.ver_major, sample.ver_minor,
        ),
    )
}

/// Serial evidence token; unknown values must not be printed as low.
fn evidence_token(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "1",
        Some(false) => "0",
        None => "unknown",
    }
}

/// Formats digital antenna evidence and an explicit warning on any failure.
pub fn format_lora_control<'a>(
    sample: &LoraControlSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!(
        "{}: lora_control phase={} n={} attempts={} checks={} expected={} mode={} drive={} latch={} observed={} reason={} warning={}",
        LOG_PREFIX, sample.phase.token(), sample.interval, sample.attempts, sample.checks,
        u8::from(sample.expected_high), evidence_token(sample.output), evidence_token(sample.push_pull),
        evidence_token(sample.latch), evidence_token(sample.level), sample.failure.token(),
        u8::from(sample.failure != LoraFailure::None)))
}

/// Formats session totals after explicit cleanup, without device identifiers.
pub fn format_lora_session<'a>(
    sample: &LoraSessionSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: lora_session n={} attempts={} checks={} failures={} cleanup={}",
            LOG_PREFIX,
            sample.interval,
            sample.attempts,
            sample.checks,
            sample.failures,
            if sample.cleanup_ok { "ok" } else { "failed" }
        ),
    )
}

/// Writes `lora_tx` transmission result without a trailing newline.
pub fn format_lora_tx<'a>(
    sample: &LoraTxSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    let status_str = if sample.ok { "ok" } else { "err" };
    write_into(
        buf,
        format_args!(
            "{}: lora_tx freq={}.{:03} pwr={} sf={} bw={} time_ms={} status={}",
            LOG_PREFIX,
            sample.freq_khz / 1000,
            sample.freq_khz % 1000,
            sample.pwr_dbm,
            sample.sf,
            sample.bw_khz,
            sample.time_ms,
            status_str,
        ),
    )
}

/// Writes lossless lora_metrics readings without a trailing newline.
/// Unit suffixes name the integer scale; returns a buffer error if too small.
pub fn format_lora_metrics<'a>(
    sample: &LoraMetricsSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
        "{}: lora_metrics freq={}.{:03} rssi_half_dbm={} snr_quarter_db={} signal_rssi_half_dbm={}",
        LOG_PREFIX, sample.freq_khz / 1_000, sample.freq_khz % 1_000,
        sample.rssi_half_dbm, sample.snr_quarter_db, sample.signal_rssi_half_dbm),
    )
}

/// Writes `lora_rx` packet reception report without a trailing newline.
///
/// Middle payload bytes are masked on serial for privacy.
pub fn format_lora_rx<'a>(
    sample: &LoraRxSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: lora_rx freq={}.{:03} rssi={} snr={} len={} preview={:02x}..{:02x}",
            LOG_PREFIX,
            sample.freq_khz / 1000,
            sample.freq_khz % 1000,
            sample.rssi,
            sample.snr,
            sample.len,
            sample.first_byte,
            sample.last_byte,
        ),
    )
}

/// Formats a LoRa channel scan telemetry line into `buf`.
///
/// Format: `simple-debug: lora_scan slot=<slot> freq=<MHz> rssi=<dBm> packets=<n>`.
pub fn format_lora_scan<'a>(
    sample: &LoraScanSample,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: lora_scan slot={} freq={}.{:03} rssi={} packets={}",
            LOG_PREFIX,
            sample.slot,
            sample.freq_khz / 1000,
            sample.freq_khz % 1000,
            sample.rssi,
            sample.packets,
        ),
    )
}

/// Writes `wifi n=` without a trailing newline. Count only.
pub fn format_wifi(n: u16, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: wifi n={n}", LOG_PREFIX))
}

/// Writes `ble n=` without a trailing newline. Count only.
pub fn format_ble(n: u16, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: ble n={n}", LOG_PREFIX))
}

/// Writes `sleep rtc=` without a trailing newline.
pub fn format_sleep_rtc(secs: u8, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: sleep rtc={secs}", LOG_PREFIX))
}

/// Writes `sleep abort` without a trailing newline.
pub fn format_sleep_abort(buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: sleep abort", LOG_PREFIX))
}

/// Writes `wake src=` without a trailing newline.
pub fn format_wake(src: u8, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: wake src={src:02x}", LOG_PREFIX))
}

/// Writes a gated charge sample without a trailing newline.
pub fn format_charge<'a>(sample: &ChargeSample, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: charge vbat={} vin={} src={:02x} chg_en={} ip={} then={}",
            LOG_PREFIX,
            sample.vbat,
            sample.vin,
            sample.src,
            u8::from(sample.chg_en),
            u8::from(sample.ip),
            u8::from(sample.then),
        ),
    )
}

/// Writes an I2C ACK sample without a trailing newline.
///
/// `ack=` / `nak=` list the advertised 7-bit addresses
/// (`0x32` RTC, `0x38` FT, `0x4F` board IOE, leftover
/// `0x50`, `0x68` IMU, `0x6E` PM1, UM `0x6F`, gated
/// `0x75`). Do not walk `0x70`–`0x76`.
pub fn format_i2c<'a>(sample: &I2cSample, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    let pos = {
        let mut writer = SliceWriter { buf, pos: 0 };
        write!(
            writer,
            "{}: i2c pm1={} ioe={} ioe_addr={:02x} rtc={} rtc_flag={:02x} imu={} imu_id={:02x} tp={} nfc={} chg={} tf={}",
            LOG_PREFIX,
            u8::from(sample.pm1),
            u8::from(sample.ioe),
            sample.ioe_addr,
            u8::from(sample.rtc),
            sample.rtc_flag,
            u8::from(sample.imu),
            sample.imu_id,
            u8::from(sample.tp),
            u8::from(sample.nfc),
            u8::from(sample.chg),
            u8::from(sample.tf),
        )
        .map_err(|_| FormatError::Truncated)?;
        writer
            .write_str(" ack=")
            .map_err(|_| FormatError::Truncated)?;
        write_i2c_scan(&mut writer, sample, true)?;
        writer
            .write_str(" nak=")
            .map_err(|_| FormatError::Truncated)?;
        write_i2c_scan(&mut writer, sample, false)?;
        writer.pos
    };
    finish(buf, pos)
}

/// Pin-map roster. `0x4F` vs `0x6F` follows which address
/// answered, plus a dedicated UM probe.
fn i2c_scan_map(sample: &I2cSample) -> [(u8, bool); 8] {
    [
        (0x32, sample.rtc),
        (0x38, sample.tp),
        (0x4F, sample.ioe_addr == 0x4F),
        (0x50, sample.nfc),
        (0x68, sample.imu),
        (0x6E, sample.pm1),
        (0x6F, sample.ioe_um || sample.ioe_addr == 0x6F),
        (0x75, sample.chg),
    ]
}

fn write_i2c_scan(
    writer: &mut SliceWriter<'_>,
    sample: &I2cSample,
    want_ack: bool,
) -> Result<(), FormatError> {
    let mut first = true;
    for &(addr, ack) in &i2c_scan_map(sample) {
        if ack != want_ack {
            continue;
        }
        if !first {
            writer.write_str(",").map_err(|_| FormatError::Truncated)?;
        }
        first = false;
        write!(writer, "{addr:02x}").map_err(|_| FormatError::Truncated)?;
    }
    Ok(())
}

/// Writes a touch INT line without a trailing newline.
pub fn format_touch<'a>(sample: &TouchSample, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    match sample.n {
        0 => write_into(
            buf,
            format_args!(
                "{}: touch int={} n=0",
                LOG_PREFIX,
                u8::from(sample.int_ready),
            ),
        ),
        1 => write_into(
            buf,
            format_args!(
                "{}: touch int={} n=1 x={} y={}",
                LOG_PREFIX,
                u8::from(sample.int_ready),
                sample.x,
                sample.y,
            ),
        ),
        _ => write_into(
            buf,
            format_args!(
                "{}: touch int={} n={} x={} y={} x2={} y2={}",
                LOG_PREFIX,
                u8::from(sample.int_ready),
                sample.n,
                sample.x,
                sample.y,
                sample.x2,
                sample.y2,
            ),
        ),
    }
}

/// Drawn target (`touch target=`). `kind` is `dot`, `slide_x`, or `slide_y`.
pub fn format_touch_target<'a>(
    id: u8,
    kind: &str,
    x: u16,
    y: u16,
    r: u16,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: touch target={id} kind={kind} x={x} y={y} r={r}",
            LOG_PREFIX,
        ),
    )
}

/// Live sample vs the drawn target (`tx`/`ty`).
pub fn format_touch_at<'a>(
    id: u8,
    sample: &TouchSample,
    tx: u16,
    ty: u16,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    if sample.n >= 2 {
        write_into(
            buf,
            format_args!(
                "{}: touch id={id} n={} x={} y={} x2={} y2={} tx={tx} ty={ty}",
                LOG_PREFIX, sample.n, sample.x, sample.y, sample.x2, sample.y2,
            ),
        )
    } else if sample.n == 1 {
        write_into(
            buf,
            format_args!(
                "{}: touch id={id} n=1 x={} y={} tx={tx} ty={ty}",
                LOG_PREFIX, sample.x, sample.y,
            ),
        )
    } else {
        write_into(
            buf,
            format_args!(
                "{}: touch id={id} n=0 int={} tx={tx} ty={ty}",
                LOG_PREFIX,
                u8::from(sample.int_ready),
            ),
        )
    }
}

/// Hit / miss / abort. `x`/`y` is the last sample; `tx`/`ty` is drawn.
#[allow(clippy::too_many_arguments)]
pub fn format_touch_verdict<'a>(
    id: u8,
    verdict: &str,
    x: u16,
    y: u16,
    tx: u16,
    ty: u16,
    d: u16,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: touch id={id} {verdict} x={x} y={y} tx={tx} ty={ty} d={d}",
            LOG_PREFIX,
        ),
    )
}

/// Writes a mic energy line without a trailing newline.
pub fn format_mic<'a>(sample: &MicSample, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: mic rms={} peak={}",
            LOG_PREFIX, sample.rms, sample.peak
        ),
    )
}

/// Header before a PCM dump. `hz=0` means the board played nothing.
pub fn format_mic_pcm_header(hz: u32, n: usize, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: mic pcm hz={hz} n={n}", LOG_PREFIX))
}

/// One row of signed i16 samples (`pcm <offset> s0 s1 …`).
pub fn format_mic_pcm_row<'a>(
    offset: usize,
    samples: &[i16],
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    let pos = {
        let mut writer = SliceWriter { buf, pos: 0 };
        write!(writer, "{}: pcm {offset:03}", LOG_PREFIX).map_err(|_| FormatError::Truncated)?;
        for sample in samples {
            write!(writer, " {sample}").map_err(|_| FormatError::Truncated)?;
        }
        writer.pos
    };
    finish(buf, pos)
}

/// Writes `simple-debug: scene=<token>` without a trailing newline.
pub fn format_scene(scene: Scene, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(
        buf,
        format_args!("{}: scene={}", LOG_PREFIX, scene.as_str()),
    )
}

/// Writes `simple-debug: lamp=<duty>` without a trailing newline.
pub fn format_lamp(duty: u16, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: lamp={duty}", LOG_PREFIX))
}

/// Writes `simple-debug: volume=<volume>` without a trailing newline.
pub fn format_volume(volume: u8, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: volume={volume}", LOG_PREFIX))
}

/// Writes `simple-debug: snowflake us=<us>` without a trailing newline.
pub fn format_snowflake(us: u32, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: snowflake us={us}", LOG_PREFIX))
}

/// Writes `simple-debug: pair pin=<pin:06>` without a trailing newline.
pub fn format_pair_pin(pin: u32, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: pair pin={pin:06}", LOG_PREFIX))
}

/// Writes `simple-debug: pair ok` without a trailing newline.
pub fn format_pair_ok(buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{}: pair ok", LOG_PREFIX))
}

/// Writes `simple-debug: pair fail=<why>` without a trailing newline.
pub fn format_pair_fail<'a>(why: &str, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{}: pair fail={why}", LOG_PREFIX))
}

/// Writes `simple-debug: pair state=<state>` without a trailing newline.
pub fn format_pair_state<'a>(state: &str, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{}: pair state={state}", LOG_PREFIX))
}

/// Writes `simple-debug: wifi_survey <summary>` without a trailing newline.
pub fn format_wifi_survey<'a>(summary: &str, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{}: wifi_survey {summary}", LOG_PREFIX))
}

/// Writes `simple-debug: wifi_ap <event>` without a trailing newline.
pub fn format_wifi_ap<'a>(event: &str, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{}: wifi_ap {event}", LOG_PREFIX))
}

/// Writes `simple-debug: wifi_http req=<req> path=<path>` without a trailing newline.
pub fn format_wifi_http<'a>(
    req: u32,
    path: &str,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{}: wifi_http req={req} path={path}", LOG_PREFIX),
    )
}

/// Writes `simple-debug: imu pose=<pose> x=<x> y=<y> z=<z>` without a trailing newline.
///
/// Pose tokens are enclosure labels (`Portrait0`, `FaceUp`, `none`, …).
/// Raw XYZ are BMI270 ±2 g LSB. No MAC or other identifiers.
pub fn format_imu<'a>(
    pose: &str,
    x: i16,
    y: i16,
    z: i16,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{}: imu pose={pose} x={x} y={y} z={z}", LOG_PREFIX),
    )
}

/// Writes a panel stamp without a trailing newline.
pub fn format_panel<'a>(stamp: &PanelStamp, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!(
            "{}: panel mode={} w={} h={} busy_rose={}",
            LOG_PREFIX,
            stamp.mode,
            stamp.w,
            stamp.h,
            u8::from(stamp.busy_rose),
        ),
    )
}

fn append_btn_edge(
    writer: &mut SliceWriter<'_>,
    name: &str,
    change: Option<(bool, bool)>,
) -> Result<(), FormatError> {
    let Some((from, to)) = change else {
        return Ok(());
    };
    write!(writer, " {name}={}->{}", u8::from(from), u8::from(to))
        .map_err(|_| FormatError::Truncated)
}

fn write_into<'a>(buf: &'a mut [u8], args: fmt::Arguments<'_>) -> Result<&'a str, FormatError> {
    let pos = {
        let mut writer = SliceWriter { buf, pos: 0 };
        writer.write_fmt(args).map_err(|_| FormatError::Truncated)?;
        writer.pos
    };
    finish(buf, pos)
}

fn finish(buf: &[u8], pos: usize) -> Result<&str, FormatError> {
    str::from_utf8(&buf[..pos]).map_err(|_| FormatError::Truncated)
}

struct SliceWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl Write for SliceWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let rest = self.buf.len().saturating_sub(self.pos);
        if s.len() > rest {
            return Err(fmt::Error);
        }
        self.buf[self.pos..self.pos + s.len()].copy_from_slice(s.as_bytes());
        self.pos += s.len();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn heartbeat_has_kind_and_buttons() {
        let mut buf = [0u8; HEARTBEAT_CAPACITY];
        let line = format_heartbeat(
            &Snapshot {
                t_s: 12,
                btn_a: true,
                btn_b: false,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: hb t=12 btn_a=1 btn_b=0");
    }

    #[test]
    fn hello_names_image_sku_and_reset_without_mac() {
        let mut buf = [0u8; HELLO_CAPACITY];
        let line = format_hello(
            &Hello {
                t_s: 0,
                image: IMAGE,
                sku: "C153-Lite",
                cpu_mhz: 80,
                xtal_mhz: 40,
                reset: "chip_power_on",
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(
            line,
            "simple-debug: hello t=0 image=simple-debug sku=C153-Lite chip=esp32s3 cpu_mhz=80 xtal_mhz=40 reset=chip_power_on"
        );
        assert!(!line.to_ascii_lowercase().contains("mac"));
    }

    #[test]
    fn git_line_marks_dirty() {
        let mut buf = [0u8; GIT_CAPACITY];
        let line = format_git("deadbeef", true, &mut buf).unwrap();
        assert_eq!(line, "simple-debug: git=deadbeef dirty=1");
    }

    #[test]
    fn git_line_marks_clean() {
        let mut buf = [0u8; GIT_CAPACITY];
        let line = format_git("abc", false, &mut buf).unwrap();
        assert_eq!(line, "simple-debug: git=abc dirty=0");
    }

    #[test]
    fn edge_one_button() {
        let mut buf = [0u8; EDGE_CAPACITY];
        let line = format_edge(
            &Edge {
                t_ms: 1250,
                btn_a: Some((true, false)),
                btn_b: None,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: edge t_ms=1250 btn_a=1->0");
    }

    #[test]
    fn edge_both_buttons() {
        let mut buf = [0u8; EDGE_CAPACITY];
        let line = format_edge(
            &Edge {
                t_ms: 50,
                btn_a: Some((true, false)),
                btn_b: Some((true, false)),
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: edge t_ms=50 btn_a=1->0 btn_b=1->0");
    }

    #[test]
    fn gpio_sample_is_five_bits() {
        let mut buf = [0u8; GPIO_CAPACITY];
        let line = format_gpio(
            &GpioSample {
                boot: true,
                pmic_irq: true,
                tp: false,
                ioe: true,
                busy: false,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(
            line,
            "simple-debug: gpio boot=1 pmic_irq=1 tp=0 ioe=1 busy=0"
        );
    }

    #[test]
    fn leftover_sample_is_three_bits() {
        let mut buf = [0u8; LEFTOVER_CAPACITY];
        let line = format_leftover(
            &LeftoverSample {
                lora_irq: false,
                nfc_irq: true,
                sx_busy: false,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(
            line,
            "simple-debug: leftover lora_irq=0 nfc_irq=1 sx_busy=0"
        );
    }

    #[test]
    fn nfc_sample_formats_identity() {
        let mut buf = [0u8; NFC_CAPACITY];
        let line = format_nfc(
            &NfcIdentitySample {
                ack: true,
                id: 0x05,
                rev: 1,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: nfc ack=1 id=05 rev=1");
    }

    #[test]
    fn lora_sample_formats_status() {
        let mut buf = [0u8; LORA_CAPACITY];
        let line = format_lora(
            &LoraStatusSample {
                ack: true,
                raw: 0x24,
                mode: 2,
                cmd: 2,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: lora ack=1 raw=24 mode=2 cmd=2");
    }

    #[test]
    fn radio_counts_have_no_mac() {
        let mut wifi = [0u8; WIFI_CAPACITY];
        let mut ble = [0u8; BLE_CAPACITY];
        let wifi_line = format_wifi(12, &mut wifi).unwrap();
        let ble_line = format_ble(4, &mut ble).unwrap();
        assert_eq!(wifi_line, "simple-debug: wifi n=12");
        assert_eq!(ble_line, "simple-debug: ble n=4");
        assert!(!wifi_line.contains("mac"));
        assert!(!ble_line.contains("mac"));
    }

    #[test]
    fn charge_sample_has_no_mac() {
        let mut buf = [0u8; CHARGE_CAPACITY];
        let line = format_charge(
            &ChargeSample {
                vbat: 3921,
                vin: 5080,
                src: 0x05,
                chg_en: true,
                ip: true,
                then: false,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(
            line,
            "simple-debug: charge vbat=3921 vin=5080 src=05 chg_en=1 ip=1 then=0"
        );
        assert!(!line.contains("mac"));
    }

    #[test]
    fn sleep_and_wake_lines() {
        let mut sleep = [0u8; SLEEP_CAPACITY];
        let mut abort = [0u8; SLEEP_CAPACITY];
        let mut wake = [0u8; WAKE_CAPACITY];
        assert_eq!(
            format_sleep_rtc(10, &mut sleep).unwrap(),
            "simple-debug: sleep rtc=10"
        );
        assert_eq!(
            format_sleep_abort(&mut abort).unwrap(),
            "simple-debug: sleep abort"
        );
        assert_eq!(
            format_wake(0x20, &mut wake).unwrap(),
            "simple-debug: wake src=20"
        );
    }

    #[test]
    fn i2c_sample_marks_lite_nfc_nak() {
        let mut buf = [0u8; I2C_CAPACITY];
        let line = format_i2c(
            &I2cSample {
                pm1: true,
                ioe: true,
                ioe_addr: 0x4F,
                rtc: true,
                rtc_flag: 0x00,
                imu: true,
                imu_id: 0x24,
                tp: true,
                nfc: false,
                chg: false,
                ioe_um: false,
                tf: true,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(
            line,
            "simple-debug: i2c pm1=1 ioe=1 ioe_addr=4f rtc=1 rtc_flag=00 imu=1 imu_id=24 tp=1 nfc=0 chg=0 tf=1 ack=32,38,4f,68,6e nak=50,6f,75"
        );
    }

    #[test]
    fn touch_int_has_no_xy() {
        let mut buf = [0u8; TOUCH_CAPACITY];
        let line = format_touch(
            &TouchSample {
                int_ready: true,
                n: 0,
                x: 0,
                y: 0,
                x2: 0,
                y2: 0,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: touch int=1 n=0");
        assert!(!line.contains("x="));
        let xy = format_touch(
            &TouchSample {
                int_ready: false,
                n: 1,
                x: 240,
                y: 400,
                x2: 0,
                y2: 0,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(xy, "simple-debug: touch int=0 n=1 x=240 y=400");
        let tgt = format_touch_target(5, "slide_x", 240, 400, 6, &mut buf).unwrap();
        assert_eq!(
            tgt,
            "simple-debug: touch target=5 kind=slide_x x=240 y=400 r=6"
        );
        let at = format_touch_at(
            0,
            &TouchSample {
                int_ready: false,
                n: 1,
                x: 230,
                y: 410,
                x2: 0,
                y2: 0,
            },
            240,
            400,
            &mut buf,
        )
        .unwrap();
        assert_eq!(at, "simple-debug: touch id=0 n=1 x=230 y=410 tx=240 ty=400");
        let hit = format_touch_verdict(0, "hit", 230, 410, 240, 400, 14, &mut buf).unwrap();
        assert_eq!(
            hit,
            "simple-debug: touch id=0 hit x=230 y=410 tx=240 ty=400 d=14"
        );
    }

    #[test]
    fn mic_pcm_header_is_requested_tone() {
        let mut buf = [0u8; PCM_HEADER_CAPACITY];
        assert_eq!(
            format_mic_pcm_header(PCM_DUMP_NO_TONE_HZ, PCM_WINDOW_SAMPLES, &mut buf).unwrap(),
            "simple-debug: mic pcm hz=0 n=256"
        );
        let mut row = [0u8; PCM_ROW_CAPACITY];
        assert_eq!(
            format_mic_pcm_row(0, &[120, -30, 400], &mut row).unwrap(),
            "simple-debug: pcm 000 120 -30 400"
        );
        assert_eq!(PCM_DUMP_NO_TONE_HZ, 0);
        assert_eq!(TONE_A4_HZ, 440);
        assert_eq!(PCM_ROW_SAMPLES, 16);
    }

    #[test]
    fn mic_and_panel_stamps() {
        let mut mic_buf = [0u8; MIC_CAPACITY];
        assert_eq!(
            format_mic(&MicSample { rms: 12, peak: 40 }, &mut mic_buf).unwrap(),
            "simple-debug: mic rms=12 peak=40"
        );
        let mut panel_buf = [0u8; PANEL_CAPACITY];
        assert_eq!(
            format_panel(
                &PanelStamp {
                    mode: "otp_orient",
                    w: 800,
                    h: 480,
                    busy_rose: true,
                },
                &mut panel_buf,
            )
            .unwrap(),
            "simple-debug: panel mode=otp_orient w=800 h=480 busy_rose=1"
        );
    }

    #[test]
    fn scene_wraps_and_formats() {
        assert_eq!(Scene::Splash.next(), Scene::MeshCoreListen);
        assert_eq!(Scene::MeshCoreListen.next(), Scene::MeshCoreTest);
        assert_eq!(Scene::MeshCoreTest.next(), Scene::Nfc);
        assert_eq!(Scene::Nfc.next(), Scene::WifiAp);
        assert_eq!(Scene::WifiAp.next(), Scene::WifiSurvey);
        assert_eq!(Scene::WifiSurvey.next(), Scene::Bluetooth);
        assert_eq!(Scene::Bluetooth.next(), Scene::Legend);
        assert_eq!(Scene::Legend.next(), Scene::Shapes);
        assert_eq!(Scene::Shapes.next(), Scene::Tones);
        assert_eq!(Scene::Tones.next(), Scene::Targets);
        assert_eq!(Scene::Targets.next(), Scene::Splash);
        assert_eq!(Scene::Splash.prev(), Scene::Targets);
        assert_eq!(Scene::Targets.prev(), Scene::Tones);

        // Lite model (has_radios = false) skips MeshCoreListen, Lora, and Nfc:
        assert_eq!(Scene::Splash.next_for_model(false), Scene::WifiAp);
        assert_eq!(Scene::WifiAp.next_for_model(false), Scene::WifiSurvey);
        assert_eq!(Scene::Targets.next_for_model(false), Scene::Splash);
        assert_eq!(Scene::Splash.prev_for_model(false), Scene::Targets);
        assert_eq!(Scene::WifiAp.prev_for_model(false), Scene::Splash);
        assert!(Scene::MeshCoreListen.is_c153_only());
        assert!(Scene::MeshCoreTest.is_c153_only());
        assert!(Scene::Nfc.is_c153_only());
        assert!(!Scene::Splash.is_c153_only());
        assert!(!Scene::WifiAp.is_c153_only());
        assert_eq!(Scene::Tones.prev(), Scene::Shapes);
        assert_eq!(Scene::Shapes.prev(), Scene::Legend);
        assert_eq!(Scene::Legend.prev(), Scene::Bluetooth);
        assert_eq!(Scene::Bluetooth.prev(), Scene::WifiSurvey);
        assert_eq!(Scene::WifiSurvey.prev(), Scene::WifiAp);
        assert_eq!(Scene::WifiAp.prev(), Scene::Nfc);
        assert_eq!(Scene::Nfc.prev(), Scene::MeshCoreTest);
        assert_eq!(Scene::MeshCoreTest.prev(), Scene::MeshCoreListen);
        assert_eq!(Scene::MeshCoreListen.prev(), Scene::Splash);
        assert!(Scene::Tones.uses_gray());
        assert!(!Scene::Splash.uses_gray());
        assert!(!Scene::Legend.uses_gray());
        assert!(!Scene::Bluetooth.uses_gray());
        assert!(!Scene::WifiSurvey.uses_gray());
        assert!(!Scene::WifiAp.uses_gray());
        assert!(!Scene::Nfc.uses_gray());
        assert!(!Scene::MeshCoreTest.uses_gray());
        assert!(!Scene::MeshCoreListen.uses_gray());
        assert!(!Scene::Shapes.uses_gray());
        assert!(!Scene::Targets.uses_gray());
        assert_eq!(Scene::ALL.len(), 11);
        let mut buf = [0u8; SCENE_CAPACITY];
        assert_eq!(
            format_scene(Scene::Splash, &mut buf).unwrap(),
            "simple-debug: scene=splash"
        );
        assert_eq!(
            format_scene(Scene::MeshCoreListen, &mut buf).unwrap(),
            "simple-debug: scene=meshcore_listen"
        );
        assert_eq!(
            format_scene(Scene::Nfc, &mut buf).unwrap(),
            "simple-debug: scene=nfc"
        );
        assert_eq!(
            format_scene(Scene::MeshCoreTest, &mut buf).unwrap(),
            "simple-debug: scene=meshcore_test"
        );
        assert_eq!(
            format_scene(Scene::Bluetooth, &mut buf).unwrap(),
            "simple-debug: scene=bluetooth"
        );
        assert_eq!(
            format_scene(Scene::WifiSurvey, &mut buf).unwrap(),
            "simple-debug: scene=wifi_survey"
        );
        assert_eq!(
            format_scene(Scene::WifiAp, &mut buf).unwrap(),
            "simple-debug: scene=wifi_ap"
        );
        let mut lamp = [0u8; LAMP_CAPACITY];
        assert_eq!(
            format_lamp(1024, &mut lamp).unwrap(),
            "simple-debug: lamp=1024"
        );
        let mut vol = [0u8; VOLUME_CAPACITY];
        assert_eq!(
            format_volume(75, &mut vol).unwrap(),
            "simple-debug: volume=75"
        );
        let mut snowflake = [0u8; SNOWFLAKE_CAPACITY];
        assert_eq!(
            format_snowflake(1234, &mut snowflake).unwrap(),
            "simple-debug: snowflake us=1234"
        );
        let mut pair = [0u8; PAIR_CAPACITY];
        assert_eq!(
            format_pair_pin(123456, &mut pair).unwrap(),
            "simple-debug: pair pin=123456"
        );
        assert_eq!(
            format_pair_pin(789, &mut pair).unwrap(),
            "simple-debug: pair pin=000789"
        );
        assert_eq!(format_pair_ok(&mut pair).unwrap(), "simple-debug: pair ok");
        assert_eq!(
            format_pair_fail("timeout", &mut pair).unwrap(),
            "simple-debug: pair fail=timeout"
        );
        assert_eq!(
            format_pair_state("connected", &mut pair).unwrap(),
            "simple-debug: pair state=connected"
        );
        let mut survey_buf = [0u8; WIFI_SURVEY_CAPACITY];
        assert_eq!(
            format_wifi_survey("count=5", &mut survey_buf).unwrap(),
            "simple-debug: wifi_survey count=5"
        );
        let mut ap_buf = [0u8; WIFI_AP_CAPACITY];
        assert_eq!(
            format_wifi_ap("state=active", &mut ap_buf).unwrap(),
            "simple-debug: wifi_ap state=active"
        );
        let mut http_buf = [0u8; WIFI_HTTP_CAPACITY];
        assert_eq!(
            format_wifi_http(1, "/", &mut http_buf).unwrap(),
            "simple-debug: wifi_http req=1 path=/"
        );
        let mut imu_buf = [0u8; IMU_CAPACITY];
        assert_eq!(
            format_imu("Portrait0", 0, -16384, 0, &mut imu_buf).unwrap(),
            "simple-debug: imu pose=Portrait0 x=0 y=-16384 z=0"
        );
        assert_eq!(BUTTON_HOLD_PCM_MS, 1_000);
    }

    #[test]
    fn nfc_tag_formats_with_masked_uid() {
        let mut buf = [0u8; NFC_TAG_CAPACITY];
        let line = format_nfc_tag(
            &NfcTagSample {
                atqa: 0x0004,
                sak: 0x08,
                uid_len: 4,
                uid_first: 0x08,
                uid_last: 0x2C,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(
            line,
            "simple-debug: nfc_tag type=iso14443a atqa=0004 sak=08 len=4 uid=08..2c"
        );
    }

    #[test]
    fn nfc_app_formats_smart_card_app() {
        let mut buf = [0u8; NFC_APP_CAPACITY];
        let line = format_nfc_app(
            &NfcAppSample {
                kind: NfcAppKind::Fido,
                ver_major: 2,
                ver_minor: 0,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(line, "simple-debug: nfc_app app=fido ver=2.0");

        let yubi_line = format_nfc_app(
            &NfcAppSample {
                kind: NfcAppKind::YubiKey,
                ver_major: 5,
                ver_minor: 0,
            },
            &mut buf,
        )
        .unwrap();
        assert_eq!(yubi_line, "simple-debug: nfc_app app=yubikey ver=5.0");
    }

    #[test]
    fn lora_tx_and_rx_formatting() {
        let mut tx_buf = [0u8; LORA_TX_CAPACITY];
        let tx_line = format_lora_tx(
            &LoraTxSample {
                freq_khz: 915_000,
                pwr_dbm: 14,
                sf: 7,
                bw_khz: 125,
                time_ms: 58,
                ok: true,
            },
            &mut tx_buf,
        )
        .unwrap();
        assert_eq!(
            tx_line,
            "simple-debug: lora_tx freq=915.000 pwr=14 sf=7 bw=125 time_ms=58 status=ok"
        );

        let mut rx_buf = [0u8; LORA_RX_CAPACITY];
        let rx_line = format_lora_rx(
            &LoraRxSample {
                freq_khz: 917_625,
                rssi: -84,
                snr: 7,
                len: 16,
                first_byte: 0xFF,
                last_byte: 0x0A,
            },
            &mut rx_buf,
        )
        .unwrap();
        assert_eq!(
            rx_line,
            "simple-debug: lora_rx freq=917.625 rssi=-84 snr=7 len=16 preview=ff..0a"
        );

        let mut scan_buf = [0u8; LORA_SCAN_CAPACITY];
        let scan_line = format_lora_scan(
            &LoraScanSample {
                slot: 62,
                freq_khz: 917_625,
                rssi: -84,
                packets: 3,
            },
            &mut scan_buf,
        )
        .unwrap();
        assert_eq!(
            scan_line,
            "simple-debug: lora_scan slot=62 freq=917.625 rssi=-84 packets=3"
        );
    }

    #[test]
    fn heartbeat_truncated_when_buffer_is_tiny() {
        let mut buf = [0u8; 4];
        assert_eq!(
            format_heartbeat(
                &Snapshot {
                    t_s: 1,
                    btn_a: false,
                    btn_b: false,
                },
                &mut buf,
            ),
            Err(FormatError::Truncated)
        );
    }
}
