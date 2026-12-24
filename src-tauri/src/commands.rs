//! Tauri commands: the only interface between the React UI and the backend.

use crate::keychain;
use crate::models;
use crate::recorder::{self, RecEvent, Recorder, RecorderConfig};
use crate::state::{AppState, TEMPLATES_JSON};
use mra_core::analyzer::Analysis;
use mra_core::chunk::make_chunks;
use mra_core::dict::{import_terms, Term};
use mra_core::export;
use mra_core::langpack::{self, coverage, APAC_POP_M};
use mra_core::llm::{region_presets, OpenAiCompatClient, ProviderConfig};
use mra_core::model::*;
use mra_core::pipeline::{self, PipelineOptions};
use mra_core::redact::{RedactOptions, Redactor};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

// ---------------------------------------------------------------- app info

#[derive(Serialize)]
pub struct AppInfo {
    platform: String,
    os_version: String,
    /// macOS 14.2+ or Windows 10/11 (system-audio capture available).
    os_supported: bool,
    asr_ready: bool,
    installed_packs: Vec<String>,
    coverage_verified: f64,
    coverage_supported: f64,
    data_dir: String,
    recording: Option<RecordingStatus>,
    /// Installed app version (the single version in Cargo.toml / tauri.conf.json).
    version: String,
    db_schema: i64,
}

fn macos_ok(v: &str) -> bool {
    let p: Vec<u32> = v.split('.').filter_map(|x| x.parse().ok()).collect();
    match (p.first(), p.get(1)) {
        (Some(&maj), _) if maj > 14 => true,
        (Some(14), Some(&min)) => min >= 2,
        _ => false,
    }
}

#[tauri::command(async)]
pub fn app_info(app: tauri::AppHandle, state: State<AppState>) -> AppInfo {
    let os_version = sysinfo::System::os_version().unwrap_or_default();
    let platform = std::env::consts::OS.to_string();
    let os_supported = match platform.as_str() {
        "macos" => macos_ok(&os_version),
        "windows" => true,
        _ => false,
    };
    let installed = state.hub.installed_packs();
    let (cv, cs) = coverage(state.hub.catalog(), &installed, APAC_POP_M);
    AppInfo {
        platform,
        os_version,
        os_supported,
        asr_ready: state.hub.ready(),
        installed_packs: installed,
        coverage_verified: cv,
        coverage_supported: cs,
        data_dir: state.data_dir.to_string_lossy().into_owned(),
        recording: recording_status(state.clone()),
        version: app.package_info().version.to_string(),
        db_schema: state.db.lock().unwrap().schema_version().unwrap_or(0),
    }
}

#[tauri::command(async)]
pub fn get_setting(state: State<AppState>, key: String) -> Option<String> {
    state.setting(&key)
}

#[tauri::command(async)]
pub fn set_setting(state: State<AppState>, key: String, value: String) -> CmdResult<()> {
    state.db.lock().unwrap().set_setting(&key, &value).map_err(err)
}

#[tauri::command(async)]
pub fn input_devices() -> Vec<String> {
    crate::audio::input_devices()
}

// ---------------------------------------------------------------- meetings

#[tauri::command(async)]
pub fn list_meetings(state: State<AppState>, limit: Option<i64>, offset: Option<i64>) -> CmdResult<Vec<Meeting>> {
    state.db.lock().unwrap().list_meetings(limit.unwrap_or(200), offset.unwrap_or(0)).map_err(err)
}

#[tauri::command(async)]
pub fn search_meetings(state: State<AppState>, q: String) -> CmdResult<Vec<Meeting>> {
    let db = state.db.lock().unwrap();
    let ids = db.search(&q).map_err(err)?;
    Ok(ids.iter().filter_map(|id| db.get_meeting(id).ok().flatten()).collect())
}

#[derive(Serialize)]
pub struct MeetingDetail {
    meeting: Meeting,
    segments: Vec<Segment>,
    corrections: Vec<Correction>,
    minutes: Option<MinutesView>,
    analysis: Option<Analysis>,
    usage: (i64, i64, f64),
    tracks: Vec<(TrackKind, String)>,
}

#[derive(Serialize)]
pub struct MinutesView {
    version: i64,
    provider: String,
    model: String,
    minutes: Minutes,
}

#[tauri::command(async)]
pub fn get_meeting(state: State<AppState>, id: String) -> CmdResult<MeetingDetail> {
    let db = state.db.lock().unwrap();
    let meeting = db.get_meeting(&id).map_err(err)?.ok_or("not found")?;
    let analysis = db
        .get_setting(&format!("analysis:{id}"))
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok());
    Ok(MeetingDetail {
        segments: db.segments(&id).map_err(err)?,
        corrections: db.corrections(&id).map_err(err)?,
        minutes: db
            .latest_summary(&id)
            .map_err(err)?
            .map(|(version, provider, model, minutes)| MinutesView { version, provider, model, minutes }),
        analysis,
        usage: db.usage(&id).map_err(err)?,
        tracks: db.tracks(&id).map_err(err)?.into_iter().map(|(k, p, _)| (k, p)).collect(),
        meeting,
    })
}

