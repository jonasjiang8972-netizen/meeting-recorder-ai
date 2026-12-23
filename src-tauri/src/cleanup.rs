//! Deleting recordings after N days (PRD 5.13 V9, F-47): audio files only,
//! transcript and minutes stay. Off unless `audio_keep_days` is set.

use crate::state::AppState;
use anyhow::{ensure, Result};
use mra_core::model::MeetingStatus;
use rusqlite::params;
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

const SETTING: &str = "audio_keep_days";
const DAY_MS: i64 = 86_400_000;

struct Due {
    id: String,
    title: String,
    files: Vec<PathBuf>,
    bytes: u64,
}

/// Finished meetings older than `days` that still have audio. Meetings being
/// recorded or processed, and failed ones that may need their audio, are left.
fn due(state: &AppState, days: i64, now_ms: i64) -> Result<Vec<Due>> {
    ensure!((1..=3650).contains(&days), "days must be 1-3650");
    let old: Vec<(String, String, Vec<PathBuf>)> = {
        let db = state.db.lock().unwrap();
        db.list_meetings(100_000, 0)?
            .into_iter()
            .filter(|m| m.status == MeetingStatus::Done && m.started_at + m.duration_ms < now_ms - days * DAY_MS)
            .map(|m| Ok((m.id.clone(), m.title, db.tracks(&m.id)?.into_iter().map(|t| PathBuf::from(t.1)).collect())))
            .collect::<Result<_>>()?
    };
    Ok(old
        .into_iter()
        .filter(|(id, _, _)| !state.is_busy(id))
        .filter_map(|(id, title, files)| {
            // Only files inside the app's own meetings folder.
            let files: Vec<PathBuf> = files.into_iter().filter(|f| f.starts_with(&state.meetings_dir) && f.is_file()).collect();
            let bytes = files.iter().map(|f| mra_core::storage::file_size(f)).sum();
            (!files.is_empty()).then_some(Due { id, title, files, bytes })
        })
        .collect())
}

pub fn keep_days(state: &AppState) -> Option<i64> {
    state.setting(SETTING)?.parse().ok().filter(|d| *d > 0)
}

/// Startup and once a day: deletes what is due and logs it.
pub fn run(state: &AppState) -> Result<usize> {
    let Some(days) = keep_days(state) else { return Ok(0) };
    let now = chrono::Utc::now().timestamp_millis();
    let mut n = 0;
    for d in due(state, days, now)? {
        let mut freed = 0;
        for f in &d.files {
            let size = mra_core::storage::file_size(f);
            match std::fs::remove_file(f) {
                Ok(()) => freed += size,
                // In use (playing): the next run gets it.
                Err(e) => tracing::warn!("audio cleanup of {}: {e}", f.display()),
            }
        }
        if freed > 0 {
            state.db.lock().unwrap().conn.execute(
                "INSERT INTO cleanup_log(meeting_id,title,bytes,created_at) VALUES(?1,?2,?3,?4)",
                params![d.id, d.title, freed as i64, now],
            )?;
            n += 1;
        }
    }
    if n > 0 {
        tracing::info!("audio cleanup: {n} meetings older than {days} days");
    }
    Ok(n)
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

#[derive(Serialize)]
pub struct Entry {
    meeting_id: String,
    title: String,
    bytes: i64,
    created_at: i64,
}

#[tauri::command(async)]
pub fn cleanup_log(state: State<AppState>) -> CmdResult<Vec<Entry>> {
    let db = state.db.lock().unwrap();
    let mut st = db.conn.prepare("SELECT meeting_id,title,bytes,created_at FROM cleanup_log ORDER BY id DESC LIMIT 200").map_err(err)?;
    let v = st
        .query_map([], |r| Ok(Entry { meeting_id: r.get(0)?, title: r.get(1)?, bytes: r.get(2)?, created_at: r.get(3)? }))
        .and_then(|rows| rows.collect());
    v.map_err(err)
}
