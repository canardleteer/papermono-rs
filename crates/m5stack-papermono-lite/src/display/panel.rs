//! Shared PaperMono OTP refresh sequencing on the SSD1677.

use embedded_hal::{digital::OutputPin, spi::SpiBus};
use ssd1677_otp::{Error as SpiError, Ssd1677};

use super::{
    mono_full_due, otp_ram_to_usb_down, OtpRefresh, BORDER_OTP_FULL, BORDER_OTP_PARTIAL,
    BORDER_WAVEFORM, BYTES_PER_ROW, DISPLAY_CTRL1_NORMAL, DISPLAY_UPDATE_CONTROL_1,
    DISPLAY_UPDATE_CONTROL_2, OTP_BUSY_TIMEOUT_MS, OTP_BYTES_PER_ROW, OTP_RAM_HEIGHT,
    OTP_RAM_WIDTH, OTP_SLEEP_MS, PLANE_BYTES, SW_RESET, UPDATE_SEQ_OTP_4GRAY, UPDATE_SEQ_OTP_MONO,
    UPDATE_SEQ_OTP_MONO_SYNC, UPDATE_SEQ_OTP_PARTIAL, WRITE_RAM_BW, WRITE_RAM_RED,
};

/// Reset assertion and settling delay from the M5Stack OTP demo.
pub const RESET_MS: u64 = 10;
/// PaperMono firmware's budget to observe active-high BUSY after Master Activation.
pub const BUSY_RISE_MS: u64 = 100;
const POLL_MS: u64 = 1;
const YIELD_EVERY_ROWS: u16 = 16;
const MONO_WHITE: u8 = 0xFF;

/// One MSB-first SSD1677 RAM row.
pub type OtpRow = [u8; OTP_BYTES_PER_ROW];

/// Platform control for the M5IOE1 EPD_RST and ESP32-S3 EINK_BUSY nets.
///
/// The delay future may borrow a local async executor and its timer.
#[allow(async_fn_in_trait)]
pub trait PanelControl {
    /// I/O error when writing the system-I2C expander's reset output.
    type ResetError;
    /// Drive EPD_RST to the specified level. Low asserts reset.
    fn set_reset_high(&mut self, high: bool) -> Result<(), Self::ResetError>;
    /// Sample the active-high EINK_BUSY input.
    fn busy_high(&mut self) -> bool;
    /// Read a monotonic clock in milliseconds for the BUSY deadlines.
    fn now_ms(&self) -> u64;
    /// Wait and yield to other tasks as the panel or SPI writer progresses.
    async fn delay_ms(&mut self, ms: u64);
}

/// An OTP refresh stopped before completing the requested frame.
#[derive(Debug)]
pub enum RefreshError<S, R> {
    /// One or both framebuffer slices differs from the full plane byte count.
    InvalidPlaneLengths {
        /// Length of the black/white plane in bytes.
        bw: usize,
        /// Length of the second gray plane in bytes.
        red: usize,
    },
    /// The controller did not become idle before reset or activation.
    IdleTimeout,
    /// BUSY did not assert after Master Activation.
    BusyRiseTimeout,
    /// BUSY stayed high beyond the waveform completion budget.
    BusyFallTimeout,
    /// SPI or command pin transport failed.
    Spi(S),
    /// The expander could not drive panel reset.
    Reset(R),
}

impl<S, D, C, R> From<SpiError<S, D, C>> for RefreshError<SpiError<S, D, C>, R> {
    fn from(error: SpiError<S, D, C>) -> Self {
        Self::Spi(error)
    }
}

type PanelResult<T, SPI, DC, CS, C> = Result<
    T,
    RefreshError<
        SpiError<
            <SPI as embedded_hal::spi::ErrorType>::Error,
            <DC as embedded_hal::digital::ErrorType>::Error,
            <CS as embedded_hal::digital::ErrorType>::Error,
        >,
        <C as PanelControl>::ResetError,
    >,
>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    PowerOn,
    SleepingGray,
    SleepingMono,
    Uncertain,
}

#[derive(Clone, Copy)]
enum RowOrder {
    Gray,
    Mono,
}

/// Full-frame OTP controller and monochrome RAM baseline for an enabled panel.
pub struct OtpPanel<SPI, DC, CS> {
    epd: Ssd1677<SPI, DC, CS>,
    state: State,
    partials: u8,
}

impl<SPI: SpiBus, DC: OutputPin, CS: OutputPin> OtpPanel<SPI, DC, CS> {
    /// Take ownership of the panel's SPI, DC and CS interface after enabling VDD.
    /// The first update initializes the controller with a full-refresh sequence.
    pub const fn new(epd: Ssd1677<SPI, DC, CS>) -> Self {
        Self {
            epd,
            state: State::PowerOn,
            partials: 0,
        }
    }

    /// Whether the next monochrome update needs a full baseline.
    #[must_use]
    pub fn mono_full_due(&self) -> bool {
        mono_full_due(self.state == State::SleepingMono, self.partials)
    }

