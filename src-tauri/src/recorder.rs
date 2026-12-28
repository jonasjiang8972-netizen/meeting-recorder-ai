//! Two-track recorder (F-01..F-06, F-10, F-14).
//!
//! Per track: capture → mono → resample to 16 kHz → (archive WAV, flushed every
//! 10 s) + (Silero VAD → segment queue → ASR thread → DB + `segment` event).
//! Both tracks share one clock, and gaps (device switch, stalls) are padded
//! with silence so the tracks stay aligned (F-02, ≤50 ms).

use mra_asr::{AsrHub, PRE_ROLL};
use crate::audio::{self, CaptureEvent, CaptureHandle, EventFn};
use anyhow::Result;
use crossbeam_channel::{unbounded, Receiver, Sender};
use mra_core::audio_util::{echo_correlation, level_db, Resampler};
use mra_core::db::Db;
use mra_core::model::{Segment, TrackKind};
use mra_core::selfcheck::SilenceWatch;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const SR: u32 = 16_000;
const FLUSH_EVERY: Duration = Duration::from_secs(10);
const SILENT_DB: f32 = -55.0;
const ECHO_WINDOW: usize = 2 * SR as usize;
const ECHO_THRESHOLD: f32 = 0.6;


/// Events the recorder emits to the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecEvent {
    Level { track: TrackKind, db: f32 },
    Segment { segment: Segment, experimental: bool, suggest_pack: Option<String> },
    Capture { event: CaptureEvent },
    /// No sound on a track for a while (`silent`), or it is back.
    TrackSilent { track: TrackKind, silent: bool },
    EchoWarning,
    AsrError { message: String },
    AsrBacklog { track: TrackKind, pending: usize },
}

pub type Emit = Arc<dyn Fn(RecEvent) + Send + Sync>;

#[derive(Default)]
struct PauseClock {
    paused_total: Duration,
    paused_at: Option<Instant>,
}

/// `Shared::heard` before any sound.
const NEVER: u64 = u64::MAX;

struct Shared {
    /// Recording time (ms) at which mic and system were last above SILENT_DB.
    heard: [AtomicU64; 2],
    stopped: AtomicBool,
    start: Instant,
    clock: Mutex<PauseClock>,
    paused: AtomicBool,
    echo: Mutex<(VecDeque<f32>, VecDeque<f32>, u32)>,
}

impl Shared {
    fn active_elapsed(&self) -> Duration {
        let c = self.clock.lock().unwrap();
        let now = Instant::now();
        let paused = c.paused_total + c.paused_at.map(|p| now - p).unwrap_or_default();
        (now - self.start).saturating_sub(paused)
    }
}

pub struct RecorderConfig {
    pub meeting_id: String,
    pub folder: PathBuf,
    pub locked_lang: Option<String>,
}

struct Track {
    kind: TrackKind,
    tx: Option<Sender<Vec<f32>>>,
    audio_thread: Option<JoinHandle<()>>,
    asr_thread: Option<JoinHandle<()>>,
}

pub struct Recorder {
    pub meeting_id: String,
    shared: Arc<Shared>,
    captures: Vec<CaptureHandle>,
    tracks: Vec<Track>,
    pub system_error: Option<String>,
    pub mic_error: Option<String>,
}