#[derive(Deserialize)]
pub struct MeetingPatch {
    title: Option<String>,
    cloud_policy: Option<CloudPolicy>,
    template_id: Option<String>,
    domain_id: Option<String>,
}

#[tauri::command(async)]
pub fn update_meeting(state: State<AppState>, id: String, patch: MeetingPatch) -> CmdResult<Meeting> {
    let db = state.db.lock().unwrap();
    let mut m = db.get_meeting(&id).map_err(err)?.ok_or("not found")?;
    if let Some(t) = patch.title {
        m.title = t;
    }
    if let Some(c) = patch.cloud_policy {
        m.cloud_policy = c;
    }
    if patch.template_id.is_some() {
        m.template_id = patch.template_id;
    }
    if patch.domain_id.is_some() {
        m.domain_id = patch.domain_id;
    }
    db.update_meeting(&m).map_err(err)?;
    Ok(m)
}

/// F-46: deletes audio, text, minutes and cloud-call records; the folder is
/// removed from disk.
#[tauri::command(async)]
pub fn delete_meeting(state: State<AppState>, id: String) -> CmdResult<()> {
    let meeting = state.db.lock().unwrap().get_meeting(&id).map_err(err)?;
    if let Some(m) = meeting {
        let folder = std::path::Path::new(&m.folder);
        if folder.starts_with(&state.meetings_dir) && folder.exists() {
            std::fs::remove_dir_all(folder).map_err(err)?;
        }
    }
    let db = state.db.lock().unwrap();
    mra_core::store::delete_meeting(&db, &id).map_err(err)?;
    db.delete_meeting(&id).map_err(err)
}

// ---------------------------------------------------------------- recording

#[derive(Serialize, Clone)]
pub struct RecordingStatus {
    meeting_id: String,
    elapsed_ms: i64,
    paused: bool,
    /// Tracks that are not being recorded: the person chose to go on without them (C5).
    missing: Vec<TrackKind>,
}

#[tauri::command(async)]
pub fn recording_status(state: State<AppState>) -> Option<RecordingStatus> {
    state.recorder.lock().unwrap().as_ref().map(|r| RecordingStatus {
        meeting_id: r.meeting_id.clone(),
        elapsed_ms: r.elapsed_ms(),
        paused: r.is_paused(),
        missing: r.missing(),
    })
}

#[derive(Deserialize)]
pub struct StartArgs {
    title: Option<String>,
    domain_id: Option<String>,
    template_id: Option<String>,
    cloud_policy: Option<CloudPolicy>,
    locked_lang: Option<String>,
    /// T6: save captions (and translate them into `live_lang`); only settable before recording.
    #[serde(default)]
    live_captions: bool,
    #[serde(default)]
    live_lang: Option<String>,
}

#[derive(Serialize)]
pub struct StartResult {
    meeting_id: String,
    /// Why system audio is not being captured, if it is not.
    system_error: Option<String>,
    /// Why the microphone is not being captured, if it is not.
    mic_error: Option<String>,
}

#[tauri::command]
pub async fn start_recording(app: AppHandle, state: State<'_, AppState>, args: StartArgs) -> CmdResult<StartResult> {
    // Ends a running self-check and keeps a new one out until recording has started.
    let mut check = state.check.lock().unwrap();
    check.take();
    if state.recorder.lock().unwrap().is_some() {
        return Err("already recording".into());
    }
    if !state.hub.ready() {
        return Err("speech model not installed".into());
    }
    let now = chrono::Local::now();
    let title = args.title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| now.format("%Y-%m-%d %H:%M").to_string());
    let default_policy = CloudPolicy::parse(&state.setting("default_cloud_policy").unwrap_or_default());
    let mut meeting = Meeting {
        id: uuid::Uuid::new_v4().to_string(),
        title,
        started_at: now.timestamp_millis(),
        duration_ms: 0,
        domain_id: args.domain_id.or_else(|| state.setting("default_domain")),
        template_id: args.template_id.or_else(|| state.setting("default_template")),
        cloud_policy: args.cloud_policy.unwrap_or(default_policy),
        status: MeetingStatus::Recording,
        folder: String::new(),
    };
    let folder = state.meetings_dir.join(format!("{}_{}", export::archive_name(&meeting), &meeting.id[..8]));
    meeting.folder = folder.to_string_lossy().into_owned();
    state.db.lock().unwrap().insert_meeting(&meeting).map_err(err)?;

    let emit_app = app.clone();
    let mut emit: recorder::Emit = Arc::new(move |e: RecEvent| {
        let _ = emit_app.emit("rec", e);
    });
    if args.live_captions {
        let local_only = meeting.cloud_policy == CloudPolicy::LocalOnly;
        emit = crate::live::wrap(&app, &meeting.id, args.live_lang.clone().filter(|l| !l.is_empty()), local_only, emit);
    }
    // Live transcription needs the processor and memory more.
    state.local_ai.stop();
    let rec = Recorder::start(
        RecorderConfig { meeting_id: meeting.id.clone(), folder, locked_lang: args.locked_lang.filter(|l| !l.is_empty()) },
        state.hub.clone(),
        state.db.clone(),
        emit,
    )
    .map_err(|e| {
        let _ = state.db.lock().unwrap().delete_meeting(&meeting.id);
        err(e)
    })?;
    let (system_error, mic_error) = (rec.system_error.clone(), rec.mic_error.clone());
    *state.recorder.lock().unwrap() = Some(rec);
    crate::tray::set_recording(&app, true);
    Ok(StartResult { meeting_id: meeting.id, system_error, mic_error })
}

