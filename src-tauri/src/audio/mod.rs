//! Audio capture (architecture PRD 4.1).
//!
//! * Microphone: cpal default input device, all platforms.
//! * System audio:
//!   - macOS 14.2+: Core Audio Process Tap (Swift bridge, `macos_tap.rs`).
//!   - Windows: WASAPI loopback (cpal input stream on the default output device).
//!   - Linux: not supported (development builds record the mic only).
//!
//! Every source delivers mono f32 frames plus the native sample rate to a sink.
//! cpal streams are not `Send` on every platform, so each one lives on its own
//! thread, which also watches for default-device changes and rebuilds the
//! stream (F-03: recover within 3 s). The macOS tap does the same (`rebind.rs`).

#[cfg(target_os = "macos")]
mod macos_tap;
#[cfg(any(target_os = "macos", test))]
mod rebind;
pub mod tone;

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{bounded, Receiver, Sender};
use mra_core::audio_util::to_mono;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// This system cannot capture the other side at all.
#[derive(Debug)]
pub struct Unsupported;
impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("system audio capture is only supported on Windows and macOS 14.2+")
    }
}
impl std::error::Error for Unsupported {}

/// The person (or a policy) has refused access to the microphone.
#[derive(Debug)]
pub struct PermissionDenied;
impl std::fmt::Display for PermissionDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("microphone permission denied")
    }
}
impl std::error::Error for PermissionDenied {}

/// Receives mono samples and their sample rate.
pub type Sink = Box<dyn FnMut(&[f32], u32) + Send + 'static>;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CaptureEvent {
    DeviceChanged { track: &'static str, device: String },
    Error { track: &'static str, message: String },
}

pub type EventFn = Arc<dyn Fn(CaptureEvent) + Send + Sync>;

pub struct CaptureHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    Mic,
    /// Loopback of the default output device (Windows WASAPI).
    Loopback,
}

fn device_name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "unknown".into())
}

fn default_device(host: &cpal::Host, dir: Direction) -> Option<cpal::Device> {
    match dir {
        Direction::Mic => host.default_input_device(),
        Direction::Loopback => host.default_output_device(),
    }
}

fn build_stream(
    device: &cpal::Device,
    dir: Direction,
    sink: Arc<std::sync::Mutex<Sink>>,
    broken: Sender<String>,
) -> Result<cpal::Stream> {
    let cfg = match dir {
        Direction::Mic => device.default_input_config()?,
        Direction::Loopback => device.default_output_config()?,
    };
    let channels = cfg.channels() as usize;
    let rate = cfg.sample_rate();
    let config: cpal::StreamConfig = cfg.config();
    let err_fn = move |e: cpal::Error| {
        let _ = broken.try_send(e.to_string());
    };
    macro_rules! build {
        ($t:ty, $conv:expr) => {{
            let sink = sink.clone();
            device.build_input_stream::<$t, _, _>(
                config.clone(),
                move |data: &[$t], _| {
                    let f: Vec<f32> = data.iter().map($conv).collect();
                    let mono = to_mono(&f, channels);
                    if let Ok(mut s) = sink.lock() {
                        s(&mono, rate);
                    }
                },
                err_fn,
                Some(Duration::from_secs(3)),
            )?
        }};
    }
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => build!(f32, |s: &f32| *s),
        cpal::SampleFormat::I16 => build!(i16, |s: &i16| *s as f32 / 32768.0),
        cpal::SampleFormat::I32 => build!(i32, |s: &i32| *s as f32 / 2147483648.0),
        cpal::SampleFormat::U16 => build!(u16, |s: &u16| (*s as f32 - 32768.0) / 32768.0),
        other => return Err(anyhow!("unsupported sample format {other:?}")),
    };
    stream.play()?;
    Ok(stream)
}

