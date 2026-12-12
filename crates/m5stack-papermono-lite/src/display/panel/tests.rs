use core::cell::RefCell;
use core::convert::Infallible;
use core::future::Future;
use core::pin::pin;
use core::task::{Context, Poll, Waker};
use std::collections::VecDeque;
use std::vec::Vec;

use embedded_hal::{digital, spi};

use super::*;
use crate::display::{DEEP_SLEEP, MASTER_ACTIVATION, PARTIALS_BEFORE_FULL};

#[derive(Clone, Copy)]
enum Pulse {
    Timed { rise: u64, fall: u64 },
    Missing,
    StuckHigh,
}

const PULSE: Pulse = Pulse::Timed { rise: 5, fall: 9 };

struct Trace {
    ms: u64,
    busy: Option<(u64, u64)>,
    dc_high: bool,
    cs_high: bool,
    pulses: VecDeque<Pulse>,
    commands: Vec<u8>,
    writes: usize,
    reset_edges: Vec<(u64, bool)>,
    fail_opcode: Option<u8>,
    fail_ram_write: bool,
}

impl Trace {
    fn new(pulses: impl IntoIterator<Item = Pulse>) -> RefCell<Self> {
        RefCell::new(Self {
            ms: 0,
            busy: None,
            dc_high: false,
            cs_high: true,
            pulses: pulses.into_iter().collect(),
            commands: Vec::new(),
            writes: 0,
            reset_edges: Vec::new(),
            fail_opcode: None,
            fail_ram_write: false,
        })
    }
}

struct Spi<'a>(&'a RefCell<Trace>);

impl spi::ErrorType for Spi<'_> {
    type Error = spi::ErrorKind;
}

impl SpiBus for Spi<'_> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        let mut trace = self.0.borrow_mut();
        trace.writes += 1;
        assert!(!trace.cs_high);
        if trace.dc_high {
            if trace.fail_ram_write && bytes.len() == OTP_BYTES_PER_ROW {
                return Err(spi::ErrorKind::Other);
            }
            return Ok(());
        }
        assert_eq!(bytes.len(), 1);
        let opcode = bytes[0];
        trace.commands.push(opcode);
        if trace.fail_opcode == Some(opcode) {
            return Err(spi::ErrorKind::Other);
        }
        if opcode == MASTER_ACTIVATION {
            let pulse = trace.pulses.pop_front().expect("script each activation");
            trace.busy = match pulse {
                Pulse::Timed { rise, fall } => Some((trace.ms + rise, trace.ms + fall)),
                Pulse::Missing => None,
                Pulse::StuckHigh => Some((trace.ms, u64::MAX)),
            };
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }

    fn read(&mut self, _: &mut [u8]) -> Result<(), Self::Error> {
        unreachable!("the panel is write-only");
    }

    fn transfer(&mut self, _: &mut [u8], _: &[u8]) -> Result<(), Self::Error> {
        unreachable!("the panel is write-only");
    }

    fn transfer_in_place(&mut self, _: &mut [u8]) -> Result<(), Self::Error> {
        unreachable!("the panel is write-only");
    }
}

enum Pin<'a> {
    Cs(&'a RefCell<Trace>),
    Dc(&'a RefCell<Trace>),
}

impl Pin<'_> {
    fn set(&self, high: bool) {
        match self {
            Self::Cs(trace) => trace.borrow_mut().cs_high = high,
            Self::Dc(trace) => trace.borrow_mut().dc_high = high,
        }
    }
}

impl digital::ErrorType for Pin<'_> {
    type Error = Infallible;
}

impl OutputPin for Pin<'_> {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        self.set(false);
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Self::Error> {
        self.set(true);
        Ok(())
    }
}

struct Control<'a>(&'a RefCell<Trace>);