#[tauri::command(async)]
pub fn pause_recording(state: State<AppState>) {
    if let Some(r) = state.recorder.lock().unwrap().as_ref() {
        r.pause();
    }
}

#[tauri::command(async)]
pub fn resume_recording(state: State<AppState>) {
    if let Some(r) = state.recorder.lock().unwrap().as_ref() {
        r.resume();
    }
}

#[tauri::command]
pub async fn stop_recording(app: AppHandle, state: State<'_, AppState>) -> CmdResult<String> {
    let rec = state.recorder.lock().unwrap().take().ok_or("not recording")?;
    let id = rec.meeting_id.clone();
    crate::tray::set_recording(&app, false);
    crate::overlay::close(&app);
    {
        let db = state.db.lock().unwrap();
        db.update_meeting_status(&id, MeetingStatus::Transcribing).map_err(err)?;
    }
    let _ = app.emit("pipeline", PipelineEvent { meeting_id: id.clone(), stage: "transcribing".into(), done: 0, total: 0, status: None });
    let db = state.db.clone();
    let hub = state.hub.clone();
    let id2 = id.clone();
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        // Finishing the ASR backlog is blocking work.
        let dur = tauri::async_runtime::spawn_blocking(move || rec.stop()).await.unwrap_or(0);
        hub.unload_all();
        {
            let mut d = db.lock().unwrap();
            if let Ok(Some(mut m)) = d.get_meeting(&id2) {
                m.duration_ms = dur;
                let _ = d.update_meeting(&m);
            }
            let _ = d.renumber_lines(&id2);
        }
        spawn_processing(app2, id2);
    });
    Ok(id)
}

// ---------------------------------------------------------------- pipeline

#[derive(Serialize, Clone)]
pub struct PipelineEvent {
    meeting_id: String,
    stage: String,
    done: usize,
    total: usize,
    status: Option<MeetingStatus>,
}

impl PipelineEvent {
    pub fn progress(id: &str, stage: &str, done: usize, total: usize) -> Self {
        Self { meeting_id: id.into(), stage: stage.into(), done, total, status: None }
    }
    /// `status` None (meeting gone) still ends the progress display.
    pub fn finished(id: &str, status: Option<MeetingStatus>) -> Self {
        Self { meeting_id: id.into(), stage: "finished".into(), done: 1, total: 1, status: status.or(Some(MeetingStatus::Failed)) }
    }
}

fn template_hint(id: Option<&str>) -> String {
    let v: serde_json::Value = serde_json::from_str(TEMPLATES_JSON).unwrap_or_default();
    v.as_array()
        .and_then(|a| a.iter().find(|t| Some(t["id"].as_str().unwrap_or("")) == id))
        .and_then(|t| t["hint"].as_str())
        .unwrap_or("")
        .to_string()
}

