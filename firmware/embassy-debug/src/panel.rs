//! Embassy adapter for the SSD1677 OTP panel on SPI2.
//!
//! The board driver owns the refresh sequences and the RAM baseline. This
//! adapter drives reset through M5IOE1 on system I2C, samples EINK_BUSY on
//! GPIO18 and yields to other Embassy tasks during waveform waits.

use core::convert::Infallible;
use core::sync::atomic::{AtomicU8, Ordering};

use embassy_time::{Duration, Instant, Timer};
use esp_hal::gpio::{Input, Level, Output, OutputConfig};
use esp_hal::spi::master::{Config, Spi};
use esp_hal::time::Rate;
use esp_hal::Blocking;
use m5stack_papermono_lite::display::panel::{
    OtpPanel, OtpRow, PanelControl, RefreshError, RESET_MS,
};
use m5stack_papermono_lite::display::{self, OtpRefresh};
use m5stack_papermono_lite::ssd1677_otp::{Error as SpiError, Ssd1677};
use m5stack_papermono_lite::{ioe1, pins};
use papermono_log::PanelStamp;

use crate::cdc;
use crate::ioe::{self, SysI2c};

/// SPI2, EINK_DC (GPIO17) and EINK_CS (GPIO16), held by the UI task.
type Epd = OtpPanel<Spi<'static, Blocking>, Output<'static>, Output<'static>>;

/// A timeout on GPIO18, an SPI2 transfer error, or a reset error on system I2C.
pub type PanelError = RefreshError<
    SpiError<esp_hal::spi::Error, Infallible, Infallible>,
    esp_hal::i2c::master::Error,
>;

/// Target mark primitive generated one row at a time in SSD1677 RAM order.
#[derive(Clone, Copy)]
pub enum Mark {
    /// Solid black circle centered at `(x, y)` with radius `r`.
    Disk { x: u16, y: u16, r: u16 },
    /// Horizontal line crossing the screen at ordinate `y` with thickness `half * 2`.
    HLine { y: u16, half: u16 },
    /// Vertical line crossing the screen at abscissa `x` with thickness `half * 2`.
    VLine { x: u16, half: u16 },
    /// Clear the field to solid white with a full monochrome refresh.
    Blank,
}

/// Owns the e-paper SPI bus and its refresh state across card changes.
pub struct Panel {
    epd: Epd,
}

const _: () = {
    assert!(pins::EPD_MOSI == 14);
    assert!(pins::EPD_SCLK == 15);
    assert!(pins::EPD_CS == 16);
    assert!(pins::EPD_DC == 17);
    assert!(pins::EPD_BUSY == 18);
    assert!(display::OTP_SPI_HZ <= display::WRITE_FSCL_MAX_HZ);
    assert!(display::OTP_PLANE_BYTES == display::PLANE_BYTES);
};

/// No completed paint is available for the heartbeat task.
const NO_STAMP: u8 = 0;
/// Completed four-gray OTP sequence.
const MODE_GRAY: u8 = 1;
/// Completed two-stage monochrome sequence.
const MODE_MONO: u8 = 2;
/// Completed monochrome partial sequence.
const MODE_PARTIAL: u8 = 3;
static LAST_MODE: AtomicU8 = AtomicU8::new(NO_STAMP);

/// Reconstructs the last confirmed OTP completion for the heartbeat task.
/// An interrupted paint clears the stamp so CDC cannot repeat stale success.
pub fn last() -> Option<PanelStamp> {
    let mode = match LAST_MODE.load(Ordering::Relaxed) {
        MODE_GRAY => OtpRefresh::GrayFull,
        MODE_MONO => OtpRefresh::MonoFull,
        MODE_PARTIAL => OtpRefresh::Partial,
        _ => return None,
    };
    Some(stamp(mode))
}

/// Format a full-window completion for CDC after all required BUSY pulses.
fn stamp(mode: OtpRefresh) -> PanelStamp {
    PanelStamp {
        mode: mode.title(),
        w: display::OTP_RAM_WIDTH,
        h: display::OTP_RAM_HEIGHT,
        busy_rose: true,
    }
}

/// Publish an update after the controller has accepted Deep Sleep Mode 1.
/// On errors, report the stage and let the UI continue processing buttons.
fn report(result: Result<OtpRefresh, PanelError>) -> Result<(), PanelError> {
    match result {
        Ok(mode) => {
            let id = match mode {
                OtpRefresh::GrayFull => MODE_GRAY,
                OtpRefresh::MonoFull => MODE_MONO,
                OtpRefresh::Partial => MODE_PARTIAL,
            };
            LAST_MODE.store(id, Ordering::Relaxed);
            cdc::panel(&stamp(mode));
            Ok(())
        }
        Err(error) => {
            if !matches!(error, RefreshError::InvalidPlaneLengths { .. }) {
                LAST_MODE.store(NO_STAMP, Ordering::Relaxed);
            }
            esp_println::println!("simple-debug: panel_error {error:?}");
            Err(error)
        }
    }
}

/// Borrow the system I2C bus for the expander reset and GPIO18 for BUSY.
struct Control<'a> {
    i2c: &'a mut SysI2c,
    busy: &'a Input<'static>,
}

