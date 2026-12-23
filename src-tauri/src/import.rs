//! Importing audio and video files (PRD 5.13 V5, F-07): decode to a 16 kHz
//! track in the meeting folder, transcribe, then the usual processing.

use crate::commands::{spawn_processing, PipelineEvent};
use crate::recorder;
use crate::state::AppState;
use anyhow::{bail, ensure, Result};
use mra_core::export;
use mra_core::model::*;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, String>;

/// Stage name in `jobs`; "running" marks an import cut off by a quit.
pub const JOB: &str = "import";

pub fn generic_speaker(ui: UiLang) -> &'static str {
    match ui {
        UiLang::Zh => "说话人",
        UiLang::Ja => "話者",
        UiLang::En => "Speaker",
    }
}

pub fn is_import(state: &AppState, id: &str) -> bool {
    matches!(state.db.lock().unwrap().job_status(id, JOB), Ok(Some(_)))
}

#[tauri::command]
pub fn import_extensions() -> Vec<&'static str> {
    mra_media::EXTENSIONS.to_vec()
}

/// Creates a meeting per file and imports them one after the other in the
/// background. Returns the meeting ids.
#[tauri::command(async)]
pub fn import_media(app: AppHandle, state: State<AppState>, paths: Vec<String>) -> CmdResult<Vec<String>> {
    if !state.hub.ready() {
        return Err("speech model not installed".into());
    }
    let mut todo = Vec::new();
    for p in paths {
        let src = PathBuf::from(&p);
        if !src.is_file() {
            return Err(format!("file not found: {p}"));
        }
        let m = create(&state, &src).map_err(|e| format!("{e:#}"))?;
        todo.push((m, src));
    }
    let ids: Vec<String> = todo.iter().map(|t| t.0.id.clone()).collect();
    tauri::async_runtime::spawn_blocking(move || {
        // One file at a time across all calls: decoding and speech recognition use every core.
        static ONE: Mutex<()> = Mutex::new(());
        for (m, src) in todo {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            run(&app, &m, &src);
        }
    });
    Ok(ids)
}

fn create(state: &AppState, src: &Path) -> Result<Meeting> {
    let policy = CloudPolicy::parse(&state.setting("default_cloud_policy").unwrap_or_default());
    let title = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut m = Meeting {
        id: uuid::Uuid::new_v4().to_string(),
        title: title.chars().take(100).collect(),
        started_at: chrono::Utc::now().timestamp_millis(),
        duration_ms: 0,
        domain_id: state.setting("default_domain").filter(|d| !d.is_empty()),
        template_id: state.setting("default_template").filter(|d| !d.is_empty()),
        cloud_policy: policy,
        status: MeetingStatus::Transcribing,
        folder: String::new(),
    };
    let folder = state.meetings_dir.join(format!("{}_{}", export::archive_name(&m), &m.id[..8]));
    std::fs::create_dir_all(&folder)?;
    m.folder = folder.to_string_lossy().into_owned();
    let db = state.db.lock().unwrap();
    db.insert_meeting(&m)?;
    db.set_job(&m.id, JOB, "running", None)?;
    Ok(m)
}

fn run(app: &AppHandle, m: &Meeting, src: &Path) {
    let state = app.state::<AppState>();
    if !state.processing.lock().unwrap().insert(m.id.clone()) {
        return;
    }
    let event = |stage: &str, share: f32| {
        let _ = app.emit("pipeline", PipelineEvent::progress(&m.id, stage, (share * 100.0) as usize, 100));
    };
    let r = import_one(&state, m, src, &event);
    state.processing.lock().unwrap().remove(&m.id);
    let exists = matches!(state.db.lock().unwrap().get_meeting(&m.id), Ok(Some(_)));
    match r {
        Ok(()) => spawn_processing(app.clone(), m.id.clone()),
        Err(_) if !exists => {
            // Deleted while importing: the folder may have been written again.
            let _ = std::fs::remove_dir_all(&m.folder);
        }
        Err(e) => {
            tracing::warn!("import of meeting {} failed: {e:#}", m.id);
            fail(&state, &m.id, &format!("{e:#}"));
            let _ = app.emit("pipeline", PipelineEvent::finished(&m.id, Some(MeetingStatus::Failed)));
        }
    }
}

fn fail(state: &AppState, id: &str, error: &str) {
    let db = state.db.lock().unwrap();
    let _ = db.set_job(id, JOB, "failed", Some(error));
    let _ = db.update_meeting_status(id, MeetingStatus::Failed);
}

fn import_one(state: &AppState, m: &Meeting, src: &Path, event: &dyn Fn(&str, f32)) -> Result<()> {
    let exists = || matches!(state.db.lock().unwrap().get_meeting(&m.id), Ok(Some(_)));
    event("importing", 0.0);
    let wav = Path::new(&m.folder).join("mic.wav");
    let ms = mra_media::to_wav_16k(src, &wav, &mut |f| {
        event("importing", f);
        exists()
    })?;
    {
        let db = state.db.lock().unwrap();
        db.update_meeting(&Meeting { duration_ms: ms, ..m.clone() })?;
        db.add_track(&m.id, TrackKind::Mic, &wav.to_string_lossy(), "wav_pcm16", recorder::SR)?;
    }
    transcribe(state, &m.id, &wav, 0, event)
}

