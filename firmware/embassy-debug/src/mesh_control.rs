//! Bounded USB CDC OUT commands for the same MeshCore windows as the glass.
//! One USB task drains the ESP32-S3 native receive FIFO. The UI owns the
//! shared I2C bus and claims the request at the next safe panel boundary.

use core::cell::Cell;
use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::CriticalSectionMutex;
use embassy_time::{Duration, Instant, Timer};
use esp_hal::peripherals::{GPIO19, GPIO20, USB_DEVICE};
use esp_hal::usb::usb_serial_jtag::{Config, UsbSerialJtag, UsbSerialJtagRx};
use esp_hal::Blocking;

use crate::meshcore::{Command, Request};

/// USB full-speed bulk packet size and maximum command-line storage.
const LINE_BYTES: usize = 64;
/// Poll cadence while leaving room for the panel, radio and heartbeat tasks.
const USB_POLL: Duration = Duration::from_millis(10);
/// Expire an unclaimed command before the host's begin timeout so it cannot
/// launch later after the host gives up.
const REQUEST_TTL: Duration = Duration::from_secs(10);

/// Single application session shared by the USB receiver and UI task.
#[derive(Clone, Copy, Default)]
struct State {
    /// One request awaiting the UI task, with its queue time.
    queued: Option<(Request, Instant)>,
    /// The active request ID and its latched cancellation bit.
    running: Option<(u32, bool)>,
}

/// Only short copies and queue updates run in a critical section.
static STATE: CriticalSectionMutex<Cell<State>> = CriticalSectionMutex::new(Cell::new(State {
    queued: None,
    running: None,
}));

/// A host command and a physical tap must share the same session slot.
/// Return an expired host ID so the caller can report rejection over CDC.
pub(crate) fn take() -> Option<Request> {
    let (request, queued) = STATE.lock(|slot| {
        let mut state = slot.get();
        let queued = state.queued.take();
        slot.set(state);
        queued
    })?;
    if queued.elapsed() >= REQUEST_TTL {
        reject(request.id, "expired");
        return None;
    }
    Some(request)
}

/// Reserve a session before attempting a visible Stop frame. A host stop
/// received while SPI2 is painting can then prevent the first SetTx.
pub(crate) fn begin(id: u32) {
    STATE.lock(|slot| {
        let mut state = slot.get();
        state.running = Some((id, false));
        slot.set(state);
    });
}

/// Report whether the host withdrew this running request.
pub(crate) fn stopped(id: u32) -> bool {
    STATE.lock(|slot| slot.get().running == Some((id, true)))
}

/// Free the session slot only after verified shutdown or after preflight fails.
pub(crate) fn end() {
    STATE.lock(|slot| {
        let mut state = slot.get();
        state.running = None;
        slot.set(state);
    });
}

/// Report a command which could not start. A preceding session may still be active.
pub(crate) fn reject(id: u32, reason: &str) {
    crate::cdc::line(format_args!(
        "meshcore id={id} event=rejected reason={reason}"
    ));
}

/// Apply one parsed USB command. A Stop can only affect its own request ID.
fn handle(command: Command) {
    let rejected = STATE.lock(|slot| {
        let mut state = slot.get();
        let rejected = match command {
            Command::Start(request) if state.queued.is_some() || state.running.is_some() => {
                Some((request.id, "busy"))
            }
            Command::Start(request) => {
                state.queued = Some((request, Instant::now()));
                None
            }
            Command::Stop(id) => {
                let queued = state.queued.is_some_and(|(request, _)| request.id == id);
                if queued {
                    state.queued = None;
                }
                if state.running.is_some_and(|(active, _)| active == id) {
                    state.running = Some((id, true));
                }
                queued.then_some((id, "stopped"))
            }
        };
        slot.set(state);
        rejected
    });
    if let Some((id, reason)) = rejected {
        reject(id, reason);
    }
}

/// Claim the integrated USB receive FIFO on its native D+/D− pads. The
/// transmitter continues to be serviced by esp-println's CDC telemetry.
pub(crate) fn start_usb(
    spawner: Spawner,
    usb: USB_DEVICE<'static>,
    dp: GPIO20<'static>,
    dm: GPIO19<'static>,
) {
    match UsbSerialJtag::new(usb, dp, dm, Config::default()) {
        Ok(usb) => {
            let (rx, _) = usb.split();
            spawner.spawn(receive(rx).expect("one USB command receiver"));
        }
        Err(_) => crate::cdc::line(format_args!(
            "meshcore control=unavailable reason=usb_config"
        )),
    }
}

/// Reassemble lines across USB packets. Overflow discards the whole line,
/// including any suffix that happens to be a valid command.
#[embassy_executor::task]
async fn receive(mut rx: UsbSerialJtagRx<'static, Blocking>) {
    let mut buf = [0; LINE_BYTES];
    let mut line = [0; LINE_BYTES];
    let mut len = 0;
    let mut discard = false;
    loop {
        let count = rx.read_buffered(&mut buf).unwrap_or(0);
        for &byte in &buf[..count] {
            if byte == b'\n' {
                if !discard {
                    if let Some(command) = core::str::from_utf8(&line[..len])
                        .ok()
                        .and_then(Command::parse)
                    {
                        handle(command);
                    }
                }
                len = 0;
                discard = false;
            } else if !discard {
                if let Some(slot) = line.get_mut(len) {
                    *slot = byte;
                    len += 1;
                } else {
                    discard = true;
                }
            }
        }
        Timer::after(USB_POLL).await;
    }
}
