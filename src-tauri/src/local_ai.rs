//! Offline minutes by a small on-device model (PRD 5.13 V2).
//!
//! Runs after the rule-based analysis when the cloud did not write the
//! minutes: local-only meetings, no key, or no network. One run at a time and
//! never while recording, so live transcription keeps the machine.

use crate::commands::PipelineEvent;
use crate::models::{self, DownloadProgress, ProgressFn};
use crate::state::AppState;
use anyhow::{anyhow, bail, ensure, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

pub struct Model {
    /// Also the `model` stored with the minutes.
    pub id: &'static str,
    file: &'static str,
    /// Repository on Hugging Face and ModelScope.
    repo: &'static str,
    sha256: &'static str,
    pub size_mb: u32,
    /// Free memory needed to start, in MB: weights, context and some slack.
    need_mb: u64,
}

/// Best first.
pub const MODELS: [Model; 2] = [
    Model {
        id: "Qwen3.5-2B",
        file: "Qwen3.5-2B-Q4_K_M.gguf",
        repo: "unsloth/Qwen3.5-2B-GGUF",
        sha256: "",
        size_mb: 1_280,
        need_mb: 3_000,
    },
    Model {
        id: "Qwen3.5-0.8B",
        file: "Qwen3.5-0.8B-Q4_K_M.gguf",
        repo: "unsloth/Qwen3.5-0.8B-GGUF",
        sha256: "",
        size_mb: 530,
        need_mb: 1_500,
    },
];

const DIR: &str = "local-llm";

impl Model {
    fn path(&self, models_dir: &Path) -> PathBuf {
        models_dir.join(DIR).join(self.file)
    }
    fn urls(&self, cn: bool) -> Vec<String> {
        let hf = format!("https://huggingface.co/{}/resolve/main/{}", self.repo, self.file);
        let ms = format!("https://modelscope.cn/models/{}/resolve/master/{}", self.repo, self.file);
        if cn {
            vec![ms, hf]
        } else {
            vec![hf, ms]
        }
    }
}

/// Stops the running model within a token; set when a recording starts.
#[derive(Default)]
pub struct Control {
    cancel: Mutex<Arc<AtomicBool>>,
    running: Mutex<()>,
}

impl Control {
    pub fn stop(&self) {
        self.cancel.lock().unwrap().store(true, Ordering::Relaxed);
    }
}

fn free_mb() -> u64 {
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    s.available_memory() / 1_048_576
}

/// The best installed model that fits into `free` MB.
fn choose(installed: impl Fn(&Model) -> bool, free: u64) -> Result<&'static Model> {
    let have: Vec<&'static Model> = MODELS.iter().filter(|m| installed(m)).collect();
    ensure!(!have.is_empty(), "no local model installed");
    have.into_iter().find(|m| m.need_mb <= free).ok_or_else(|| anyhow!("not enough free memory for the local model ({free} MB free)"))
}

fn enabled(state: &AppState) -> bool {
    state.setting("local_llm").as_deref() != Some("0")
}

/// After processing: replaces rule-based minutes by the local model's, if one
/// is installed and enabled. Problems leave the rule-based result in place.
pub fn after_processing(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    let models_dir = state.data_dir.join("models");
    if !enabled(&state) || !MODELS.iter().any(|m| m.path(&models_dir).is_file()) {
        return;
    }
    let rules = matches!(state.db.lock().unwrap().latest_summary(id), Ok(Some((_, p, m, _))) if p == "local" && m == "rules");
    let tried = matches!(state.db.lock().unwrap().job_status(id, JOB), Ok(Some(s)) if s == "failed");
    if rules && !tried {
        if let Err(e) = run(app, id) {
            tracing::warn!("local minutes for {id} skipped: {e:#}");
        }
    }
}

/// Outcome in `jobs`: "done", "failed" (not tried again by itself) or
/// "pending" (a recording took the machine; `retry_pending` picks it up).
const JOB: &str = "local_minutes";

/// Runs the model for meetings a recording had interrupted.
pub fn retry_pending(app: &AppHandle) {
    let state = app.state::<AppState>();
    if !enabled(&state) || state.recorder.lock().unwrap().is_some() {
        return;
    }
    let ids: Vec<String> = {
        let db = state.db.lock().unwrap();
        let ids = db
            .conn
            .prepare("SELECT meeting_id FROM jobs WHERE stage=?1 AND status='pending'")
            .and_then(|mut st| st.query_map([JOB], |r| r.get(0)).and_then(|rows| rows.collect()));
        ids.unwrap_or_default()
    };
    for id in ids {
        if let Err(e) = run_exclusive(app, &id) {
            tracing::info!("local minutes for {id}: {e}");
        }
    }
}

fn run(app: &AppHandle, id: &str) -> Result<()> {
    let state = app.state::<AppState>();
    let r = write(app, id);
    let interrupted = state.recorder.lock().unwrap().is_some() || state.local_ai.cancel.lock().unwrap().load(Ordering::Relaxed);
    let (status, error) = match &r {
        Ok(()) => ("done", None),
        Err(_) if interrupted => ("pending", None),
        Err(e) => ("failed", Some(format!("{e:#}"))),
    };
    let db = state.db.lock().unwrap();
    // Deleted meetings keep no job rows.
    if db.get_meeting(id)?.is_some() {
        db.set_job(id, JOB, status, error.as_deref())?;
    }
    r
}