pub fn spawn_processing(app: AppHandle, meeting_id: String) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if !state.processing.lock().unwrap().insert(meeting_id.clone()) {
            return;
        }
        let meeting = state.db.lock().unwrap().get_meeting(&meeting_id).ok().flatten();
        let Some(meeting) = meeting else {
            state.processing.lock().unwrap().remove(&meeting_id);
            return;
        };
        let glossary = state.glossary(meeting.domain_id.as_deref());
        let client = state.llm_client();
        let redact = if state.setting("redact_enabled").as_deref() != Some("0") {
            let custom: Vec<String> = state
                .setting("redact_custom")
                .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                .unwrap_or_default();
            Some(RedactOptions::all(custom))
        } else {
            None
        };
        let opt = PipelineOptions {
            ui_lang: state.ui_lang(),
            redact,
            template_hint: template_hint(meeting.template_id.as_deref()),
            refine_model: client.as_ref().map(|c| c.1.clone()).unwrap_or_default(),
            summary_model: client.as_ref().map(|c| c.2.clone()).unwrap_or_default(),
            ..Default::default()
        };
        let app2 = app.clone();
        let mid = meeting_id.clone();
        let progress: pipeline::Progress = Arc::new(move |stage: &str, done: usize, total: usize| {
            let _ = app2.emit("pipeline", PipelineEvent { meeting_id: mid.clone(), stage: stage.into(), done, total, status: None });
        });
        // D1: who spoke when, before anything reads the transcript.
        let diarized = state.db.lock().unwrap().job_status(&meeting_id, "diarize").ok().flatten().as_deref() == Some("done");
        if !diarized {
            progress("diarizing", 0, 1);
            let app3 = app.clone();
            let mid = meeting_id.clone();
            let r = tauri::async_runtime::spawn_blocking(move || crate::speakers::diarize_meeting(&app3.state::<AppState>(), &mid)).await;
            match r {
                Ok(Ok(())) => {
                    let _ = state.db.lock().unwrap().set_job(&meeting_id, "diarize", "done", None);
                }
                Ok(Err(e)) => {
                    tracing::warn!("diarization skipped for {meeting_id}: {e:#}");
                    let _ = state.db.lock().unwrap().set_job(&meeting_id, "diarize", "failed", Some(&format!("{e:#}")));
                }
                Err(e) => tracing::warn!("diarization task: {e}"),
            }
        }
        // PRD 5.9: the AI pass of the meeting's template writes the minutes;
        // with automatic generation off only refine runs.
        let mut template = {
            let db = state.db.lock().unwrap();
            let tid = meeting.template_id.clone().unwrap_or_else(|| mra_core::ai::DEFAULT_TEMPLATE.into());
            mra_core::ai::template(&db, &tid)
                .or_else(|_| mra_core::ai::template(&db, mra_core::ai::DEFAULT_TEMPLATE))
                .expect("built-in template")
        };
        if !crate::ai_cmds::auto_enabled(&state) {
            template.sections.clear();
        }
        let recording = state.llm_recording("pipeline", Some(&meeting_id));
        let res = mra_core::ai::process_meeting(
            &state.db,
            recording.as_ref().map(|c| c as &dyn mra_core::llm::LlmClient),
            &meeting_id,
            glossary.as_ref(),
            &opt,
            template,
            progress,
        )
        .await;
        let status = match res {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("pipeline failed for {meeting_id}: {e:#}");
                let _ = state.db.lock().unwrap().update_meeting_status(&meeting_id, MeetingStatus::Failed);
                MeetingStatus::Failed
            }
        };
        let (app3, mid) = (app.clone(), meeting_id.clone());
        let r = tauri::async_runtime::spawn_blocking(move || {
            let state = app3.state::<AppState>();
            // Before the local model: it takes minutes, and the transcript is ready now.
            write_archive(&state, &mid);
            // PRD 5.13 V2: no cloud minutes, so let the on-device model write them.
            if matches!(status, MeetingStatus::Done | MeetingStatus::Queued) && crate::local_ai::after_processing(&app3, &mid) {
                write_archive(&state, &mid);
            }
        })
        .await;
        if let Err(e) = r {
            tracing::error!("archiving {meeting_id}: {e}");
        }
        state.processing.lock().unwrap().remove(&meeting_id);
        let _ = app.emit("pipeline", PipelineEvent { meeting_id, stage: "finished".into(), done: 1, total: 1, status: Some(status) });
    });
}

const TRANSCRIPT: &str = "transcript.txt";

/// Keeps transcript.txt / minutes.md / minutes.docx / minutes.pdf next to the audio (F-41).
pub(crate) fn write_archive(state: &AppState, meeting_id: &str) {
    tracing::info!("archive of {meeting_id}: started");
    let ui = state.ui_lang();
    let (m, segs, minutes) = {
        let db = state.db.lock().unwrap();
        let (Ok(Some(m)), Ok(segs)) = (db.get_meeting(meeting_id), db.segments(meeting_id)) else {
            tracing::warn!("archive of {meeting_id}: meeting not readable");
            return;
        };
        (m, segs, db.latest_summary(meeting_id).ok().flatten())
    };
    let save = |name: &str, data: anyhow::Result<Vec<u8>>| {
        let r = data.and_then(|d| Ok(std::fs::write(std::path::Path::new(&m.folder).join(name), d)?));
        if let Err(e) = r {
            tracing::warn!("{name} of {meeting_id}: {e:#}");
        }
    };
    save(TRANSCRIPT, Ok(export::transcript_text(&segs, ui).into_bytes()));
    if let Some((_, _, _, mins)) = minutes {
        save("minutes.md", export::minutes_markdown(&m, &mins, ui).map(String::into_bytes));
        save("minutes.docx", export::minutes_docx(&m, &mins, &segs, ui));
        save("minutes.pdf", mra_pdf::minutes_pdf(&m, &mins, &segs, ui));
    }
    tracing::info!("archive of {meeting_id}: finished");
}

