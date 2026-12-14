//! Host-side driver for the C153 application protocol. All LoRa policy and
//! antenna evidence come from the firmware, over the existing USB CDC claim.

use std::io::{self, Read};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use papermono_log::parse::{field, records};
use papermono_log::LOG_PREFIX;

use crate::cdc_listen::{interrupt_requested, CdcListen};
use crate::Error;

/// Allow the UI to finish a pending paint, display Stop, and start SPI3.
const START_WAIT: Duration = Duration::from_secs(20);
/// A minute of RF time plus bounded configuration, chip cleanup and CDC output.
const SESSION_WAIT: Duration = Duration::from_secs(72);
/// After interruption, keep reading until the device reports verified park.
const STOP_WAIT: Duration = Duration::from_secs(8);
const MAX_LINE_BYTES: usize = 256;

/// Run a passive listen. Start the active window only after a normal, parked
/// completion, so a physical stop or Ctrl-C during listen ends the whole check.
pub(crate) fn check(port: &str, active: bool) -> Result<(), Error> {
    let mut usb = CdcListen::open(port)?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let id = (time.subsec_nanos() ^ std::process::id()).max(1);
    let mut line = Lines::default();
    if run_pass(&mut usb, &mut line, id, "listen")? && active && !interrupt_requested() {
        run_pass(&mut usb, &mut line, id.wrapping_add(1).max(1), "active")?;
    }
    Ok(())
}

/// Assemble device lines across bulk transfers. An overlong line is discarded
/// until the next newline so its suffix cannot be mistaken for a status event.
#[derive(Default)]
struct Lines {
    bytes: Vec<u8>,
    discard: bool,
}

impl Lines {
    fn feed(&mut self, chunk: &[u8], mut record: impl FnMut(&str)) {
        for &byte in chunk {
            if byte == b'\n' {
                if !self.discard {
                    if let Ok(line) = std::str::from_utf8(&self.bytes) {
                        for parsed in records(line) {
                            record(parsed.body);
                        }
                    }
                }
                self.bytes.clear();
                self.discard = false;
            } else if !self.discard && self.bytes.len() < MAX_LINE_BYTES {
                self.bytes.push(byte);
            } else {
                self.discard = true;
            }
        }
    }
}

/// One event in the session selected by a numeric correlation ID.
#[derive(Debug, PartialEq, Eq)]
enum Event<'a> {
    Begin,
    End { reason: &'a str, parked: bool },
    Rejected(&'a str),
    Detail,
}

fn event(line: &str, id: u32) -> Option<Event<'_>> {
    let record = line.strip_prefix("meshcore ")?;
    if field(record, "id")?.parse::<u32>().ok()? != id {
        return None;
    }
    Some(match field(record, "event")? {
        "begin" => Event::Begin,
        "end" => Event::End {
            reason: field(record, "reason")?,
            parked: field(record, "parked")? == "1",
        },
        "rejected" => Event::Rejected(field(record, "reason")?),
        _ => Event::Detail,
    })
}

/// Send one explicit command, then follow only that session's responses.
/// A timeout first requests Stop and waits a bounded time for the park report.
fn run_pass(usb: &mut CdcListen, lines: &mut Lines, id: u32, mode: &str) -> Result<bool, Error> {
    let utc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|time| u32::try_from(time.as_secs()).ok())
        .unwrap_or(0);
    println!("meshcore-check: requested {mode}");
    let stop = format!("meshcore stop {id}\n");
    if let Err(error) = usb.send_line(&format!("meshcore start {id} {mode} {utc}\n")) {
        let _ = usb.send_line(&stop);
        return Err(error);
    }
    let mut deadline = Instant::now() + START_WAIT;
    let mut stopping = false;
    let mut timed_out = false;
    let mut began = false;
    let mut buf = [0; 512];
    loop {
        if !stopping && (interrupt_requested() || Instant::now() >= deadline) {
            timed_out = !interrupt_requested();
            usb.send_line(&stop)?;
            deadline = Instant::now() + STOP_WAIT;
            stopping = true;
        } else if stopping && Instant::now() >= deadline {
            let step = if began {
                "finish and confirm shutdown"
            } else {
                "acknowledge the command"
            };
            return Err(Error::Device(format!("MeshCore {mode} did not {step}")));
        }

        let read = match usb.read(&mut buf) {
            Ok(n) => n,
            Err(error) if error.kind() == io::ErrorKind::TimedOut => continue,
            Err(error) => {
                let _ = usb.send_line(&stop);
                return Err(error.into());
            }
        };
        let mut finished = None;
        lines.feed(&buf[..read], |line| {
            if let Some(event) = event(line, id) {
                println!("{LOG_PREFIX}: {line}");
                match event {
                    Event::Begin if !began => {
                        began = true;
                        if !stopping {
                            deadline = Instant::now() + SESSION_WAIT;
                        }
                    }
                    Event::End { reason, parked } => {
                        finished = Some(if !parked || reason == "fault" {
                            Err(Error::Device(format!(
                                "MeshCore {mode} ended with {reason}, parked={parked}"
                            )))
                        } else if timed_out {
                            Err(Error::Device(format!(
                                "MeshCore {mode} exceeded its host deadline before parking"
                            )))
                        } else {
                            Ok(!stopping && reason == "expired")
                        });
                    }
                    Event::Rejected("stopped") if stopping && !timed_out => {
                        finished = Some(Ok(false))
                    }
                    Event::Rejected(reason) => {
                        finished = Some(Err(Error::Device(format!(
                            "MeshCore {mode} rejected: {reason}"
                        ))));
                    }
                    _ => {}
                }
            } else if line.starts_with("lora_boot ")
                || line.starts_with("lora_fault ")
                || line.starts_with("lora_control ")
                || line.starts_with("lora_session ")
            {
                println!("{LOG_PREFIX}: {line}");
            }
        });
        if let Some(result) = finished {
            return result;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{event, Event, Lines, MAX_LINE_BYTES};

    #[test]
    fn cdc_results_are_correlated_and_require_explicit_park_evidence() {
        let line = "meshcore id=8 event=end mode=listen reason=expired parked=1 packets=0";
        assert_eq!(event(line, 7), None);
        assert_eq!(
            event(line, 8),
            Some(Event::End {
                reason: "expired",
                parked: true
            })
        );
        assert_eq!(event("meshcore id=8 event=end reason=expired", 8), None);
    }

    #[test]
    fn a_split_record_is_reassembled_after_an_oversize_line() {
        let mut lines = Lines::default();
        let mut got = Vec::new();
        lines.feed(&[b'x'; MAX_LINE_BYTES + 1], |_| panic!("overlength"));
        lines.feed(b"bad suffix\nsimple-debug: meshcore ", |_| {
            panic!("partial line")
        });
        lines.feed(b"id=2 event=begin\r\n", |line| got.push(line.to_owned()));
        assert_eq!(got, ["meshcore id=2 event=begin"]);
    }

    #[test]
    fn events_survive_glued_device_records() {
        let mut lines = Lines::default();
        let mut found = false;
        lines.feed(
            b"simple-debug: hb t=42simple-debug: meshcore id=7 event=end reason=expired parked=1\r\n",
            |body| {
                found |= event(body, 7) == Some(Event::End { reason: "expired", parked: true });
            },
        );
        assert!(found);
    }
}