impl PanelControl for Control<'_> {
    type ResetError = Infallible;

    fn set_reset_high(&mut self, high: bool) -> Result<(), Self::ResetError> {
        let mut trace = self.0.borrow_mut();
        let ms = trace.ms;
        trace.reset_edges.push((ms, high));
        if !high {
            trace.busy = None;
        }
        Ok(())
    }

    fn busy_high(&mut self) -> bool {
        let trace = self.0.borrow();
        trace
            .busy
            .is_some_and(|(rise, fall)| (rise..fall).contains(&trace.ms))
    }

    fn now_ms(&self) -> u64 {
        self.0.borrow().ms
    }

    async fn delay_ms(&mut self, ms: u64) {
        self.0.borrow_mut().ms += ms;
    }
}

fn fixture(trace: &RefCell<Trace>) -> (OtpPanel<Spi<'_>, Pin<'_>, Pin<'_>>, Control<'_>) {
    (
        OtpPanel::new(Ssd1677::new(Spi(trace), Pin::Dc(trace), Pin::Cs(trace))),
        Control(trace),
    )
}

fn run<F: Future>(operation: F) -> F::Output {
    let mut operation = pin!(operation);
    match operation
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("the fake timer advances synchronously"),
    }
}

fn white_row(_: u16, row: &mut OtpRow) {
    row.fill(MONO_WHITE);
}

#[test]
fn delayed_busy_pulses_complete_both_mono_activations() {
    let trace = Trace::new([PULSE, PULSE]);
    let (mut panel, mut control) = fixture(&trace);
    assert!(matches!(
        run(panel.clear_mono(&mut control)),
        Ok(OtpRefresh::MonoFull)
    ));
    assert!(!panel.mono_full_due());
    let trace = trace.borrow();
    assert!(trace.pulses.is_empty());
    assert_eq!(trace.commands.last(), Some(&DEEP_SLEEP));
    assert!(trace.cs_high);
}

#[test]
fn missing_busy_rise_stops_either_mono_stage() {
    for pulses in [std::vec![Pulse::Missing], std::vec![PULSE, Pulse::Missing]] {
        let first_stage = pulses.len() == 1;
        let trace = Trace::new(pulses);
        let (mut panel, mut control) = fixture(&trace);
        assert!(matches!(
            run(panel.clear_mono(&mut control)),
            Err(RefreshError::BusyRiseTimeout)
        ));
        let trace = trace.borrow();
        assert_eq!(trace.commands.last(), Some(&MASTER_ACTIVATION));
        assert_eq!(trace.commands.contains(&WRITE_RAM_RED), !first_stage);
        assert!(!trace.commands.contains(&DEEP_SLEEP));
        assert!(panel.mono_full_due());
    }
}

#[test]
fn failed_partial_stops_without_ram_sync_and_recovery_waits_before_reset() {
    let trace = Trace::new([PULSE, PULSE, PULSE, Pulse::StuckHigh, PULSE, PULSE]);
    let (mut panel, mut control) = fixture(&trace);
    run(panel.clear_mono(&mut control)).unwrap();
    // A known deep sleep is woken by reset even if BUSY is high in sleep.
    trace.borrow_mut().busy = Some((0, u64::MAX));
    assert!(matches!(
        run(panel.paint_mono_rows(&mut control, white_row)),
        Ok(OtpRefresh::Partial)
    ));
    trace.borrow_mut().commands.clear();

    assert!(matches!(
        run(panel.paint_mono_rows(&mut control, white_row)),
        Err(RefreshError::BusyFallTimeout)
    ));
    assert!(panel.mono_full_due());
    assert_eq!(panel.partials, 1);
    let reset_edges = trace.borrow().reset_edges.len();
    {
        let trace = trace.borrow();
        assert_eq!(trace.commands.last(), Some(&MASTER_ACTIVATION));
        assert!(!trace.commands.contains(&SW_RESET));
        assert!(!trace.commands.contains(&WRITE_RAM_RED));
        assert!(!trace.commands.contains(&DEEP_SLEEP));
    }

    trace.borrow_mut().commands.clear();
    assert!(matches!(
        run(panel.paint_mono_rows(&mut control, white_row)),
        Err(RefreshError::IdleTimeout)
    ));
    assert!(trace.borrow().commands.is_empty());
    assert_eq!(trace.borrow().reset_edges.len(), reset_edges);

    let idle_at = control.now_ms() + 8;
    trace.borrow_mut().busy.as_mut().unwrap().1 = idle_at;
    assert!(matches!(
        run(panel.paint_mono_rows(&mut control, white_row)),
        Ok(OtpRefresh::MonoFull)
    ));
    assert_eq!(trace.borrow().reset_edges[reset_edges], (idle_at, false));
    assert_eq!(panel.partials, 0);
}