/// Runs a cpal stream on its own thread; rebuilds it when the default device
/// changes or the stream reports an error (headset unplugged, Bluetooth switch…).
fn spawn_cpal(track: &'static str, dir: Direction, sink: Sink, events: EventFn) -> Result<CaptureHandle> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let (ready_tx, ready_rx): (Sender<Result<()>>, Receiver<Result<()>>) = bounded(1);
    let sink = Arc::new(std::sync::Mutex::new(sink));
    let thread = std::thread::Builder::new().name(format!("capture-{track}")).spawn(move || {
        let host = cpal::default_host();
        let (broken_tx, broken_rx) = bounded::<String>(4);
        let mut current: Option<(String, cpal::Stream)> = None;
        let mut first = true;
        while !stop2.load(Ordering::SeqCst) {
            let want = default_device(&host, dir);
            let want_name = want.as_ref().map(device_name);
            let need_rebuild = match (&current, &want_name) {
                (None, Some(_)) => true,
                (Some((cur, _)), Some(w)) => cur != w,
                _ => false,
            } || broken_rx.try_recv().is_ok();
            if need_rebuild {
                current = None;
                if let Some(dev) = want {
                    match build_stream(&dev, dir, sink.clone(), broken_tx.clone()) {
                        Ok(s) => {
                            let name = device_name(&dev);
                            if !first {
                                events(CaptureEvent::DeviceChanged { track, device: name.clone() });
                            }
                            current = Some((name, s));
                            if first {
                                let _ = ready_tx.send(Ok(()));
                                first = false;
                            }
                        }
                        Err(e) => {
                            if first {
                                let _ = ready_tx.send(Err(e));
                                return;
                            }
                            events(CaptureEvent::Error { track, message: e.to_string() });
                        }
                    }
                } else if first {
                    let _ = ready_tx.send(Err(anyhow!("no {track} device")));
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        drop(current);
    })?;
    ready_rx.recv_timeout(Duration::from_secs(5)).map_err(|_| anyhow!("{track} device timed out"))??;
    Ok(CaptureHandle { stop, thread: Some(thread) })
}

pub fn start_mic(sink: Sink, events: EventFn) -> Result<CaptureHandle> {
    spawn_cpal("mic", Direction::Mic, sink, events)
}

pub fn start_system(sink: Sink, events: EventFn) -> Result<CaptureHandle> {
    #[cfg(target_os = "windows")]
    {
        spawn_cpal("system", Direction::Loopback, sink, events)
    }
    #[cfg(target_os = "macos")]
    {
        let sink = Arc::new(std::sync::Mutex::new(sink));
        // Started here, not on the thread: the first start may wait for the
        // person to answer the permission prompt.
        let tap = macos_tap::Tap::start(sink.clone())?;
        let bound = macos_tap::output();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let thread = std::thread::Builder::new().name("capture-system".into()).spawn(move || {
            let start = || macos_tap::Tap::start(sink.clone());
            rebind::follow("system", &stop2, Duration::from_millis(500), tap, bound, macos_tap::output, start, &events);
        })?;
        Ok(CaptureHandle { stop, thread: Some(thread) })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (sink, events, Direction::Loopback);
        Err(Unsupported.into())
    }
}

/// macOS: shows the permission prompt if it was never answered, and waits for
/// the answer. A refused microphone would otherwise just deliver zeros.
/// Elsewhere opening the device reports it.
pub fn ask_mic_permission() -> Result<()> {
    #[cfg(target_os = "macos")]
    if !macos_tap::ask_mic_permission() {
        return Err(PermissionDenied.into());
    }
    Ok(())
}

/// Names of the devices a recording would use now: microphone, output.
pub fn default_names() -> (Option<String>, Option<String>) {
    let host = cpal::default_host();
    let name = |dir| default_device(&host, dir).as_ref().map(device_name);
    (name(Direction::Mic), name(Direction::Loopback))
}

pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices().map(|it| it.map(|d| device_name(&d)).collect()).unwrap_or_default()
}