    /// Paint the two USB-down framebuffer planes with the OTP four-gray waveform.
    /// Both slices must contain exactly [`PLANE_BYTES`] before a refresh can start.
    pub async fn paint_gray<C: PanelControl>(
        &mut self,
        control: &mut C,
        bw: &[u8],
        red: &[u8],
    ) -> PanelResult<OtpRefresh, SPI, DC, CS, C> {
        validate_plane_lengths(bw, red)?;
        self.wake(control).await?;
        self.software_reset(control).await?;
        self.epd.init_gray()?;
        self.write_rows(control, WRITE_RAM_BW, RowOrder::Gray, |y, row| {
            pack_gray_row(bw, y, row);
        })
        .await?;
        self.write_rows(control, WRITE_RAM_RED, RowOrder::Gray, |y, row| {
            pack_gray_row(red, y, row);
        })
        .await?;
        self.epd
            .cmd(DISPLAY_UPDATE_CONTROL_2, &[UPDATE_SEQ_OTP_4GRAY])?;
        self.activate(control).await?;
        self.finish(control, OtpRefresh::GrayFull).await
    }

    /// Combine the two USB-down framebuffer planes into a monochrome frame.
    /// Select a full update whenever the RAM baseline or partial budget requires it.
    /// Both slices must contain exactly [`PLANE_BYTES`].
    pub async fn paint_mono<C: PanelControl>(
        &mut self,
        control: &mut C,
        bw: &[u8],
        red: &[u8],
    ) -> PanelResult<OtpRefresh, SPI, DC, CS, C> {
        validate_plane_lengths(bw, red)?;
        self.paint_mono_rows(control, |y, row| pack_mono_row(bw, red, y, row))
            .await
    }

    /// Establish a full white baseline, for example before the touch target walk.
    pub async fn clear_mono<C: PanelControl>(
        &mut self,
        control: &mut C,
    ) -> PanelResult<OtpRefresh, SPI, DC, CS, C> {
        self.full_mono(control, |_, row| row.fill(MONO_WHITE)).await
    }

    /// Paint a generated monochrome frame. The caller supplies each row in RAM
    /// X-increment order, with one for white and zero for black.
    pub async fn paint_mono_rows<C: PanelControl>(
        &mut self,
        control: &mut C,
        fill: impl Fn(u16, &mut OtpRow),
    ) -> PanelResult<OtpRefresh, SPI, DC, CS, C> {
        if self.mono_full_due() {
            return self.full_mono(control, fill).await;
        }
        self.wake(control).await?;
        // OTP-Demo wake_for_partial_update keeps the RAM baseline across
        // the hardware reset. Reapply addressing and float the border.
        self.epd.apply_mono_addressing()?;
        self.epd.cmd(BORDER_WAVEFORM, &[BORDER_OTP_PARTIAL])?;
        self.write_rows(control, WRITE_RAM_BW, RowOrder::Mono, &fill)
            .await?;
        self.epd
            .cmd(DISPLAY_UPDATE_CONTROL_1, &[DISPLAY_CTRL1_NORMAL])?;
        self.epd
            .cmd(DISPLAY_UPDATE_CONTROL_2, &[UPDATE_SEQ_OTP_PARTIAL])?;
        self.activate(control).await?;
        // Keep PaperMono's previous-frame plane in sync for the next paint.
        self.write_rows(control, WRITE_RAM_RED, RowOrder::Mono, &fill)
            .await?;
        self.finish(control, OtpRefresh::Partial).await
    }

    async fn full_mono<C: PanelControl>(
        &mut self,
        control: &mut C,
        fill: impl Fn(u16, &mut OtpRow),
    ) -> PanelResult<OtpRefresh, SPI, DC, CS, C> {
        self.wake(control).await?;
        self.software_reset(control).await?;
        self.epd.init_mono()?;

        // First synchronize the controller with an inverted frame. The second
        // waveform and its RAM writes are safe only after the first BUSY pulse.
        self.epd
            .cmd(DISPLAY_UPDATE_CONTROL_2, &[UPDATE_SEQ_OTP_MONO_SYNC])?;
        self.write_rows(control, WRITE_RAM_BW, RowOrder::Mono, |y, row| {
            fill(y, row);
            for byte in row {
                *byte = !*byte;
            }
        })
        .await?;
        self.activate(control).await?;

        self.write_rows(control, WRITE_RAM_RED, RowOrder::Mono, &fill)
            .await?;
        self.write_rows(control, WRITE_RAM_BW, RowOrder::Mono, &fill)
            .await?;
        self.epd.cmd(BORDER_WAVEFORM, &[BORDER_OTP_FULL])?;
        self.epd
            .cmd(DISPLAY_UPDATE_CONTROL_2, &[UPDATE_SEQ_OTP_MONO])?;
        self.activate(control).await?;
        self.finish(control, OtpRefresh::MonoFull).await
    }