impl Recorder {
    pub fn start(cfg: RecorderConfig, hub: Arc<AsrHub>, db: Arc<Mutex<Db>>, emit: Emit) -> Result<Self> {
        std::fs::create_dir_all(&cfg.folder)?;
        let shared = Arc::new(Shared {
            heard: [AtomicU64::new(NEVER), AtomicU64::new(NEVER)],
            stopped: AtomicBool::new(false),
            start: Instant::now(),
            clock: Mutex::new(PauseClock::default()),
            paused: AtomicBool::new(false),
            echo: Mutex::new((VecDeque::new(), VecDeque::new(), 0)),
        });
        let mut rec = Recorder { meeting_id: cfg.meeting_id.clone(), shared: shared.clone(), captures: vec![], tracks: vec![], system_error: None, mic_error: None };

        let cap_events: EventFn = {
            let emit = emit.clone();
            Arc::new(move |e| emit(RecEvent::Capture { event: e }))
        };

        for kind in [TrackKind::Mic, TrackKind::System] {
            let path = cfg.folder.join(format!("{}.wav", kind.as_str()));
            let (tx, rx) = unbounded::<Vec<f32>>();
            let (seg_tx, seg_rx) = unbounded::<(i64, i64, Vec<f32>)>();
            let audio_thread = spawn_audio_thread(kind, path.clone(), rx, seg_tx, hub.clone(), shared.clone(), emit.clone())?;
            let asr_thread = spawn_asr_thread(
                kind,
                seg_rx,
                hub.clone(),
                db.clone(),
                cfg.meeting_id.clone(),
                cfg.locked_lang.clone(),
                emit.clone(),
            );
            db.lock().unwrap().add_track(&cfg.meeting_id, kind, &path.to_string_lossy(), "wav_pcm16", SR)?;

            let sink = make_sink(tx.clone(), shared.clone());
            let handle = match kind {
                TrackKind::Mic => audio::start_mic(sink, cap_events.clone()),
                TrackKind::System => audio::start_system(sink, cap_events.clone()),
            };
            match handle {
                Ok(h) => rec.captures.push(h),
                // Keep recording the other track; the UI shows which one is missing and why.
                Err(e) => {
                    tracing::warn!("{} capture unavailable: {e:#}", kind.as_str());
                    if rec.mic_error.is_some() {
                        anyhow::bail!("{}; {e:#}", rec.mic_error.unwrap_or_default());
                    }
                    let slot = if kind == TrackKind::Mic { &mut rec.mic_error } else { &mut rec.system_error };
                    *slot = Some(format!("{e:#}"));
                }
            }
            rec.tracks.push(Track { kind, tx: Some(tx), audio_thread: Some(audio_thread), asr_thread: Some(asr_thread) });
        }
        watch_silence(&shared, rec.missing(), emit)?;
        Ok(rec)
    }

    /// Tracks that could not be started.
    pub fn missing(&self) -> Vec<TrackKind> {
        let m = self.mic_error.as_ref().map(|_| TrackKind::Mic);
        m.into_iter().chain(self.system_error.as_ref().map(|_| TrackKind::System)).collect()
    }

    pub fn pause(&self) {
        if !self.shared.paused.swap(true, Ordering::SeqCst) {
            self.shared.clock.lock().unwrap().paused_at = Some(Instant::now());
        }
    }

    pub fn resume(&self) {
        if self.shared.paused.swap(false, Ordering::SeqCst) {
            let mut c = self.shared.clock.lock().unwrap();
            if let Some(p) = c.paused_at.take() {
                c.paused_total += p.elapsed();
            }
        }
    }

    pub fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::SeqCst)
    }

    pub fn elapsed_ms(&self) -> i64 {
        self.shared.active_elapsed().as_millis() as i64
    }

    /// Stops capture, flushes VAD, waits until every queued segment is transcribed.
    /// Blocking: call from a worker thread.
    pub fn stop(mut self) -> i64 {
        let dur = self.elapsed_ms();
        self.shared.stopped.store(true, Ordering::SeqCst);
        for c in &mut self.captures {
            c.stop();
        }
        for t in &mut self.tracks {
            t.tx.take();
        }
        for t in &mut self.tracks {
            if let Some(h) = t.audio_thread.take() {
                let _ = h.join();
            }
        }
        for t in &mut self.tracks {
            if let Some(h) = t.asr_thread.take() {
                let _ = h.join();
            }
            tracing::info!("track {:?} finished", t.kind);
        }
        dur
    }
}