/// Startup: v0.2.0 froze before archiving, leaving finished meetings without files (S8).
pub(crate) fn write_missing_archives(state: &AppState) {
    let done = state.db.lock().unwrap().list_meetings(100_000, 0).unwrap_or_default();
    for m in done.into_iter().filter(|m| m.status == MeetingStatus::Done) {
        let dir = std::path::Path::new(&m.folder);
        if dir.is_dir() && !dir.join(TRANSCRIPT).exists() && !state.is_busy(&m.id) {
            write_archive(state, &m.id);
        }
    }
}

/// Re-runs post-processing; with `regenerate` the summary is redone (e.g.
/// after switching the template, F-22) without re-paying for refine.
#[tauri::command(async)]
pub fn process_meeting(app: AppHandle, state: State<AppState>, id: String, regenerate: bool) -> CmdResult<()> {
    if regenerate {
        let db = state.db.lock().unwrap();
        db.clear_stage(&id, "summarize").map_err(err)?;
        db.clear_stage(&id, pipeline::STAGE_MAP).map_err(err)?;
    }
    spawn_processing(app, id);
    Ok(())
}

/// Sets a meeting's missing duration from its longest saved track.
fn fill_duration(state: &AppState, id: &str) {
    let tracks = state.db.lock().unwrap().tracks(id).unwrap_or_default();
    let ms = tracks.iter().filter_map(|(_, p, _)| recorder::wav_duration_ms(std::path::Path::new(p))).max().unwrap_or(0);
    if ms == 0 {
        return;
    }
    let db = state.db.lock().unwrap();
    if let Ok(Some(mut m)) = db.get_meeting(id) {
        if m.duration_ms == 0 {
            m.duration_ms = ms;
            if let Err(e) = db.update_meeting(&m) {
                tracing::warn!("duration of {id} not saved: {e:#}");
            }
        }
    }
}

/// Meetings recovered by v0.2.0 were left with a zero duration.
pub(crate) fn fill_missing_durations(state: &AppState) {
    let zero: Vec<String> = state
        .db
        .lock()
        .unwrap()
        .list_meetings(10_000, 0)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.duration_ms == 0 && m.status != MeetingStatus::Recording)
        .map(|m| m.id)
        .collect();
    for id in zero {
        fill_duration(state, &id);
    }
}

/// Startup: resume meetings interrupted by a crash or a lost network (F-05, PRD 4.6).
pub fn resume_unfinished(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ids = state.db.lock().unwrap().unfinished_meetings().unwrap_or_default();
    // Meetings still marked "recording" were cut off by a crash: transcribe the
    // audio after the last stored segment, then process.
    let crashed: Vec<String> = state
        .db
        .lock()
        .unwrap()
        .list_meetings(50, 0)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.status == MeetingStatus::Recording)
        .map(|m| m.id)
        .collect();
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        fill_missing_durations(&state);
        write_missing_archives(&state);
    });
    for id in crashed {
        let app2 = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let state = app2.state::<AppState>();
            let tracks = state.db.lock().unwrap().tracks(&id).unwrap_or_default();
            let segs = state.db.lock().unwrap().segments(&id).unwrap_or_default();
            let app3 = app2.clone();
            let emit: recorder::Emit = Arc::new(move |e| {
                let _ = app3.emit("rec", e);
            });
            for (kind, path, _) in tracks {
                let from = segs.iter().filter(|s| s.track_kind == kind).map(|s| s.end_ms).max().unwrap_or(0);
                if let Err(e) = recorder::transcribe_wav(&state.hub, &state.db, &id, kind, std::path::Path::new(&path), from, None, &emit) {
                    tracing::warn!("recovery of {path} failed: {e:#}");
                }
            }
            fill_duration(&state, &id);
            {
                let mut db = state.db.lock().unwrap();
                let _ = db.update_meeting_status(&id, MeetingStatus::Transcribing);
                let _ = db.renumber_lines(&id);
            }
            spawn_processing(app2.clone(), id);
        });
    }
    for id in ids {
        if !crate::import::resume(app, &id) {
            spawn_processing(app.clone(), id);
        }
    }
}

// ---------------------------------------------------------------- corrections

#[tauri::command(async)]
pub fn reject_correction(state: State<AppState>, meeting_id: String, id: i64) -> CmdResult<()> {
    pipeline::reject_correction(&state.db, &meeting_id, id).map_err(err)
}

#[tauri::command(async)]
pub fn accept_correction(state: State<AppState>, meeting_id: String, id: i64) -> CmdResult<()> {
    pipeline::accept_correction(&state.db, &meeting_id, id).map_err(err)
}

#[tauri::command(async)]
pub fn reject_all_ai(state: State<AppState>, meeting_id: String) -> CmdResult<()> {
    pipeline::reject_all_llm(&state.db, &meeting_id).map_err(err)
}

