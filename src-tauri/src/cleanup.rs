//! Deleting recordings after N days (PRD 5.13 V9, F-47): audio files only,
//! transcript and minutes stay. Off unless `audio_keep_days` is set.

use crate::state::AppState;
use anyhow::Result;
use mra_core::cleanup::{self, Due, Entry};
use serde::Serialize;
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

const SETTING: &str = "audio_keep_days";

fn due(state: &AppState, days: i64, now_ms: i64) -> Result<Vec<Due>> {
    cleanup::due(&state.db, &state.meetings_dir, days, now_ms, &|id| state.is_busy(id))
}

pub fn keep_days(state: &AppState) -> Option<i64> {
    state.setting(SETTING)?.parse().ok().filter(|d| *d > 0)
}

/// Startup and once a day: deletes what is due and logs it.
pub fn run(state: &AppState) -> Result<usize> {
    let Some(days) = keep_days(state) else { return Ok(0) };
    cleanup::run(&state.db, &state.meetings_dir, days, chrono::Utc::now().timestamp_millis(), &|id| state.is_busy(id))
}

#[derive(Serialize)]
pub struct Preview {
    meetings: usize,
    bytes: u64,
}

/// What turning the cleanup on with `days` would delete now.
#[tauri::command(async)]
pub fn cleanup_preview(state: State<AppState>, days: i64) -> CmdResult<Preview> {
    let d = due(&state, days, chrono::Utc::now().timestamp_millis()).map_err(err)?;
    Ok(Preview { meetings: d.len(), bytes: d.iter().map(|x| x.bytes).sum() })
}

/// Sets the days to keep audio (None = keep forever) and applies it at once.
#[tauri::command(async)]
pub fn cleanup_set(state: State<AppState>, days: Option<i64>) -> CmdResult<usize> {
    if days.is_some_and(|d| !(1..=3650).contains(&d)) {
        return Err("days must be 1-3650".into());
    }
    state.db.lock().unwrap().set_setting(SETTING, &days.map(|d| d.to_string()).unwrap_or_default()).map_err(err)?;
    run(&state).map_err(err)
}

#[tauri::command(async)]
pub fn cleanup_log(state: State<AppState>) -> CmdResult<Vec<Entry>> {
    cleanup::log(&state.db.lock().unwrap()).map_err(err)
}