/// Silence alarm (C7) on its own timer: a track that delivers no audio at all
/// never wakes its audio thread.
fn watch_silence(shared: &Arc<Shared>, missing: Vec<TrackKind>, emit: Emit) -> Result<()> {
    let shared = Arc::downgrade(shared);
    std::thread::Builder::new().name("silence-watch".into()).spawn(move || {
        let mut watch = SilenceWatch::default();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let Some(s) = shared.upgrade().filter(|s| !s.stopped.load(Ordering::SeqCst)) else { return };
            if s.paused.load(Ordering::SeqCst) {
                continue;
            }
            let heard = [0, 1].map(|i| Some(s.heard[i].load(Ordering::SeqCst)).filter(|t| *t != NEVER));
            for (track, silent) in watch.check(s.active_elapsed().as_millis() as u64, heard) {
                if !missing.contains(&track) {
                    emit(RecEvent::TrackSilent { track, silent });
                }
            }
        }
    })?;
    Ok(())
}

fn make_sink(tx: Sender<Vec<f32>>, shared: Arc<Shared>) -> audio::Sink {
    let mut resampler: Option<(u32, Resampler)> = None;
    Box::new(move |mono: &[f32], rate: u32| {
        if shared.paused.load(Ordering::Relaxed) {
            return;
        }
        let r = match &mut resampler {
            Some((sr, r)) if *sr == rate => r,
            _ => {
                resampler = Some((rate, Resampler::new(rate, SR)));
                &mut resampler.as_mut().unwrap().1
            }
        };
        let out = r.process(mono);
        if !out.is_empty() {
            let _ = tx.send(out);
        }
    })
}

fn open_wav(path: &Path) -> Result<hound::WavWriter<std::io::BufWriter<std::fs::File>>> {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    Ok(hound::WavWriter::create(path, spec)?)
}

