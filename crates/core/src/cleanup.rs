//! Deleting recordings after N days (PRD 5.13 V9, F-47): audio files only,
//! transcript and minutes stay. Used by the desktop app and the web server.

use crate::db::Db;
use crate::model::MeetingStatus;
use anyhow::{ensure, Result};
use rusqlite::params;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const DAY_MS: i64 = 86_400_000;

pub struct Due {
    pub id: String,
    pub title: String,
    pub files: Vec<PathBuf>,
    pub bytes: u64,
}

pub fn check_days(days: i64) -> Result<()> {
    ensure!((1..=3650).contains(&days), "days must be 1-3650");
    Ok(())
}

/// Finished meetings older than `days` that still have audio inside `root`.
/// Meetings being recorded or processed, and failed ones that may need their
/// audio, are left.
pub fn due(db: &Mutex<Db>, root: &Path, days: i64, now_ms: i64, is_busy: &dyn Fn(&str) -> bool) -> Result<Vec<Due>> {
    check_days(days)?;
    let old: Vec<(String, String, Vec<PathBuf>)> = {
        let db = db.lock().unwrap();
        db.list_meetings(100_000, 0)?
            .into_iter()
            .filter(|m| m.status == MeetingStatus::Done && m.started_at + m.duration_ms < now_ms - days * DAY_MS)
            .map(|m| Ok((m.id.clone(), m.title, db.tracks(&m.id)?.into_iter().map(|t| PathBuf::from(t.1)).collect())))
            .collect::<Result<_>>()?
    };
    Ok(old
        .into_iter()
        .filter(|(id, _, _)| !is_busy(id))
        .filter_map(|(id, title, files)| {
            // Only files inside the app's own meetings folder.
            let files: Vec<PathBuf> = files.into_iter().filter(|f| f.starts_with(root) && f.is_file()).collect();
            let bytes = files.iter().map(|f| crate::storage::file_size(f)).sum();
            (!files.is_empty()).then_some(Due { id, title, files, bytes })
        })
        .collect())
}

/// Deletes what is due and logs it; returns the number of meetings.
pub fn run(db: &Mutex<Db>, root: &Path, days: i64, now_ms: i64, is_busy: &dyn Fn(&str) -> bool) -> Result<usize> {
    let mut n = 0;
    for d in due(db, root, days, now_ms, is_busy)? {
        // It may have been sent for re-processing since the list was made.
        if is_busy(&d.id) {
            continue;
        }
        let mut freed = 0;
        for f in &d.files {
            let size = crate::storage::file_size(f);
            match std::fs::remove_file(f) {
                Ok(()) => freed += size,
                // In use (playing): the next run gets it.
                Err(e) => tracing::warn!("audio cleanup of {}: {e}", f.display()),
            }
        }
        if freed > 0 {
            db.lock().unwrap().conn.execute(
                "INSERT INTO cleanup_log(meeting_id,title,bytes,created_at) VALUES(?1,?2,?3,?4)",
                params![d.id, d.title, freed as i64, now_ms],
            )?;
            n += 1;
        }
    }
    if n > 0 {
        tracing::info!("audio cleanup: {n} meetings older than {days} days");
    }
    Ok(n)
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub meeting_id: String,
    pub title: String,
    pub bytes: i64,
    pub created_at: i64,
}

/// The latest deletions, newest first.
pub fn log(db: &Db) -> Result<Vec<Entry>> {
    let mut st = db.conn.prepare("SELECT meeting_id,title,bytes,created_at FROM cleanup_log ORDER BY id DESC LIMIT 200")?;
    let v = st
        .query_map([], |r| Ok(Entry { meeting_id: r.get(0)?, title: r.get(1)?, bytes: r.get(2)?, created_at: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}
