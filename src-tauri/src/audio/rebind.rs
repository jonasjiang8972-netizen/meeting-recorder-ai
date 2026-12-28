//! Keeps a capture bound to the current output device (F-03): polls the
//! default device and restarts the capture when it, or its sample rate, changes.

use super::{CaptureEvent, EventFn};
use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub uid: String,
    /// Bluetooth headsets change rate when a call opens their microphone.
    pub rate: u32,
    pub name: String,
}

impl Output {
    fn same_stream(&self, o: &Output) -> bool {
        self.uid == o.uid && self.rate == o.rate
    }
}

/// Runs until `stop`. `capture` was started while the output was `bound`.
/// `start` must work only after the previous capture is dropped.
pub fn follow<C>(
    track: &'static str,
    stop: &AtomicBool,
    every: Duration,
    capture: C,
    mut bound: Option<Output>,
    mut output: impl FnMut() -> Option<Output>,
    mut start: impl FnMut() -> Result<C>,
    events: &EventFn,
) {
    let mut capture = Some(capture);
    let mut last_error = String::new();
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(every);
        // No output device for a moment (mid-switch): keep what we have.
        let Some(now) = output() else { continue };
        if capture.is_some() && bound.as_ref().is_some_and(|b| b.same_stream(&now)) {
            continue;
        }
        if stop.load(Ordering::SeqCst) {
            break;
        }
        capture = None;
        match start() {
            Ok(c) => {
                capture = Some(c);
                last_error.clear();
                if bound.as_ref().is_none_or(|b| b.uid != now.uid) {
                    events(CaptureEvent::DeviceChanged { track, device: now.name.clone() });
                }
                // Starting may itself change the device's rate; compare against
                // the settled value or this would restart forever.
                bound = Some(output().filter(|o| o.uid == now.uid).unwrap_or(now));
            }
            Err(e) => {
                // Retried on every tick; reported once.
                let message = format!("{e:#}");
                if message != last_error {
                    events(CaptureEvent::Error { track, message: message.clone() });
                    last_error = message;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn out(uid: &str, rate: u32) -> Option<Output> {
        Some(Output { uid: uid.into(), rate, name: uid.to_uppercase() })
    }

    /// Plays `outputs` one per poll; `fail` start calls fail first.
    fn run(outputs: Vec<Option<Output>>, fail: usize) -> (usize, Vec<String>) {
        let stop = AtomicBool::new(false);
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        let events: EventFn = Arc::new(move |e| {
            l.lock().unwrap().push(match e {
                CaptureEvent::DeviceChanged { device, .. } => device,
                CaptureEvent::Error { message, .. } => message,
            })
        });
        let mut it = outputs.into_iter();
        let mut last = None;
        let mut starts = 0;
        follow(
            "system",
            &stop,
            Duration::ZERO,
            (),
            out("a", 48_000),
            || {
                match it.next() {
                    Some(o) => last = o,
                    None => stop.store(true, Ordering::SeqCst),
                }
                last.clone()
            },
            || {
                starts += 1;
                if starts <= fail {
                    anyhow::bail!("busy")
                }
                Ok(())
            },
            &events,
        );
        let log = log.lock().unwrap().clone();
        (starts, log)
    }

    #[test]
    fn same_device_is_left_alone() {
        assert_eq!(run(vec![out("a", 48_000), None, out("a", 48_000)], 0), (0, vec![]));
    }

    #[test]
    fn new_device_restarts_once_and_is_announced() {
        assert_eq!(run(vec![out("b", 48_000), out("b", 48_000), out("b", 48_000)], 0), (1, vec!["B".to_string()]));
    }

    #[test]
    fn rate_change_restarts_silently() {
        assert_eq!(run(vec![out("a", 16_000), out("a", 16_000), out("a", 16_000)], 0), (1, vec![]));
    }

    #[test]
    fn rate_changed_by_the_restart_does_not_loop() {
        assert_eq!(run(vec![out("b", 48_000), out("b", 44_100), out("b", 44_100), out("b", 44_100)], 0).0, 1);
    }

    #[test]
    fn failed_restart_is_retried_and_reported_once() {
        let b = || out("b", 48_000);
        assert_eq!(run(vec![b(), b(), b(), b(), b()], 2), (3, vec!["busy".to_string(), "B".to_string()]));
    }
}