fn spawn_audio_thread(
    kind: TrackKind,
    path: PathBuf,
    rx: Receiver<Vec<f32>>,
    seg_tx: Sender<(i64, i64, Vec<f32>)>,
    hub: Arc<AsrHub>,
    shared: Arc<Shared>,
    emit: Emit,
) -> Result<JoinHandle<()>> {
    let mut wav = open_wav(&path)?;
    let vad = hub.new_vad().ok();
    if vad.is_none() {
        emit(RecEvent::AsrError { message: "VAD model missing: recording audio only".into() });
    }
    Ok(std::thread::Builder::new().name(format!("audio-{}", kind.as_str())).spawn(move || {
        let mut written: u64 = 0;
        let mut last_flush = Instant::now();
        let mut last_level = Instant::now();
        let mut level_acc: Vec<f32> = Vec::with_capacity(SR as usize / 10);
        let mut vad_buf: Vec<f32> = Vec::new();
        // Recent audio with its absolute start index, for pre-roll.
        let mut history: VecDeque<f32> = VecDeque::with_capacity(SR as usize * 25);

        let mut feed = |samples: &[f32], written: &mut u64, vad_buf: &mut Vec<f32>| {
            history.extend(samples.iter().copied());
            let max_hist = SR as usize * 25;
            while history.len() > max_hist {
                history.pop_front();
            }
            for s in samples {
                let _ = wav.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16);
            }
            // Crash safety (F-05): header and data hit the disk every 10 s.
            if last_flush.elapsed() >= FLUSH_EVERY {
                let _ = wav.flush();
                last_flush = Instant::now();
            }
            *written += samples.len() as u64;
            if let Some(v) = &vad {
                vad_buf.extend_from_slice(samples);
                // Silero expects 512-sample windows at 16 kHz.
                // Feed exactly one window per call: larger buffers make the
                // detector report late speech starts (clipped first words).
                let n = vad_buf.len() / 512 * 512;
                for w in vad_buf[..n].chunks(512) {
                    v.accept_waveform(w);
                }
                vad_buf.drain(..n);
                let hist_start = *written as i64 - history.len() as i64;
                while !v.is_empty() {
                    if let Some(seg) = v.front() {
                        let s = with_pre_roll(&history, hist_start, seg.start(), seg.samples());
                        let start = seg.start() - (s.len() - seg.samples().len()) as i64;
                        let start_ms = start * 1000 / SR as i64;
                        let end_ms = start_ms + (s.len() as i64 * 1000 / SR as i64);
                        let _ = seg_tx.send((start_ms, end_ms, s));
                    }
                    v.pop();
                }
            }
        };

        while let Ok(chunk) = rx.recv() {
            // Keep the shared timeline: pad silence for gaps > 100 ms.
            let expected = shared.active_elapsed().as_millis() as u64 * SR as u64 / 1000;
            let have = written + chunk.len() as u64;
            if expected > have + (SR as u64 / 10) {
                let pad = vec![0.0f32; (expected - have) as usize];
                feed(&pad, &mut written, &mut vad_buf);
            }
            feed(&chunk, &mut written, &mut vad_buf);

            // Levels for the UI, 10 per second.
            level_acc.extend_from_slice(&chunk);
            if last_level.elapsed() >= Duration::from_millis(100) {
                let db = level_db(&level_acc);
                emit(RecEvent::Level { track: kind, db });
                if db > SILENT_DB {
                    shared.heard[(kind == TrackKind::System) as usize].store(shared.active_elapsed().as_millis() as u64, Ordering::SeqCst);
                }
                level_acc.clear();
                last_level = Instant::now();
            }

            // Echo monitor (F-06): system window vs mic window.
            {
                let mut e = shared.echo.lock().unwrap();
                let buf = if kind == TrackKind::System { &mut e.0 } else { &mut e.1 };
                buf.extend(chunk.iter().copied());
                while buf.len() > ECHO_WINDOW {
                    buf.pop_front();
                }
                if kind == TrackKind::System && e.0.len() == ECHO_WINDOW && e.1.len() == ECHO_WINDOW {
                    let sys: Vec<f32> = e.0.iter().copied().collect();
                    let mic: Vec<f32> = e.1.iter().copied().collect();
                    let c = echo_correlation(&sys, &mic, SR as usize / 2);
                    e.2 = if c > ECHO_THRESHOLD { e.2 + 1 } else { 0 };
                    if e.2 == 3 {
                        emit(RecEvent::EchoWarning);
                    }
                    e.0.clear();
                    e.1.clear();
                }
            }

        }
        if let Some(v) = &vad {
            v.flush();
            while !v.is_empty() {
                if let Some(seg) = v.front() {
                    let start_ms = seg.start() * 1000 / SR as i64;
                    let s = seg.samples().to_vec();
                    let end_ms = start_ms + (s.len() as i64 * 1000 / SR as i64);
                    let _ = seg_tx.send((start_ms, end_ms, s));
                }
                v.pop();
            }
        }
        let _ = wav.finalize();
    })?)
}

fn spawn_asr_thread(
    kind: TrackKind,
    rx: Receiver<(i64, i64, Vec<f32>)>,
    hub: Arc<AsrHub>,
    db: Arc<Mutex<Db>>,
    meeting_id: String,
    locked: Option<String>,
    emit: Emit,
) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name(format!("asr-{}", kind.as_str()))
        .spawn(move || {
            while let Ok((start_ms, end_ms, samples)) = rx.recv() {
                if !rx.is_empty() && rx.len() % 5 == 0 {
                    emit(RecEvent::AsrBacklog { track: kind, pending: rx.len() });
                }
                transcribe_one(&hub, &db, &meeting_id, kind, locked.as_deref(), None, start_ms, end_ms, &samples, &emit);
            }
        })
        .expect("spawn asr thread")
}