#[test]
fn ram_transfer_failure_releases_chip_select_and_stops_commands() {
    let trace = Trace::new([]);
    trace.borrow_mut().fail_ram_write = true;
    let (mut panel, mut control) = fixture(&trace);
    assert!(matches!(
        run(panel.clear_mono(&mut control)),
        Err(RefreshError::Spi(SpiError::Spi(spi::ErrorKind::Other)))
    ));
    let trace = trace.borrow();
    assert!(trace.cs_high);
    assert_eq!(trace.commands.last(), Some(&WRITE_RAM_BW));
    assert!(panel.mono_full_due());
}

#[test]
fn sleep_write_failure_does_not_charge_the_partial_budget() {
    let trace = Trace::new([PULSE, PULSE, PULSE]);
    let (mut panel, mut control) = fixture(&trace);
    run(panel.clear_mono(&mut control)).unwrap();
    trace.borrow_mut().fail_opcode = Some(DEEP_SLEEP);
    assert!(matches!(
        run(panel.paint_mono_rows(&mut control, white_row)),
        Err(RefreshError::Spi(SpiError::Spi(spi::ErrorKind::Other)))
    ));
    assert_eq!(panel.partials, 0);
    assert!(panel.mono_full_due());
    let trace = trace.borrow();
    assert!(trace.cs_high);
    assert_eq!(trace.commands.last(), Some(&DEEP_SLEEP));
}

#[test]
fn ten_completed_partials_force_a_full_update() {
    let trace = Trace::new([PULSE; PARTIALS_BEFORE_FULL as usize + 4]);
    let (mut panel, mut control) = fixture(&trace);
    run(panel.clear_mono(&mut control)).unwrap();
    for _ in 0..PARTIALS_BEFORE_FULL {
        assert!(matches!(
            run(panel.paint_mono_rows(&mut control, white_row)),
            Ok(OtpRefresh::Partial)
        ));
    }
    assert!(matches!(
        run(panel.paint_mono_rows(&mut control, white_row)),
        Ok(OtpRefresh::MonoFull)
    ));
    assert!(trace.borrow().pulses.is_empty());
}

#[test]
fn invalid_plane_lengths_leave_spi_reset_and_refresh_state_untouched() {
    let trace = Trace::new([PULSE; 4]);
    let (mut panel, mut control) = fixture(&trace);
    run(panel.clear_mono(&mut control)).unwrap();
    run(panel.paint_mono_rows(&mut control, white_row)).unwrap();
    trace.borrow_mut().writes = 0;
    trace.borrow_mut().reset_edges.clear();

    let buffer = std::vec![0; PLANE_BYTES + 1];
    let plane = &buffer[..PLANE_BYTES];
    for invalid_len in [PLANE_BYTES - 1, PLANE_BYTES + 1] {
        let invalid = &buffer[..invalid_len];
        for (bw, red) in [(invalid, plane), (plane, invalid)] {
            let gray = run(panel.paint_gray(&mut control, bw, red));
            let mono = run(panel.paint_mono(&mut control, bw, red));
            for result in [gray, mono] {
                assert!(matches!(
                    result,
                    Err(RefreshError::InvalidPlaneLengths { bw: a, red: b })
                        if (a, b) == (bw.len(), red.len())
                ));
            }
        }
    }

    assert_eq!(trace.borrow().writes, 0);
    assert!(trace.borrow().reset_edges.is_empty());
    assert_eq!(panel.partials, 1);
    assert!(matches!(
        run(panel.paint_mono(&mut control, plane, plane)),
        Ok(OtpRefresh::Partial)
    ));
}