/// A correction the glossary could learn from (F-24).
#[derive(Serialize)]
pub struct Learnable {
    from: String,
    to: String,
    /// Glossary of the meeting, if it has one.
    domain_id: Option<String>,
}

/// Saves a manual edit; returns what the glossary could learn from it.
#[tauri::command(async)]
pub fn edit_segment(state: State<AppState>, segment_id: i64, text: String) -> CmdResult<Option<Learnable>> {
    let ask = state.setting("glossary_learn").as_deref() != Some("0");
    let default_domain = state.setting("default_domain").filter(|d| !d.is_empty());
    let db = state.db.lock().unwrap();
    let (old, meeting): (String, String) = db
        .conn
        .query_row("SELECT text_final,meeting_id FROM segments WHERE id=?1", [segment_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?;
    db.update_segment_user(segment_id, &text).map_err(err)?;
    let Some((from, to)) = mra_core::dict::suggest_term(&old, &text).filter(|_| ask) else { return Ok(None) };
    let domain_id = db.get_meeting(&meeting).map_err(err)?.and_then(|m| m.domain_id).filter(|d| !d.is_empty()).or(default_domain);
    let known = match &domain_id {
        Some(d) => db.terms(d).map_err(err)?.iter().any(|t| t.term == to && t.aliases.contains(&from)),
        None => false,
    };
    Ok((!known).then_some(Learnable { from, to, domain_id }))
}

/// What `glossary_learn` did, so it can be undone.
#[derive(Serialize, Deserialize)]
pub struct Learned {
    term_id: String,
    alias: String,
    /// The term itself is new, not only the alias.
    created: bool,
}

/// Adds "from is misheard for to" to a glossary and records the meeting.
#[tauri::command(async)]
pub fn glossary_learn(state: State<AppState>, meeting_id: String, domain_id: String, from: String, to: String) -> CmdResult<Learned> {
    let clean = |s: String| s.trim().chars().take(100).collect::<String>();
    let (from, to) = (clean(from), clean(to));
    if from.is_empty() || to.is_empty() || from == to {
        return Err("both words are needed and must differ".into());
    }
    let mut db = state.db.lock().unwrap();
    if !db.domains().map_err(err)?.iter().any(|d| d.0 == domain_id) {
        return Err("glossary not found".into());
    }
    let old = db.terms(&domain_id).map_err(err)?.into_iter().find(|t| t.term == to);
    let created = old.is_none();
    let mut t = old.unwrap_or_else(|| Term {
        id: format!("user:{}", uuid::Uuid::new_v4().simple()),
        domain_id,
        term: to,
        aliases: vec![],
        lang: String::new(),
        weight: 1.0,
        note: String::new(),
        source: "learned".into(),
        source_url: String::new(),
    });
    if t.aliases.contains(&from) {
        return Err("this is already in the glossary".into());
    }
    t.aliases.push(from.clone());
    let term_id = t.id.clone();
    let origin = db.term_meeting(&term_id).map_err(err)?.map_or(meeting_id, |m| m.0);
    db.insert_terms(&[t]).map_err(err)?;
    db.set_term_meeting(&term_id, &origin).map_err(err)?;
    Ok(Learned { term_id, alias: from, created })
}

#[tauri::command(async)]
pub fn glossary_unlearn(state: State<AppState>, domain_id: String, learned: Learned) -> CmdResult<()> {
    let mut db = state.db.lock().unwrap();
    let Some(mut t) = db.terms(&domain_id).map_err(err)?.into_iter().find(|t| t.id == learned.term_id) else { return Ok(()) };
    t.aliases.retain(|a| *a != learned.alias);
    if learned.created && t.aliases.is_empty() {
        return db.delete_term(&t.id).map_err(err);
    }
    let origin = db.term_meeting(&t.id).map_err(err)?;
    db.insert_terms(&[t]).map_err(err)?;
    match origin {
        Some((m, _)) => db.set_term_meeting(&learned.term_id, &m).map_err(err),
        None => Ok(()),
    }
}

/// Meetings learned terms came from: term id -> (meeting id, title).
#[tauri::command(async)]
pub fn term_origin(state: State<AppState>, domain_id: String) -> CmdResult<std::collections::HashMap<String, (String, String)>> {
    let db = state.db.lock().unwrap();
    let mut out = std::collections::HashMap::new();
    for t in db.terms(&domain_id).map_err(err)?.into_iter().filter(|t| t.source == "learned") {
        if let Some(m) = db.term_meeting(&t.id).map_err(err)? {
            out.insert(t.id, m);
        }
    }
    Ok(out)
}

#[tauri::command(async)]
pub fn set_action_done(state: State<AppState>, meeting_id: String, index: usize, done: bool) -> CmdResult<()> {
    let db = state.db.lock().unwrap();
    let (_, provider, model, mut m) = db.latest_summary(&meeting_id).map_err(err)?.ok_or("no minutes")?;
    if let Some(a) = m.action_items.get_mut(index) {
        a.done = done;
    }
    db.insert_summary(&meeting_id, &provider, &model, &m).map_err(err)?;
    Ok(())
}

// ---------------------------------------------------------------- export

#[tauri::command(async)]
pub fn export_meeting(state: State<AppState>, id: String, format: String, path: String) -> CmdResult<()> {
    let ui = state.ui_lang();
    let (m, segs, mins) = {
        let db = state.db.lock().unwrap();
        (
            db.get_meeting(&id).map_err(err)?.ok_or("not found")?,
            db.segments(&id).map_err(err)?,
            db.latest_summary(&id).map_err(err)?.map(|x| x.3).unwrap_or_default(),
        )
    };
    match format.as_str() {
        "md" => std::fs::write(&path, export::minutes_markdown(&m, &mins, ui).map_err(err)?),
        "docx" => std::fs::write(&path, export::minutes_docx(&m, &mins, &segs, ui).map_err(err)?),
        "pdf" => std::fs::write(&path, mra_pdf::minutes_pdf(&m, &mins, &segs, ui).map_err(err)?),
        "txt" => std::fs::write(&path, export::transcript_text(&segs, ui)),
        _ => return Err("unknown format".into()),
    }
    .map_err(err)
}

#[tauri::command(async)]
pub fn minutes_markdown(state: State<AppState>, id: String) -> CmdResult<String> {
    let ui = state.ui_lang();
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(&id).map_err(err)?.ok_or("not found")?;
    let mins = db.latest_summary(&id).map_err(err)?.map(|x| x.3).unwrap_or_default();
    export::minutes_markdown(&m, &mins, ui).map_err(err)
}

#[derive(Serialize)]
pub struct DefaultExportName {
    name: String,
}

#[tauri::command(async)]
pub fn default_export_name(state: State<AppState>, id: String) -> CmdResult<DefaultExportName> {
    let m = state.db.lock().unwrap().get_meeting(&id).map_err(err)?.ok_or("not found")?;
    Ok(DefaultExportName { name: export::archive_name(&m) })
}

// ---------------------------------------------------------------- privacy

/// F-34: what would be sent for the first chunk, after redaction.
#[tauri::command(async)]
pub fn preview_cloud_payload(state: State<AppState>, id: String) -> CmdResult<String> {
    let segs = state.db.lock().unwrap().segments(&id).map_err(err)?;
    let chunks = make_chunks(&segs, 1500, state.ui_lang());
    let text = chunks.first().map(|c| c.text.clone()).unwrap_or_default();
    if state.setting("redact_enabled").as_deref() == Some("0") {
        return Ok(text);
    }
    let custom: Vec<String> = state.setting("redact_custom").map(|s| s.lines().map(String::from).collect()).unwrap_or_default();
    Ok(Redactor::new().redact(&text, &RedactOptions::all(custom)))
}

// ---------------------------------------------------------------- glossary & templates

#[derive(Serialize)]
pub struct DomainView {
    id: String,
    name_zh: String,
    name_ja: String,
    builtin: bool,
    count: i64,
}

#[tauri::command(async)]
pub fn list_domains(state: State<AppState>) -> CmdResult<Vec<DomainView>> {
    Ok(state
        .db
        .lock()
        .unwrap()
        .domains()
        .map_err(err)?
        .into_iter()
        .map(|(id, name_zh, name_ja, builtin, count)| DomainView { id, name_zh, name_ja, builtin, count })
        .collect())
}

#[tauri::command(async)]
pub fn create_domain(state: State<AppState>, name: String) -> CmdResult<String> {
    let id = format!("user_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    state.db.lock().unwrap().upsert_domain(&id, &name, &name, false).map_err(err)?;
    Ok(id)
}

#[tauri::command(async)]
pub fn list_terms(state: State<AppState>, domain_id: String) -> CmdResult<Vec<Term>> {
    state.db.lock().unwrap().terms(&domain_id).map_err(err)
}

#[tauri::command(async)]
pub fn import_terms_file(state: State<AppState>, domain_id: String, path: String) -> CmdResult<usize> {
    let content = std::fs::read_to_string(&path).map_err(err)?;
    let is_csv = path.to_lowercase().ends_with(".csv");
    let terms = import_terms(&content, &domain_id, is_csv).map_err(err)?;
    state.db.lock().unwrap().insert_terms(&terms).map_err(err)
}

#[tauri::command(async)]
pub fn save_term(state: State<AppState>, term: Term) -> CmdResult<()> {
    let mut t = term;
    if t.id.is_empty() {
        t.id = format!("{}:{}", t.domain_id, uuid::Uuid::new_v4().simple());
    }
    state.db.lock().unwrap().insert_terms(&[t]).map(|_| ()).map_err(err)
}

#[tauri::command(async)]
pub fn delete_term(state: State<AppState>, id: String) -> CmdResult<()> {
    state.db.lock().unwrap().delete_term(&id).map_err(err)
}

#[tauri::command]
pub fn list_templates() -> serde_json::Value {
    serde_json::from_str(TEMPLATES_JSON).unwrap_or_default()
}

// ---------------------------------------------------------------- providers (BYOK)

#[derive(Serialize)]
pub struct ProviderView {
    config: ProviderConfig,
    key_masked: Option<String>,
}

#[derive(Serialize)]
pub struct ProvidersView {
    presets: Vec<ProviderConfig>,
    saved: Vec<ProviderView>,
    active: Option<String>,
}

#[tauri::command(async)]
pub fn get_providers(state: State<AppState>) -> CmdResult<ProvidersView> {
    let region = state.setting("region").unwrap_or_else(|| "cn".into());
    let providers = state.db.lock().unwrap().providers().map_err(err)?;
    let saved = providers
        .into_iter()
        .map(|(config, keyref)| ProviderView {
            key_masked: keychain::get(&keyref).ok().flatten().map(|k| keychain::masked(&k)),
            config,
        })
        .collect();
    Ok(ProvidersView { presets: region_presets(&region), saved, active: state.setting("provider_active") })
}

#[tauri::command(async)]
pub fn save_provider(state: State<AppState>, config: ProviderConfig, api_key: Option<String>) -> CmdResult<()> {
    let keyref = format!("provider:{}", config.id);
    if let Some(k) = api_key.filter(|k| !k.trim().is_empty()) {
        keychain::set(&keyref, k.trim()).map_err(err)?;
    }
    let db = state.db.lock().unwrap();
    db.upsert_provider(&config, &keyref).map_err(err)?;
    if db.get_setting("provider_active").ok().flatten().is_none() {
        db.set_setting("provider_active", &config.id).map_err(err)?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn delete_provider(state: State<AppState>, id: String) -> CmdResult<()> {
    keychain::delete(&format!("provider:{id}")).map_err(err)?;
    state.db.lock().unwrap().delete_provider(&id).map_err(err)
}

#[tauri::command]
pub async fn test_provider(state: State<'_, AppState>, id: String) -> CmdResult<String> {
    let (cfg, keyref) = state
        .db
        .lock()
        .unwrap()
        .providers()
        .map_err(err)?
        .into_iter()
        .find(|(p, _)| p.id == id)
        .ok_or("provider not saved")?;
    let key = keychain::get(&keyref).map_err(err)?.ok_or("no API key saved")?;
    let c = OpenAiCompatClient::new(cfg, key).map_err(err)?;
    c.test_connection().await.map_err(err)
}

// ---------------------------------------------------------------- language packs

#[derive(Serialize)]
pub struct PackView {
    id: String,
    name: std::collections::HashMap<String, String>,
    engine: langpack::EngineKind,
    size_mb: u32,
    required: bool,
    installed: bool,
    languages: Vec<langpack::Language>,
}

#[tauri::command(async)]
pub fn list_langpacks(state: State<AppState>) -> Vec<PackView> {
    state
        .hub
        .catalog()
        .packs
        .iter()
        .map(|p| PackView {
            id: p.id.clone(),
            name: p.name.clone(),
            engine: p.engine,
            size_mb: p.size_mb,
            required: p.required,
            installed: state.hub.is_installed(p),
            languages: p.languages.clone(),
        })
        .collect()
}

#[tauri::command]
pub async fn install_langpack(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let cn = state.setting("region").as_deref() == Some("cn") && state.setting("model_mirror").as_deref() != Some("github");
    let app2 = app.clone();
    let progress: models::ProgressFn = Arc::new(move |p| {
        let _ = app2.emit("download", p);
    });
    let res = models::install_pack(state.hub.catalog(), state.hub.models_dir(), &id, cn, progress).await;
    if let Err(e) = &res {
        let _ = app.emit(
            "download",
            models::DownloadProgress { pack: id.clone(), file: String::new(), done: 0, total: 0, stage: "error", message: Some(err(e)) },
        );
    }
    res.map_err(err)
}

#[tauri::command(async)]
pub fn remove_langpack(state: State<AppState>, id: String) -> CmdResult<()> {
    state.hub.unload_all();
    models::remove_pack(state.hub.catalog(), state.hub.models_dir(), &id).map_err(err)
}

#[cfg(test)]
mod tests {
    #[test]
    fn macos_versions() {
        assert!(super::macos_ok("14.2"));
        assert!(super::macos_ok("15.0.1"));
        assert!(super::macos_ok("26.1"));
        assert!(!super::macos_ok("14.1.2"));
        assert!(!super::macos_ok("13.6"));
    }
}
