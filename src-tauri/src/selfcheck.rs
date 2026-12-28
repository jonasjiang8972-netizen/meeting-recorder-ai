//! Audio self-check (PRD 5.14): records both tracks for a moment through the
//! same capture code as a meeting and says whether each is usable. Samples
//! only become levels: nothing is written to disk, stored or sent.

use crate::audio::{self, CaptureEvent, CaptureHandle, EventFn, Sink};
use crate::state::AppState;
use anyhow::Result;
use crossbeam_channel::{bounded, RecvTimeoutError};
use mra_core::audio_util::level_db;
use mra_core::model::TrackKind;
use mra_core::selfcheck::{classify, Observed, Verdict, LIMIT_MS, WINDOW_MS};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

const TRACKS: [TrackKind; 2] = [TrackKind::Mic, TrackKind::System];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CheckEvent {
    /// `starting` (permission prompts may be open), `tone`, `speak` or `listen`.
    Phase { phase: &'static str },
    Level { track: TrackKind, db: f32 },
    Device { track: TrackKind, name: String },
    Result { track: TrackKind, verdict: Verdict, detail: String },
    /// A device changed: earlier results no longer hold and the check starts over.
    Restart,
    Done,
}

#[derive(Clone, Serialize)]
struct Tagged {
    /// Chosen by the window, so it can ignore events of an earlier check.
    id: u32,
    #[serde(flatten)]
    event: CheckEvent,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Both tracks, with the test sound.
    Full,
    /// The other side only, while the person plays the meeting app's own test sound (C6).
    MeetingApp,
}

/// A running check. Dropping it stops the capture and waits for it: on macOS
/// there is one system tap, which a check left behind would take away from
/// the recording that follows.
pub struct Check {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Check {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

type Emit = Arc<dyn Fn(CheckEvent) + Send + Sync>;
type Start = Arc<dyn Fn(TrackKind, Sink, EventFn) -> Result<Box<dyn Send>> + Send + Sync>;
type Tone = Arc<dyn Fn(&AtomicBool) -> Result<()> + Send + Sync>;

/// The parts that touch hardware, and the times; tests replace them.
struct Io {
    start: Start,
    tone: Tone,
    limit: Duration,
    /// Echo of the test sound in the room, and output latency.
    tail: Duration,
    /// How long after the test sound the system track may still come in.
    grace: Duration,
}

impl Io {
    fn real() -> Self {
        Io {
            start: Arc::new(|kind, sink, events| {
                let h: CaptureHandle = match kind {
                    TrackKind::Mic => {
                        audio::ask_mic_permission()?;
                        audio::start_mic(sink, events)?
                    }
                    TrackKind::System => audio::start_system(sink, events)?,
                };
                Ok(Box::new(h))
            }),
            tone: Arc::new(audio::tone::play),
            limit: Duration::from_millis(LIMIT_MS),
            tail: Duration::from_millis(500),
            grace: Duration::from_secs(2),
        }
    }
}

fn start_error(e: &anyhow::Error) -> Verdict {
    if e.is::<audio::Unsupported>() {
        return Verdict::Unsupported;
    }
    let denied = e.is::<audio::PermissionDenied>()
        || e.downcast_ref::<cpal::Error>().is_some_and(|c| {
            // cpal reports Windows' E_ACCESSDENIED as a general error.
            c.kind() == cpal::ErrorKind::PermissionDenied || c.to_string().contains("-2147024891")
        });
    if denied {
        Verdict::PermissionDenied
    } else {
        Verdict::DeviceUnavailable
    }
}

/// Filled by the audio callback, emptied once per window.
#[derive(Default)]
struct Inbox {
    samples: Vec<f32>,
    error: Option<String>,
    /// The default device changed: what was measured belongs to the old one.
    changed: bool,
}

struct Track {
    kind: TrackKind,
    inbox: Arc<Mutex<Inbox>>,
    seen: Observed,
    error: Option<String>,
    finished: bool,
}

impl Track {
    fn finish(&mut self, verdict: Verdict, detail: String, emit: &Emit) {
        self.finished = true;
        emit(CheckEvent::Result { track: self.kind, verdict, detail });
    }
}

/// Opening a Bluetooth microphone can itself switch the output device, so
/// starting over must not go on forever.
const MAX_RESTARTS: usize = 2;

fn run(mode: Mode, io: Io, stop: Arc<AtomicBool>, emit: Emit) {
    for left in (0..=MAX_RESTARTS).rev() {
        if attempt(mode, &io, &stop, &emit, left > 0) {
            break;
        }
        emit(CheckEvent::Restart);
    }
    if !stop.load(Ordering::SeqCst) {
        emit(CheckEvent::Done);
    }
}

/// False if a device changed on the way and `may_restart`.
fn attempt(mode: Mode, io: &Io, stop: &Arc<AtomicBool>, emit: &Emit, may_restart: bool) -> bool {
    emit(CheckEvent::Phase { phase: "starting" });
    let kinds: &[TrackKind] = if mode == Mode::Full { &TRACKS } else { &TRACKS[1..] };
    let mut tracks: Vec<Track> = Vec::new();
    // In parallel: a slow device may need seconds of its own.
    let mut starting = Vec::new();
    let (tx, rx) = bounded(kinds.len());
    for (i, &kind) in kinds.iter().enumerate() {
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let on_audio = inbox.clone();
        let sink: Sink = Box::new(move |mono, _| on_audio.lock().unwrap().samples.extend_from_slice(mono));
        let (on_event, emit2) = (inbox.clone(), emit.clone());
        let events: EventFn = Arc::new(move |e| {
            let mut b = on_event.lock().unwrap();
            match e {
                CaptureEvent::DeviceChanged { device, .. } => {
                    *b = Inbox { changed: true, ..Default::default() };
                    drop(b);
                    emit2(CheckEvent::Device { track: kind, name: device });
                }
                CaptureEvent::Error { message, .. } => b.error = Some(message),
            }
        });
        let (tx, start) = (tx.clone(), io.start.clone());
        // Once nobody receives, a capture that starts late is dropped right here.
        let t = std::thread::spawn(move || {
            let _ = tx.send((i, start(kind, sink, events)));
        });
        starting.push((kind, t));
        tracks.push(Track { kind, inbox, seen: Observed::default(), error: None, finished: false });
    }
    drop(tx);
    let mut captures = Vec::new();
    // Not timed: the person may be answering a permission prompt.
    while !stop.load(Ordering::SeqCst) {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok((_, Ok(h))) => captures.push(h),
            Ok((i, Err(e))) => {
                tracing::warn!("self-check {:?}: {e:#}", tracks[i].kind);
                tracks[i].finish(start_error(&e), format!("{e:#}"), emit);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(rx);
    for (kind, t) in starting {
        // Cancelled while the microphone prompt is open: that start can finish
        // alone. The system tap is shared with the next recording, so wait.
        if kind == TrackKind::System || !stop.load(Ordering::SeqCst) {
            let _ = t.join();
        }
    }

    let t0 = Instant::now();
    let (tone_tx, tone_rx) = bounded(1);
    // Useless when the other side is not being captured.
    let with_tone = mode == Mode::Full && !tracks[1].finished;
    let mut tone_thread = None;
    if with_tone {
        emit(CheckEvent::Phase { phase: "tone" });
        let (tone, stop) = (io.tone.clone(), stop.clone());
        tone_thread = Some(std::thread::spawn(move || {
            let _ = tone_tx.send(tone(&stop));
        }));
    } else {
        emit(CheckEvent::Phase { phase: if mode == Mode::Full { "speak" } else { "listen" } });
    }
    // The microphone hears the test sound from a loudspeaker, so its levels
    // only count once that is over.
    let mut tone_over: Option<Instant> = (!with_tone).then_some(t0);
    let mut speaking = !with_tone;

    let window = Duration::from_millis(WINDOW_MS);
    let mut next = t0 + window;
    let mut changed = false;
    while !stop.load(Ordering::SeqCst) && !changed && tracks.iter().any(|t| !t.finished) {
        if tone_over.is_none() {
            match tone_rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(r) => {
                    tone_over = Some(Instant::now());
                    match r {
                        Ok(()) => tracks[1].seen.prompted = true,
                        Err(e) => tracing::warn!("self-check test sound: {e:#}"),
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => tone_over = Some(Instant::now()),
            }
        }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        next += window;
        if !speaking && tone_over.is_some_and(|t| t.elapsed() >= io.tail) {
            speaking = true;
            emit(CheckEvent::Phase { phase: "speak" });
        }
        let late = t0.elapsed() >= io.limit;
        for t in &mut tracks {
            let got = std::mem::take(&mut *t.inbox.lock().unwrap());
            if got.changed && may_restart {
                changed = true;
                break;
            }
            if got.changed {
                // Out of restarts: what passed was the old device.
                if t.finished {
                    t.finish(Verdict::Pending, String::new(), emit);
                }
                t.seen = Observed { prompted: t.seen.prompted, ..Default::default() };
                t.error = None;
            }
            if got.error.is_some() {
                t.error = got.error;
            }
            if t.finished {
                continue;
            }
            let db = level_db(&got.samples);
            emit(CheckEvent::Level { track: t.kind, db });
            t.seen.nonzero |= got.samples.iter().any(|s| *s != 0.0);
            if !got.samples.is_empty() && (t.kind == TrackKind::System || speaking) {
                t.seen.levels.push(db);
            }
            let mut v = classify(t.kind, &t.seen);
            let settled = t.kind == TrackKind::System && t.seen.prompted && tone_over.is_some_and(|o| o.elapsed() >= io.grace);
            if v != Verdict::Pass && !late && !settled {
                continue;
            }
            let detail = t.error.take().unwrap_or_default();
            if v != Verdict::Pass && !detail.is_empty() {
                v = Verdict::DeviceUnavailable;
            } else if cfg!(target_os = "macos") && t.kind == TrackKind::System && v == Verdict::NoSignal && !t.seen.nonzero {
                // A refused tap still "works" and delivers zeros.
                v = Verdict::PermissionDenied;
            }
            t.finish(v, detail, emit);
        }
    }
    drop(captures);
    if let Some(t) = tone_thread {
        let _ = t.join();
    }
    !changed || stop.load(Ordering::SeqCst)
}

fn spawn(mode: Mode, io: Io, emit: Emit) -> Result<Check> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let thread = std::thread::Builder::new().name("selfcheck".into()).spawn(move || run(mode, io, stop2, emit))?;
    Ok(Check { stop, thread: Some(thread) })
}

// These wait for devices, so all of them run off the UI thread. Lock order:
// `check`, then `recorder` (start_recording does the same).

#[tauri::command(async)]
pub fn selfcheck_start(app: AppHandle, state: State<AppState>, id: u32, mode: Mode) -> Result<(), String> {
    let mut slot = state.check.lock().unwrap();
    slot.take();
    if state.recorder.lock().unwrap().is_some() {
        return Err("already recording".into());
    }
    let emit: Emit = Arc::new(move |event| {
        let _ = app.emit("selfcheck", Tagged { id, event });
    });
    *slot = Some(spawn(mode, Io::real(), emit).map_err(|e| e.to_string())?);
    Ok(())
}

#[tauri::command(async)]
pub fn selfcheck_cancel(state: State<AppState>) {
    state.check.lock().unwrap().take();
}

#[derive(Serialize)]
pub struct Devices {
    mic: Option<String>,
    system: Option<String>,
}

#[tauri::command(async)]
pub fn audio_devices() -> Devices {
    let (mic, system) = audio::default_names();
    Devices { mic, system }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsPage {
    Sound,
    Mixer,
    MicPrivacy,
    SystemPrivacy,
}

fn settings_url(os: &str, page: SettingsPage) -> Option<&'static str> {
    use SettingsPage::*;
    Some(match (os, page) {
        ("windows", Sound) => "ms-settings:sound",
        ("windows", Mixer) => "ms-settings:apps-volume",
        ("windows", MicPrivacy) => "ms-settings:privacy-microphone",
        ("macos", Sound | Mixer) => "x-apple.systempreferences:com.apple.Sound-Settings.extension",
        ("macos", MicPrivacy) => "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        // "Screen & System Audio Recording" also lists "System Audio Recording Only".
        ("macos", SystemPrivacy) => "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
        _ => return None,
    })
}

/// Opens one of a fixed set of system settings pages; no caller-supplied links.
#[tauri::command(async)]
pub fn open_sound_settings(app: AppHandle, page: SettingsPage) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = settings_url(std::env::consts::OS, page).ok_or("not available on this system")?;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that repeats `level` every 10 ms; None = sends nothing.
    fn source(level: impl Fn() -> Option<f32> + Send + 'static, mut sink: Sink) -> Box<dyn Send> {
        struct Src(Arc<AtomicBool>, Option<JoinHandle<()>>);
        impl Drop for Src {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
                self.1.take().unwrap().join().unwrap();
            }
        }
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let t = std::thread::spawn(move || {
            while !s.load(Ordering::SeqCst) {
                if let Some(a) = level() {
                    let v: Vec<f32> = (0..160).map(|i| if i % 2 == 0 { a } else { -a }).collect();
                    sink(&v, 16_000);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        Box::new(Src(stop, Some(t)))
    }

    struct Fake {
        mic: Box<dyn Fn(bool, Duration) -> Option<f32> + Send + Sync>,
        system: Box<dyn Fn(bool) -> Option<f32> + Send + Sync>,
        tone_ok: bool,
    }

    fn check(mode: Mode, f: Fake) -> (Vec<(TrackKind, Verdict)>, Vec<CheckEvent>, Duration) {
        let playing = Arc::new(AtomicBool::new(false));
        let (p1, p2) = (playing.clone(), playing);
        let f = Arc::new(f);
        let (f1, t0) = (f.clone(), Instant::now());
        let io = Io {
            start: Arc::new(move |kind, sink, _| {
                let (f, p) = (f1.clone(), p1.clone());
                Ok(match kind {
                    TrackKind::Mic => source(move || (f.mic)(p.load(Ordering::SeqCst), t0.elapsed()), sink),
                    TrackKind::System => source(move || (f.system)(p.load(Ordering::SeqCst)), sink),
                })
            }),
            tone: Arc::new(move |_| {
                anyhow::ensure!(f.tone_ok, "no output");
                p2.store(true, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(600));
                p2.store(false, Ordering::SeqCst);
                Ok(())
            }),
            limit: Duration::from_millis(3000),
            tail: Duration::from_millis(200),
            grace: Duration::from_millis(400),
        };
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        run(mode, io, Arc::new(AtomicBool::new(false)), Arc::new(move |e| l.lock().unwrap().push(e)));
        let took = t0.elapsed();
        let events = log.lock().unwrap().clone();
        assert_eq!(events.last(), Some(&CheckEvent::Done));
        let mut r: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                CheckEvent::Result { track, verdict, .. } => Some((*track, *verdict)),
                _ => None,
            })
            .collect();
        r.sort_by_key(|x| x.0.as_str());
        (r, events, took)
    }

    const ROOM: f32 = 0.0003;

    #[test]
    fn both_work() {
        let speech = |_, t: Duration| Some(if t.as_millis() > 1500 { 0.1 } else { ROOM });
        let f = Fake { mic: Box::new(speech), system: Box::new(|p| p.then_some(0.2)), tone_ok: true };
        let (r, events, took) = check(Mode::Full, f);
        assert_eq!(r, [(TrackKind::Mic, Verdict::Pass), (TrackKind::System, Verdict::Pass)]);
        assert!(took < Duration::from_millis(2900), "should end early: {took:?}");
        let phases: Vec<_> = events.iter().filter_map(|e| if let CheckEvent::Phase { phase } = e { Some(*phase) } else { None }).collect();
        assert_eq!(phases, ["starting", "tone", "speak"]);
    }

    /// The test sound from a loudspeaker must not pass for speech, and a
    /// Windows loopback that sends nothing must still get a result in time.
    #[test]
    fn echo_is_not_speech_and_no_packets_is_no_signal() {
        let f = Fake { mic: Box::new(|p, _| Some(if p { 0.2 } else { ROOM })), system: Box::new(|_| None), tone_ok: true };
        let (r, _, took) = check(Mode::Full, f);
        let silent = if cfg!(target_os = "macos") { Verdict::PermissionDenied } else { Verdict::NoSignal };
        assert_eq!(r, [(TrackKind::Mic, Verdict::Pending), (TrackKind::System, silent)]);
        assert!(took < Duration::from_millis(3500), "{took:?}");
    }

    #[test]
    fn test_sound_that_did_not_play_proves_nothing() {
        let f = Fake { mic: Box::new(|_, _| Some(0.0)), system: Box::new(|_| None), tone_ok: false };
        let (r, _, _) = check(Mode::Full, f);
        assert_eq!(r, [(TrackKind::Mic, Verdict::NoSignal), (TrackKind::System, Verdict::Pending)]);
    }

    #[test]
    fn meeting_app_mode_listens_to_the_other_side_only() {
        let f = Fake { mic: Box::new(|_, _| None), system: Box::new(|_| Some(0.1)), tone_ok: true };
        assert_eq!(check(Mode::MeetingApp, f).0, [(TrackKind::System, Verdict::Pass)]);
    }

    #[test]
    fn devices_that_do_not_start_are_explained() {
        assert_eq!(start_error(&audio::Unsupported.into()), Verdict::Unsupported);
        assert_eq!(start_error(&audio::PermissionDenied.into()), Verdict::PermissionDenied);
        assert_eq!(start_error(&cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable).into()), Verdict::DeviceUnavailable);
        let win = cpal::Error::with_message(cpal::ErrorKind::BackendError, "Access is denied. (os error -2147024891)");
        assert_eq!(start_error(&win.into()), Verdict::PermissionDenied);
        assert_eq!(start_error(&anyhow::anyhow!("no mic device")), Verdict::DeviceUnavailable);
    }

    #[test]
    fn cancelling_does_not_wait_for_the_limit() {
        let mut io = Io::real();
        io.start = Arc::new(|_, sink, _| Ok(source(|| Some(0.0), sink)));
        io.tone = Arc::new(|stop| {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(())
        });
        let c = spawn(Mode::Full, io, Arc::new(|_| {})).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        drop(c);
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    /// Runs a check whose output device changes after it passed, on the first
    /// start only or on every start. Returns restarts and the last system result.
    fn with_device_change(always: bool) -> (usize, Verdict) {
        let starts = Arc::new(Mutex::new(0));
        let io = Io {
            start: Arc::new(move |kind, sink, events| {
                if kind == TrackKind::Mic {
                    return Ok(source(|| Some(ROOM), sink));
                }
                let mut n = starts.lock().unwrap();
                *n += 1;
                let change = always || *n == 1;
                if change {
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(900));
                        events(CaptureEvent::DeviceChanged { track: "system", device: "new".into() });
                    });
                }
                Ok(source(move || change.then_some(0.2), sink))
            }),
            tone: Arc::new(|_| Ok(())),
            limit: Duration::from_millis(1500),
            tail: Duration::from_millis(50),
            grace: Duration::from_millis(400),
        };
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        run(Mode::Full, io, Arc::new(AtomicBool::new(false)), Arc::new(move |e| l.lock().unwrap().push(e)));
        let log = log.lock().unwrap();
        assert!(log.iter().any(|e| matches!(e, CheckEvent::Result { track: TrackKind::System, verdict: Verdict::Pass, .. })));
        let last = log.iter().rev().find_map(|e| match e {
            CheckEvent::Result { track: TrackKind::System, verdict, .. } => Some(*verdict),
            _ => None,
        });
        (log.iter().filter(|e| **e == CheckEvent::Restart).count(), last.unwrap())
    }

    #[test]
    fn new_device_does_not_inherit_the_old_result() {
        let silent = if cfg!(target_os = "macos") { Verdict::PermissionDenied } else { Verdict::NoSignal };
        assert_eq!(with_device_change(false), (1, silent));
        assert_eq!(with_device_change(true), (MAX_RESTARTS, Verdict::Pending));
    }

    #[test]
    fn cancelling_does_not_wait_for_the_microphone_prompt() {
        let mut io = Io::real();
        io.start = Arc::new(|kind, sink, _| {
            if kind == TrackKind::Mic {
                std::thread::sleep(Duration::from_secs(4));
            }
            Ok(source(|| None, sink))
        });
        let c = spawn(Mode::Full, io, Arc::new(|_| {})).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        drop(c);
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn settings_pages() {
        assert_eq!(settings_url("windows", SettingsPage::Mixer), Some("ms-settings:apps-volume"));
        assert!(settings_url("windows", SettingsPage::SystemPrivacy).is_none());
        assert!(settings_url("macos", SettingsPage::SystemPrivacy).is_some());
        assert!(settings_url("linux", SettingsPage::Sound).is_none());
    }
}