#[allow(clippy::too_many_arguments)]
fn transcribe_one(
    hub: &AsrHub,
    db: &Mutex<Db>,
    meeting_id: &str,
    kind: TrackKind,
    locked: Option<&str>,
    speaker: Option<&str>,
    start_ms: i64,
    end_ms: i64,
    samples: &[f32],
    emit: &Emit,
) {
    match hub.transcribe(samples, locked) {
        Ok(r) if !r.text.is_empty() => {
            let seg = Segment {
                id: 0,
                meeting_id: meeting_id.to_string(),
                line_no: 0,
                track_kind: kind,
                speaker_id: speaker.map(str::to_string),
                start_ms,
                end_ms,
                lang: r.lang,
                text_raw: r.text.clone(),
                text_final: r.text,
                asr_engine: r.engine,
            };
            store_segment(db, &seg, r.experimental, r.suggest_pack, emit);
        }
        Ok(_) => {}
        Err(e) => emit(RecEvent::AsrError { message: format!("{e:#}") }),
    }
}

/// Stores a line, then reports it. The database must be unlocked before `emit`
/// runs: live captions write to it from there.
pub(crate) fn store_segment(db: &Mutex<Db>, seg: &Segment, experimental: bool, suggest_pack: Option<String>, emit: &Emit) {
    let stored = db.lock().unwrap().insert_segment(seg);
    emit(match stored {
        Ok(segment) => RecEvent::Segment { segment, experimental, suggest_pack },
        Err(e) => RecEvent::AsrError { message: e.to_string() },
    });
}

/// Transcribes a WAV from `from_ms` on (crash recovery, F-05). Returns the number of segments added.
#[allow(clippy::too_many_arguments)]
pub fn transcribe_wav(
    hub: &AsrHub,
    db: &Mutex<Db>,
    meeting_id: &str,
    kind: TrackKind,
    path: &Path,
    from_ms: i64,
    locked: Option<&str>,
    emit: &Emit,
) -> Result<usize> {
    let mut n = 0;
    transcribe_file(hub, db, meeting_id, kind, path, from_ms, locked, None, emit, &mut |_| {
        n += 1;
        true
    })?;
    Ok(n)
}

/// `transcribe_wav` with a fixed speaker label and progress: `on` gets the
/// share of the file done after each sentence; returning false stops.
#[allow(clippy::too_many_arguments)]
pub fn transcribe_file(
    hub: &AsrHub,
    db: &Mutex<Db>,
    meeting_id: &str,
    kind: TrackKind,
    path: &Path,
    from_ms: i64,
    locked: Option<&str>,
    speaker: Option<&str>,
    emit: &Emit,
    on: &mut dyn FnMut(f32) -> bool,
) -> Result<()> {
    mra_asr::vad_file(hub, path, from_ms, &mut |c, done| {
        transcribe_one(hub, db, meeting_id, kind, locked, speaker, c.start_ms, c.end_ms, &c.samples, emit);
        on(done)
    })
}

/// Length of a saved track, from its WAV header; None if unreadable.
pub fn wav_duration_ms(path: &Path) -> Option<i64> {
    let r = hound::WavReader::open(path).ok()?;
    Some(r.duration() as i64 * 1000 / r.spec().sample_rate.max(1) as i64)
}

/// Prepends up to PRE_ROLL samples of history before a VAD segment.
fn with_pre_roll(history: &VecDeque<f32>, hist_start: i64, seg_start: i64, seg: &[f32]) -> Vec<f32> {
    let from = (seg_start - PRE_ROLL as i64).max(hist_start);
    let mut out = Vec::with_capacity(seg.len() + PRE_ROLL);
    if from < seg_start {
        let a = (from - hist_start) as usize;
        let b = ((seg_start - hist_start) as usize).min(history.len());
        out.extend(history.range(a..b));
    }
    out.extend_from_slice(seg);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_roll() {
        let hist: VecDeque<f32> = (0..10_000).map(|i| i as f32).collect();
        // history covers absolute samples 5_000..15_000
        let seg: Vec<f32> = vec![-1.0; 10];
        let out = with_pre_roll(&hist, 5_000, 12_000, &seg);
        assert_eq!(out.len(), PRE_ROLL + 10);
        assert_eq!(out[0], (12_000 - PRE_ROLL as i64 - 5_000) as f32);
        // Not enough history: take what exists.
        let out = with_pre_roll(&hist, 5_000, 5_100, &seg);
        assert_eq!(out.len(), 110);
    }
}