fn transcribe(state: &AppState, id: &str, wav: &Path, from_ms: i64, event: &dyn Fn(&str, f32)) -> Result<()> {
    let who = generic_speaker(state.ui_lang());
    event("transcribing", 0.0);
    let last_error = Arc::new(Mutex::new(None));
    let sink = last_error.clone();
    // The record page and the caption window show live speech only.
    let emit: recorder::Emit = Arc::new(move |e| {
        if let recorder::RecEvent::AsrError { message } = e {
            *sink.lock().unwrap() = Some(message);
        }
    });
    let mut gone = false;
    recorder::transcribe_file(&state.hub, &state.db, id, TrackKind::Mic, wav, from_ms, None, Some(who), &emit, &mut |f| {
        event("transcribing", f);
        gone = !matches!(state.db.lock().unwrap().get_meeting(id), Ok(Some(_)));
        !gone
    })?;
    ensure!(!gone, "deleted");
    // Free the speech models unless a recording is using them.
    if state.recorder.lock().unwrap().is_none() {
        state.hub.unload_all();
    }
    let mut db = state.db.lock().unwrap();
    if db.segments(id)?.is_empty() {
        match last_error.lock().unwrap().take() {
            Some(e) => bail!("{e}"),
            None => bail!("no speech found in the file"),
        }
    }
    db.renumber_lines(id)?;
    db.set_job(id, JOB, "done", None)
}

/// Startup: finishes an import cut off after decoding; one cut off earlier is
/// marked failed (the source file may be gone). True if `id` was one.
pub fn resume(app: &AppHandle, id: &str) -> bool {
    let state = app.state::<AppState>();
    let cut_off = matches!(state.db.lock().unwrap().job_status(id, JOB), Ok(Some(s)) if s == "running");
    if !cut_off {
        return false;
    }
    let track = state.db.lock().unwrap().tracks(id).ok().and_then(|t| t.into_iter().next());
    let Some((_, path, _)) = track.filter(|t| Path::new(&t.1).is_file()) else {
        fail(&state, id, "interrupted; import the file again");
        return true;
    };
    let (app, id) = (app.clone(), id.to_string());
    state.processing.lock().unwrap().insert(id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let from = state.db.lock().unwrap().segments(&id).unwrap_or_default().iter().map(|s| s.end_ms).max().unwrap_or(0);
        let event = |stage: &str, share: f32| {
            let _ = app.emit("pipeline", PipelineEvent::progress(&id, stage, (share * 100.0) as usize, 100));
        };
        let r = transcribe(&state, &id, Path::new(&path), from, &event);
        state.processing.lock().unwrap().remove(&id);
        match r {
            Ok(()) => spawn_processing(app.clone(), id.clone()),
            Err(e) => {
                fail(&state, &id, &format!("{e:#}"));
                let _ = app.emit("pipeline", PipelineEvent::finished(&id, Some(MeetingStatus::Failed)));
            }
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A whole import with the real speech models. Run by hand:
    /// `MRA_MODELS=dir MRA_FILE=talk.mp4 cargo test --release -p meeting-recorder-ai real_import -- --ignored --nocapture`
    #[test]
    #[ignore = "needs models"]
    fn real_import() {
        let var = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
        let dir = std::env::temp_dir().join(format!("mra-import-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // Models stay where they are.
        #[cfg(unix)]
        std::os::unix::fs::symlink(var("MRA_MODELS"), dir.join("models")).unwrap();
        let st = AppState::init(dir.clone()).unwrap();
        assert!(st.hub.ready(), "speech models missing");
        let t = std::time::Instant::now();
        let m = create(&st, &var("MRA_FILE")).unwrap();
        import_one(&st, &m, &var("MRA_FILE"), &|stage, f| {
            if f == 0.0 {
                println!("{stage} from {:.0?}", t.elapsed());
            }
        })
        .unwrap();
        let secs = t.elapsed().as_secs_f32();
        let segs = st.db.lock().unwrap().segments(&m.id).unwrap();
        let m = st.db.lock().unwrap().get_meeting(&m.id).unwrap().unwrap();
        println!("{} ms of audio, {} lines, {secs:.0} s", m.duration_ms, segs.len());
        for s in segs.iter().take(12) {
            println!("L{:04} {:>7}-{:>7} {:?} {}", s.line_no, s.start_ms, s.end_ms, s.speaker_id, s.text_final);
        }
        if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
            println!("{}", s.lines().find(|l| l.starts_with("VmHWM")).unwrap_or_default());
        }
        assert!(segs.last().unwrap().end_ms <= m.duration_ms + 1000);
        std::fs::remove_file(dir.join("models")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