fn write(app: &AppHandle, id: &str) -> Result<()> {
    let state = app.state::<AppState>();
    let _one = state.local_ai.running.lock().unwrap();
    let recording = || state.recorder.lock().unwrap().is_some();
    ensure!(!recording(), "a recording is running");
    let cancel = Arc::new(AtomicBool::new(false));
    *state.local_ai.cancel.lock().unwrap() = cancel.clone();
    let ui = state.ui_lang();
    let segs = state.db.lock().unwrap().segments(id)?;
    ensure!(!segs.is_empty(), "the meeting has no transcript");
    // Staged loading: the speech models go before this one comes in.
    state.hub.unload_all();
    let models_dir = state.data_dir.join("models");
    let model = choose(|m| m.path(&models_dir).is_file(), free_mb())?;
    let event = |done, total| {
        let _ = app.emit("pipeline", PipelineEvent::progress(id, "local_minutes", done, total));
    };
    event(0, 0);
    let minutes = {
        let mut llm = mra_local_llm::LocalLlm::load(&model.path(&models_dir), crate::speakers::threads(), cancel)?;
        // A recording may have started, or the meeting been deleted, meanwhile.
        let stop = || recording() || !matches!(state.db.lock().unwrap().get_meeting(id), Ok(Some(_)));
        mra_core::local_minutes::run(&mut llm, &segs, ui, &event, &stop)?
    };
    let db = state.db.lock().unwrap();
    // Cloud minutes that arrived in the meantime are better; keep them.
    if db.latest_summary(id)?.is_some_and(|s| s.3.source == "cloud") {
        bail!("cloud minutes are there already");
    }
    db.insert_summary(id, "local", model.id, &minutes)?;
    db.reindex_meeting(id)
}

// ---------------------------------------------------------------- commands

#[tauri::command(async)]
pub fn local_model_status(state: State<AppState>) -> Value {
    let dir = state.data_dir.join("models");
    json!({
        "enabled": enabled(&state),
        "supported": mra_local_llm::cpu_supported(),
        "free_mb": free_mb(),
        "models": MODELS.iter().map(|m| json!({
            "id": m.id, "size_mb": m.size_mb, "need_mb": m.need_mb, "installed": m.path(&dir).is_file(),
        })).collect::<Vec<_>>(),
    })
}

fn model(id: &str) -> CmdResult<&'static Model> {
    MODELS.iter().find(|m| m.id == id).ok_or_else(|| "unknown model".into())
}

#[tauri::command]
pub async fn local_model_install(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let m = model(&id)?;
    let dest = m.path(&state.data_dir.join("models"));
    let cn = state.setting("region").as_deref() != Some("jp");
    let app2 = app.clone();
    let progress: ProgressFn = Arc::new(move |p| {
        let _ = app2.emit("download", p);
    });
    let end = |stage, message| DownloadProgress { pack: m.id.into(), file: m.file.into(), done: 1, total: 1, stage, message };
    let res = async {
        std::fs::create_dir_all(dest.parent().expect("has a parent"))?;
        let mut errors = Vec::new();
        for url in m.urls(cn) {
            match models::download(&url, &dest, m.sha256, m.id, &progress).await {
                Ok(()) => return Ok(()),
                Err(e) => errors.push(format!("{e:#}")),
            }
        }
        bail!("{}", errors.join("; "))
    }
    .await;
    progress(match &res {
        Ok(()) => end("done", None),
        Err(e) => end("error", Some(err(e))),
    });
    res.map_err(err)
}

#[tauri::command(async)]
pub fn local_model_remove(state: State<AppState>, id: String) -> CmdResult<()> {
    let m = model(&id)?;
    state.local_ai.stop();
    let _idle = state.local_ai.running.lock().unwrap();
    std::fs::remove_file(m.path(&state.data_dir.join("models"))).map_err(err)
}

/// Writes the minutes again with the local model, on request.
#[tauri::command(async)]
pub fn local_minutes_run(app: AppHandle, state: State<AppState>, id: String) -> CmdResult<()> {
    if state.recorder.lock().unwrap().is_some() {
        return Err("recording".into());
    }
    if state.db.lock().unwrap().latest_summary(&id).map_err(err)?.is_some_and(|s| s.3.source == "cloud") {
        return Err("this meeting already has cloud minutes".into());
    }
    run_exclusive(&app, &id)
}

fn run_exclusive(app: &AppHandle, id: &str) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if !state.processing.lock().unwrap().insert(id.to_string()) {
        return Err("the meeting is being processed".into());
    }
    let r = run(app, id);
    if r.is_ok() {
        crate::commands::write_archive(&state, id);
    }
    state.processing.lock().unwrap().remove(id);
    let status = state.db.lock().unwrap().get_meeting(id).ok().flatten().map(|m| m.status);
    let _ = app.emit("pipeline", PipelineEvent::finished(id, status));
    r.map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_best_model_that_fits() {
        assert_eq!(choose(|_| true, 6_000).unwrap().id, "Qwen3.5-2B");
        assert_eq!(choose(|_| true, 2_500).unwrap().id, "Qwen3.5-0.8B");
        assert!(choose(|_| true, 1_000).is_err());
        assert!(choose(|m| m.id == "Qwen3.5-2B", 2_500).is_err());
        assert!(choose(|_| false, 9_000).is_err());
    }

    #[test]
    fn china_uses_the_mirror_first() {
        assert!(MODELS[0].urls(true)[0].starts_with("https://modelscope.cn/"));
        assert!(MODELS[0].urls(false)[0].starts_with("https://huggingface.co/"));
        assert!(free_mb() > 0);
    }
}