impl PanelControl for Control<'_> {
    type ResetError = esp_hal::i2c::master::Error;

    /// Drive EPD_RST as a push-pull M5IOE1 output. I2C failures stop the paint.
    fn set_reset_high(&mut self, high: bool) -> Result<(), Self::ResetError> {
        ioe::set_push_pull_output(self.i2c, ioe1::EPD_RST, high)
    }

    /// Sample the active-high GPIO18 input and share its level with the heartbeat.
    fn busy_high(&mut self) -> bool {
        let high = self.busy.is_high();
        crate::share::BUSY.store(high, Ordering::Relaxed);
        high
    }

    /// Read Embassy's monotonic time for the board driver's BUSY budgets.
    fn now_ms(&self) -> u64 {
        Instant::now().as_millis()
    }

    /// Yield during reset settling, waveform polls, RAM writes and sleep settling.
    async fn delay_ms(&mut self, ms: u64) {
        Timer::after(Duration::from_millis(ms)).await;
    }
}

/// Enable EPD_VDD through M5IOE1 and configure SPI2 and its control pins.
/// A rail or SPI setup failure leaves the caller on the heartbeat path. The
/// first UI paint initializes the controller so panel timeouts reach navigation.
pub async fn begin(
    i2c: &mut SysI2c,
    spi2: esp_hal::peripherals::SPI2<'static>,
    mosi: esp_hal::gpio::AnyPin<'static>,
    sclk: esp_hal::gpio::AnyPin<'static>,
    cs: esp_hal::gpio::AnyPin<'static>,
    dc: esp_hal::gpio::AnyPin<'static>,
) -> Option<Panel> {
    ioe::set_push_pull_output(i2c, ioe1::EPD_VDD_ENABLE, true).ok()?;
    Timer::after(Duration::from_millis(RESET_MS)).await;

    let spi = Spi::new(
        spi2,
        Config::default().with_frequency(Rate::from_hz(display::OTP_SPI_HZ)),
    )
    .ok()?
    .with_mosi(mosi)
    .with_sck(sclk);
    // CS starts deasserted, DC starts in command mode.
    let cs = Output::new(cs, Level::High, OutputConfig::default());
    let dc = Output::new(dc, Level::Low, OutputConfig::default());
    Some(Panel {
        epd: OtpPanel::new(Ssd1677::new(spi, dc, cs)),
    })
}

impl Panel {
    /// Send the USB-down gray planes on SPI2 and await the OTP waveform on GPIO18.
    pub async fn paint_gray(
        &mut self,
        i2c: &mut SysI2c,
        bw: &[u8],
        red: &[u8],
        busy: &Input<'static>,
    ) -> Result<(), PanelError> {
        report(
            self.epd
                .paint_gray(&mut Control { i2c, busy }, bw, red)
                .await,
        )
    }

    /// Paint monochrome using the shared ten-partial budget and RAM baseline.
    /// A BUSY or transport failure forces a later full refresh.
    pub async fn paint_mono_fast(
        &mut self,
        i2c: &mut SysI2c,
        bw: &[u8],
        red: &[u8],
        busy: &Input<'static>,
    ) -> Result<(), PanelError> {
        report(
            self.epd
                .paint_mono(&mut Control { i2c, busy }, bw, red)
                .await,
        )
    }

    /// Establish a completed white baseline on SPI2 before accepting target hits.
    pub async fn enter_mono(
        &mut self,
        i2c: &mut SysI2c,
        busy: &Input<'static>,
    ) -> Result<(), PanelError> {
        report(self.epd.clear_mono(&mut Control { i2c, busy }).await)
    }

    /// Draw a touch target. A due full refresh clears the glass first, and any
    /// reset, write or BUSY failure stops before drawing or scoring the target.
    pub async fn paint(
        &mut self,
        i2c: &mut SysI2c,
        mark: Mark,
        busy: &Input<'static>,
    ) -> Result<(), PanelError> {
        if matches!(mark, Mark::Blank) {
            return self.enter_mono(i2c, busy).await;
        }
        if self.epd.mono_full_due() {
            self.enter_mono(i2c, busy).await?;
        }
        report(
            self.epd
                .paint_mono_rows(&mut Control { i2c, busy }, |y, row| {
                    fill_mark_row(row, y, mark)
                })
                .await,
        )
    }
}

/// Pack one target row into a 100-byte stack buffer for the SPI2 RAM write.
/// Native RAM X runs along physical USB-down Y. A set bit is white.
fn fill_mark_row(row: &mut OtpRow, ram_y: u16, mark: Mark) {
    row.fill(0xFF);
    for ram_x in 0..display::OTP_RAM_WIDTH {
        let (px, py) = display::otp_ram_to_usb_down(ram_x, ram_y);
        if mark_hit(mark, px, py) {
            row[usize::from(ram_x / 8)] &= !(0x80 >> (ram_x % 8));
        }
    }
}

/// Test the target shape in physical USB-down coordinates without bus access.
fn mark_hit(mark: Mark, px: u16, py: u16) -> bool {
    match mark {
        Mark::Disk { x, y, r } => {
            let dx = i32::from(px) - i32::from(x);
            let dy = i32::from(py) - i32::from(y);
            dx * dx + dy * dy <= i32::from(r) * i32::from(r)
        }
        Mark::HLine { y, half } => py.abs_diff(y) <= half,
        Mark::VLine { x, half } => px.abs_diff(x) <= half,
        Mark::Blank => false,
    }
}