    async fn wake<C: PanelControl>(&mut self, control: &mut C) -> PanelResult<(), SPI, DC, CS, C> {
        let previous = core::mem::replace(&mut self.state, State::Uncertain);
        if previous == State::Uncertain {
            // A failed update may still be driving the panel. A confirmed
            // sleep or a fresh power-on can use the vendor reset sequence.
            Self::wait_idle(control).await?;
            // Release an open RAM transfer if its future was dropped at a yield.
            self.epd.end_ram()?;
        }
        control.set_reset_high(false).map_err(RefreshError::Reset)?;
        control.delay_ms(RESET_MS).await;
        control.set_reset_high(true).map_err(RefreshError::Reset)?;
        control.delay_ms(RESET_MS).await;
        Self::wait_idle(control).await
    }

    async fn software_reset<C: PanelControl>(
        &mut self,
        control: &mut C,
    ) -> PanelResult<(), SPI, DC, CS, C> {
        self.epd.cmd(SW_RESET, &[])?;
        control.delay_ms(RESET_MS).await;
        Self::wait_idle(control).await
    }

    async fn activate<C: PanelControl>(
        &mut self,
        control: &mut C,
    ) -> PanelResult<(), SPI, DC, CS, C> {
        Self::wait_idle(control).await?;
        self.epd.activate()?;
        if !wait_for_busy(control, true, BUSY_RISE_MS).await {
            return Err(RefreshError::BusyRiseTimeout);
        }
        if !wait_for_busy(control, false, OTP_BUSY_TIMEOUT_MS).await {
            return Err(RefreshError::BusyFallTimeout);
        }
        Ok(())
    }

    async fn wait_idle<C: PanelControl>(control: &mut C) -> PanelResult<(), SPI, DC, CS, C> {
        wait_for_busy(control, false, OTP_BUSY_TIMEOUT_MS)
            .await
            .then_some(())
            .ok_or(RefreshError::IdleTimeout)
    }

    async fn finish<C: PanelControl>(
        &mut self,
        control: &mut C,
        mode: OtpRefresh,
    ) -> PanelResult<OtpRefresh, SPI, DC, CS, C> {
        self.epd.deep_sleep_mode1()?;
        control.delay_ms(OTP_SLEEP_MS).await;
        self.state = match mode {
            OtpRefresh::GrayFull => State::SleepingGray,
            OtpRefresh::MonoFull | OtpRefresh::Partial => State::SleepingMono,
        };
        self.partials = if mode == OtpRefresh::Partial {
            self.partials + 1
        } else {
            0
        };
        Ok(mode)
    }

    async fn write_rows<C: PanelControl>(
        &mut self,
        control: &mut C,
        ram: u8,
        order: RowOrder,
        mut fill: impl FnMut(u16, &mut OtpRow),
    ) -> PanelResult<(), SPI, DC, CS, C> {
        match order {
            RowOrder::Gray => self.epd.rewind_gray()?,
            RowOrder::Mono => self.epd.rewind()?,
        }
        self.epd.begin_ram(ram)?;
        let mut row = [0; OTP_BYTES_PER_ROW];
        for y in 0..OTP_RAM_HEIGHT {
            fill(y, &mut row);
            self.epd.write_bytes(&row)?;
            if y.is_multiple_of(YIELD_EVERY_ROWS) {
                control.delay_ms(POLL_MS).await;
            }
        }
        self.epd.end_ram()?;
        Ok(())
    }
}

fn validate_plane_lengths<S, R>(bw: &[u8], red: &[u8]) -> Result<(), RefreshError<S, R>> {
    if bw.len() != PLANE_BYTES || red.len() != PLANE_BYTES {
        return Err(RefreshError::InvalidPlaneLengths {
            bw: bw.len(),
            red: red.len(),
        });
    }
    Ok(())
}

async fn wait_for_busy(control: &mut impl PanelControl, high: bool, timeout_ms: u64) -> bool {
    let deadline = control.now_ms().saturating_add(timeout_ms);
    loop {
        if control.busy_high() == high {
            return true;
        }
        if control.now_ms() >= deadline {
            return false;
        }
        control.delay_ms(POLL_MS).await;
    }
}

fn pack_gray_row(plane: &[u8], ram_y: u16, row: &mut OtpRow) {
    for (byte_i, slot) in row.iter_mut().enumerate() {
        *slot = 0;
        for bit in 0..8 {
            let ram_x = OTP_RAM_WIDTH - 1 - ((byte_i as u16) * 8 + bit);
            let (x, y) = otp_ram_to_usb_down(ram_x, ram_y);
            if framebuffer_bit(plane, x, y) {
                *slot |= 0x80 >> bit;
            }
        }
    }
}

fn pack_mono_row(bw: &[u8], red: &[u8], ram_y: u16, row: &mut OtpRow) {
    row.fill(MONO_WHITE);
    for ram_x in 0..OTP_RAM_WIDTH {
        let (x, y) = otp_ram_to_usb_down(ram_x, ram_y);
        if framebuffer_bit(bw, x, y) || framebuffer_bit(red, x, y) {
            row[usize::from(ram_x / 8)] &= !(0x80 >> (ram_x % 8));
        }
    }
}

fn framebuffer_bit(plane: &[u8], x: u16, y: u16) -> bool {
    let i = usize::from(y) * BYTES_PER_ROW + usize::from(x) / 8;
    plane[i] & (0x80 >> (x % 8)) != 0
}

#[cfg(test)]
mod tests;
