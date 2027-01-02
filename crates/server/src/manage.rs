//! Recording management: tags, audio playback, transcript edits, batch
//! actions, zip export, storage overview and cleanup.

use crate::api::{bad, not_found, ApiError, R};
use crate::state::{Prefs, Shared};
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::Json;
use mra_core::export;
use mra_core::model::*;
use mra_core::storage;
use mra_core::{cleanup as audio_cleanup, store, voiceprint};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Write;
use tower::ServiceExt;

// ---------------- shared helpers ----------------

pub fn tags_of(state: &Shared, id: &str) -> Vec<String> {
    let db = state.db.lock().unwrap();
    db.conn
        .query_row("SELECT tags FROM web_meta WHERE meeting_id=?1", [id], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn set_tags(state: &Shared, id: &str, tags: &[String]) -> R<()> {
    let mut clean: Vec<String> = tags.iter().map(|t| t.trim().chars().take(30).collect::<String>()).filter(|t| !t.is_empty()).collect();
    clean.sort();
    clean.dedup();
    clean.truncate(20);
    let db = state.db.lock().unwrap();
    db.conn.execute(
        "INSERT INTO web_meta(meeting_id,tags) VALUES(?1,?2) ON CONFLICT(meeting_id) DO UPDATE SET tags=excluded.tags",
        params![id, serde_json::to_string(&clean)?],
    )?;
    Ok(())
}

fn audio_root(state: &Shared) -> std::path::PathBuf {
    state.cfg.audio_dir()
}

/// Deletes a meeting, its server rows and its audio folder.
pub fn delete_meeting(state: &Shared, id: &str) -> R<()> {
    if state.is_busy(id) {
        return Err(bad("meeting is being processed; try again when it finishes"));
    }
    let folder = {
        let db = state.db.lock().unwrap();
        let m = db.get_meeting(id)?.ok_or_else(not_found)?;
        db.delete_meeting(id)?;
        store::delete_meeting(&db, id)?;
        db.conn.execute("DELETE FROM settings WHERE key=?1", [format!("analysis:{id}")])?;
        m.folder
    };
    let root = audio_root(state);
    let p = std::path::PathBuf::from(folder);
    if p.starts_with(&root) && p != root {
        let _ = std::fs::remove_dir_all(p);
    }
    Ok(())
}

/// Removes the audio files but keeps transcript and minutes.
pub fn delete_audio(state: &Shared, id: &str) -> R<u64> {
    if state.is_busy(id) {
        return Err(bad("meeting is being processed"));
    }
    let tracks = state.db.lock().unwrap().tracks(id)?;
    let root = audio_root(state);
    let mut freed = 0;
    for (_, path, _) in tracks {
        let p = std::path::Path::new(&path);
        if p.starts_with(&root) && p.is_file() {
            freed += storage::file_size(p);
            let _ = std::fs::remove_file(p);
            if let Some(dir) = p.parent().filter(|d| *d != root.as_path()) {
                let _ = std::fs::remove_dir(dir); // only succeeds when empty
            }
        }
    }
    Ok(freed)
}

/// Throws away transcript, corrections, speakers and minutes and runs the
/// whole job again from the kept audio.
pub fn retranscribe(state: &Shared, id: &str) -> R<()> {
    if state.is_busy(id) {
        return Err(bad("already processing"));
    }
    {
        let mut db = state.db.lock().unwrap();
        db.get_meeting(id)?.ok_or_else(not_found)?;
        if !db.tracks(id)?.iter().any(|t| std::path::Path::new(&t.1).is_file()) {
            return Err(bad("audio was not kept for this meeting; re-transcription needs the audio"));
        }
        let tx = db.conn.transaction()?;
        tx.execute("DELETE FROM corrections WHERE segment_id IN (SELECT id FROM segments WHERE meeting_id=?1)", [id])?;
        tx.execute("DELETE FROM segments WHERE meeting_id=?1", [id])?;
        tx.execute("DELETE FROM summaries WHERE meeting_id=?1", [id])?;
        // Written from the old transcript; kept, they would come back as the new minutes.
        tx.execute("DELETE FROM ai_outputs WHERE meeting_id=?1", [id])?;
        tx.execute("DELETE FROM jobs WHERE meeting_id=?1", [id])?;
        tx.execute("DELETE FROM chunk_jobs WHERE meeting_id=?1", [id])?;
        tx.execute("DELETE FROM web_speakers WHERE meeting_id=?1", [id])?;
        crate::translate::clear(&tx, id)?;
        tx.execute("DELETE FROM settings WHERE key=?1", [format!("analysis:{id}")])?;
        tx.execute("UPDATE web_meta SET error='' WHERE meeting_id=?1", [id])?;
        tx.execute("UPDATE meetings SET status='transcribing' WHERE id=?1", [id])?;
        tx.commit()?;
        voiceprint::reset_matches(&db, id)?;
    }
    state.set_progress(id, "queued", 0, 1);
    state.jobs.send(id.to_string())?;
    Ok(())
}

/// Re-runs analysis and minutes from the current transcript.
pub fn regenerate(state: &Shared, id: &str) -> R<()> {
    if state.is_busy(id) {
        return Err(bad("already processing"));
    }
    {
        let db = state.db.lock().unwrap();
        let m = db.get_meeting(id)?.ok_or_else(not_found)?;
        let no_text = db.segments(id)?.is_empty();
        if no_text && !db.tracks(id)?.iter().any(|t| std::path::Path::new(&t.1).is_file()) {
            return Err(bad("no transcript and no audio to process"));
        }
        for st in ["summarize_map", "summarize_reduce", "summarize"] {
            db.clear_stage(id, st)?;
        }
        db.conn.execute("DELETE FROM summaries WHERE meeting_id=?1", [id])?;
        let next = if m.status == MeetingStatus::Failed && no_text { MeetingStatus::Transcribing } else { MeetingStatus::Summarizing };
        db.update_meeting_status(id, next)?;
    }
    state.set_progress(id, "queued", 0, 1);
    state.jobs.send(id.to_string())?;
    Ok(())
}

// ---------------- handlers ----------------

/// Streams a kept audio track with HTTP Range support (seeking in <audio>).
pub async fn audio(State(state): State<Shared>, Path((id, kind)): Path<(String, String)>, req: Request) -> R<Response> {
    let path = {
        let db = state.db.lock().unwrap();
        db.tracks(&id)?.into_iter().find(|t| t.0.as_str() == kind).map(|t| t.1).ok_or_else(not_found)?
    };
    let p = std::path::PathBuf::from(&path);
    if !p.starts_with(audio_root(&state)) || !p.is_file() {
        return Err(not_found());
    }
    let mime = if path.ends_with(".ogg") { "audio/ogg" } else if path.ends_with(".webm") { "audio/webm" } else { "application/octet-stream" };
    let svc = tower_http::services::ServeFile::new_with_mime(&p, &mime.parse().unwrap());
    let res = svc.oneshot(req).await.map_err(|e| ApiError::from(e))?;
    Ok(res.map(Body::new).into_response())
}

#[derive(Deserialize)]
pub struct EditSeg {
    text: String,
}

pub async fn edit_segment(State(state): State<Shared>, Path((id, seg)): Path<(String, i64)>, Json(e): Json<EditSeg>) -> R<Json<Value>> {
    let text = e.text.trim();
    if text.is_empty() {
        return Err(bad("empty text"));
    }
    let learn = state.prefs().glossary_learn;
    let db = state.db.lock().unwrap();
    let old: Option<(String, String)> =
        db.conn.query_row("SELECT meeting_id,text_final FROM segments WHERE id=?1", [seg], |r| Ok((r.get(0)?, r.get(1)?))).ok();
    let Some((_, old)) = old.filter(|o| o.0 == id) else { return Err(not_found()) };
    db.update_segment_user(seg, text)?;
    db.reindex_meeting(&id)?;
    // What the glossary could learn from this edit (PRD 5.15 W5).
    let suggest = mra_core::dict::suggest_term(&old, text).filter(|_| learn);
    let known = |(from, to): &(String, String)| -> anyhow::Result<bool> {
        Ok(db.terms(crate::insight::GLOSSARY_DOMAIN)?.iter().any(|t| t.term == *to && t.aliases.contains(from)))
    };
    let suggest = match suggest {
        Some(s) if !known(&s)? => json!({"from": s.0, "to": s.1}),
        _ => Value::Null,
    };
    Ok(Json(json!({"ok": true, "learn": suggest})))
}

pub async fn delete_audio_one(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    let freed = delete_audio(&state, &id)?;
    Ok(Json(json!({"ok": true, "freed": freed})))
}

pub async fn retranscribe_one(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    retranscribe(&state, &id)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct Batch {
    ids: Vec<String>,
    /// delete | delete_audio | retranscribe | regenerate | add_tag | remove_tag
    action: String,
    #[serde(default)]
    tag: String,
}

pub async fn batch(State(state): State<Shared>, Json(b): Json<Batch>) -> R<Json<Value>> {
    if b.ids.len() > 1000 {
        return Err(bad("too many"));
    }
    let mut ok = 0;
    let mut freed = 0u64;
    let mut errors: Vec<Value> = Vec::new();
    for id in &b.ids {
        let r: R<()> = match b.action.as_str() {
            "delete" => delete_meeting(&state, id),
            "delete_audio" => delete_audio(&state, id).map(|f| freed += f),
            "retranscribe" => retranscribe(&state, id),
            "regenerate" => regenerate(&state, id),
            "add_tag" | "remove_tag" => {
                let mut t = tags_of(&state, id);
                if b.action == "add_tag" {
                    t.push(b.tag.clone());
                } else {
                    t.retain(|x| x != b.tag.trim());
                }
                set_tags(&state, id, &t)
            }
            _ => return Err(bad("unknown action")),
        };
        match r {
            Ok(()) => ok += 1,
            Err(e) => errors.push(json!({"id": id, "error": e.message()})),
        }
    }
    Ok(Json(json!({"ok": ok, "freed": freed, "errors": errors})))
}

#[derive(Deserialize)]
pub struct ZipQ {
    #[serde(default)]
    lang: String,
    #[serde(default)]
    mode: String,
    ids: String,
    #[serde(default = "default_fmts")]
    fmt: String,
}
fn default_fmts() -> String {
    "md,docx".into()
}

/// Several meetings as one zip, one folder per meeting.
pub async fn export_zip(State(state): State<Shared>, Query(q): Query<ZipQ>) -> R<Response> {
    let _one = state.heavy.lock().await;
    let st = state.clone();
    let zip = tokio::task::spawn_blocking(move || build_zip(&st, &q)).await??;
    let date = chrono::Local::now().format("%Y-%m-%d");
    Ok(Response::builder()
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"meetings_{date}.zip\""))
        .body(Body::from(zip))?)
}

fn build_zip(state: &Shared, q: &ZipQ) -> R<Vec<u8>> {
    let fmts: Vec<&str> = q.fmt.split(',').filter(|f| matches!(*f, "md" | "txt" | "docx" | "pdf")).collect();
    if fmts.is_empty() {
        return Err(bad("fmt must list md, txt, docx or pdf"));
    }
    let ids: Vec<&str> = q.ids.split(',').filter(|s| !s.is_empty()).take(500).collect();
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut used = std::collections::HashSet::new();
        for id in ids {
            let Some(m) = state.db.lock().unwrap().get_meeting(id)? else { continue };
            let mut dir = export::archive_name(&m);
            if !used.insert(dir.clone()) {
                dir = format!("{dir}_{}", &m.id[..8.min(m.id.len())]);
            }
            let plain = crate::api::ExportQ::default();
            let tl = crate::api::ExportQ { lang: q.lang.clone(), mode: q.mode.clone() };
            // With a language: the original plus, where one exists, the translation.
            let has_tl = !q.lang.is_empty() && !crate::translate::for_export(state, id, &q.lang)?.0.is_empty();
            for f in &fmts {
                for eq in [Some(&plain), has_tl.then_some(&tl)].into_iter().flatten() {
                    let (bytes, _, ext, name) = crate::api::render_export(state, id, f, eq)?;
                    zw.start_file(format!("{dir}/{name}.{ext}"), opt)?;
                    zw.write_all(&bytes)?;
                }
            }
            let caps = crate::live::txt(state, id)?;
            if !caps.is_empty() {
                zw.start_file(format!("{dir}/{dir}_live.txt"), opt)?;
                zw.write_all(caps.as_bytes())?;
            }
        }
        zw.finish()?;
    }
    Ok(buf.into_inner())
}

#[derive(Deserialize)]
pub struct StorageQ {
    #[serde(default)]
    exports: bool,
}

/// Whole-server storage: totals by kind, the largest meetings, disk space.
pub async fn storage_overview(State(state): State<Shared>, Query(q): Query<StorageQ>) -> R<Json<Value>> {
    let ui = state.ui_lang();
    let cfg = state.cfg.clone();
    let (per, count) = {
        let db = state.db.lock().unwrap();
        let ms = db.list_meetings(100_000, 0)?;
        let mut per = Vec::with_capacity(ms.len());
        for m in &ms {
            let s = storage::meeting_storage(&db, &m.id, ui, q.exports)?;
            per.push((m.clone(), s));
        }
        (per, ms.len())
    };
    let sum = |f: &dyn Fn(&storage::MeetingStorage) -> u64| per.iter().map(|p| f(&p.1)).sum::<u64>();
    let audio = sum(&|s| s.audio_total);
    let transcript = sum(&|s| s.transcript);
    let minutes = sum(&|s| s.minutes);
    let corrections = sum(&|s| s.corrections);
    let exports = q.exports.then(|| {
        json!({
            "md": sum(&|s| s.exports.as_ref().map(|e| e.md).unwrap_or(0)),
            "txt": sum(&|s| s.exports.as_ref().map(|e| e.txt).unwrap_or(0)),
            "docx": sum(&|s| s.exports.as_ref().map(|e| e.docx).unwrap_or(0)),
        })
    });
    let with_audio = per.iter().filter(|p| p.1.audio_total > 0).count();
    let mut largest: Vec<&(Meeting, storage::MeetingStorage)> = per.iter().collect();
    largest.sort_by_key(|p| std::cmp::Reverse(p.1.total()));
    let largest: Vec<Value> = largest
        .into_iter()
        .take(10)
        .map(|(m, s)| json!({"id": m.id, "title": m.title, "started_at": m.started_at, "duration_ms": m.duration_ms, "storage": s, "total": s.total()}))
        .collect();
    let db_file = storage::sqlite_size(&cfg.db_path());
    let models = storage::dir_size(&cfg.models_dir);
    let (disk_total, disk_free) = disk_space(&cfg.data_dir);
    let hours: f64 = per.iter().map(|p| p.0.duration_ms as f64).sum::<f64>() / 3_600_000.0;
    Ok(Json(json!({
        "meetings": count, "meetings_with_audio": with_audio, "hours": hours,
        "audio": audio, "transcript": transcript, "minutes": minutes, "corrections": corrections,
        "db_file": db_file, "models": models, "exports": exports,
        "disk": {"total": disk_total, "free": disk_free},
        "largest": largest, "prefs": state.prefs(),
    })))
}

#[cfg(target_os = "linux")]
fn disk_space(p: &std::path::Path) -> (u64, u64) {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return (0, 0) };
    // SAFETY: statvfs writes into the zeroed struct we own.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) != 0 {
            return (0, 0);
        }
        ((s.f_blocks as u64) * (s.f_frsize as u64), (s.f_bavail as u64) * (s.f_frsize as u64))
    }
}
#[cfg(not(target_os = "linux"))]
fn disk_space(_: &std::path::Path) -> (u64, u64) {
    (0, 0)
}

#[derive(Deserialize)]
pub struct Cleanup {
    /// "audio" (delete audio, keep text) or "meetings" (delete whole meetings)
    what: String,
    #[serde(default)]
    older_than_days: u32,
    /// Only meetings with this status ("failed"), empty = any.
    #[serde(default)]
    status: String,
    #[serde(default)]
    dry_run: bool,
}

/// Bulk cleanup by age / status. `dry_run` reports what would go.
pub async fn cleanup(State(state): State<Shared>, Json(c): Json<Cleanup>) -> R<Json<Value>> {
    let cutoff = chrono::Utc::now().timestamp_millis() - c.older_than_days as i64 * 86_400_000;
    let ui = state.ui_lang();
    let targets: Vec<(String, u64)> = {
        let db = state.db.lock().unwrap();
        let mut v = Vec::new();
        for m in db.list_meetings(100_000, 0)? {
            if m.started_at > cutoff || (!c.status.is_empty() && m.status.as_str() != c.status) {
                continue;
            }
            let s = storage::meeting_storage(&db, &m.id, ui, false)?;
            let bytes = if c.what == "audio" { s.audio_total } else { s.total() };
            if c.what == "audio" && bytes == 0 {
                continue;
            }
            v.push((m.id, bytes));
        }
        v
    };
    let bytes: u64 = targets.iter().map(|t| t.1).sum();
    if c.dry_run {
        return Ok(Json(json!({"count": targets.len(), "bytes": bytes})));
    }
    let mut done = 0;
    for (id, _) in &targets {
        let r = match c.what.as_str() {
            "audio" => delete_audio(&state, id).map(|_| ()),
            "meetings" => delete_meeting(&state, id),
            _ => return Err(bad("what must be audio or meetings")),
        };
        if r.is_ok() {
            done += 1;
        }
    }
    Ok(Json(json!({"count": done, "bytes": bytes})))
}

/// Only the fields sent are changed.
#[derive(Deserialize)]
pub struct PrefsPatch {
    keep_audio: Option<bool>,
    audio_kbps: Option<u32>,
    redact: Option<bool>,
    redact_words: Option<Vec<String>>,
    glossary_learn: Option<bool>,
}

fn save_prefs(state: &Shared, change: impl FnOnce(&mut Prefs)) -> R<()> {
    let db = state.db.lock().unwrap();
    let mut p: Prefs = db.get_setting("web:prefs")?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    change(&mut p);
    Ok(db.set_setting("web:prefs", &serde_json::to_string(&p)?)?)
}

pub async fn put_prefs(State(state): State<Shared>, Json(n): Json<PrefsPatch>) -> R<Json<Value>> {
    save_prefs(&state, |p| {
        p.keep_audio = n.keep_audio.unwrap_or(p.keep_audio);
        p.audio_kbps = n.audio_kbps.unwrap_or(p.audio_kbps).clamp(8, 64);
        p.redact = n.redact.unwrap_or(p.redact);
        p.glossary_learn = n.glossary_learn.unwrap_or(p.glossary_learn);
        if let Some(w) = n.redact_words {
            let mut w: Vec<String> = w.iter().map(|x| x.trim().chars().take(60).collect()).filter(|x: &String| !x.is_empty()).collect();
            w.sort();
            w.dedup();
            w.truncate(500);
            p.redact_words = w;
        }
    })?;
    Ok(Json(json!({"ok": true})))
}

// ---------------- audio cleanup after N days (PRD 5.15 W6) ----------------

/// Deletes the audio that is due, if the cleanup is on.
pub fn auto_cleanup(state: &Shared) -> anyhow::Result<usize> {
    let Some(days) = state.prefs().audio_keep_days else { return Ok(0) };
    let now = chrono::Utc::now().timestamp_millis();
    audio_cleanup::run(&state.db, &audio_root(state), days, now, &|id| state.is_busy(id))
}

#[derive(Deserialize)]
pub struct DaysQ {
    days: i64,
}

/// What turning the cleanup on with `days` would delete now.
pub async fn auto_cleanup_preview(State(state): State<Shared>, Query(q): Query<DaysQ>) -> R<Json<Value>> {
    let now = chrono::Utc::now().timestamp_millis();
    let due = audio_cleanup::due(&state.db, &audio_root(&state), q.days, now, &|id| state.is_busy(id)).map_err(|e| bad(e.to_string()))?;
    Ok(Json(json!({"meetings": due.len(), "bytes": due.iter().map(|d| d.bytes).sum::<u64>()})))
}

#[derive(Deserialize)]
pub struct SetDays {
    /// null: keep audio for good.
    days: Option<i64>,
}

/// Saves the setting and applies it at once.
pub async fn set_auto_cleanup(State(state): State<Shared>, Json(r): Json<SetDays>) -> R<Json<Value>> {
    if let Some(d) = r.days {
        audio_cleanup::check_days(d).map_err(|e| bad(e.to_string()))?;
    }
    save_prefs(&state, |p| p.audio_keep_days = r.days)?;
    let n = tokio::task::spawn_blocking(move || auto_cleanup(&state)).await??;
    Ok(Json(json!({"ok": true, "meetings": n})))
}

pub async fn cleanup_log(State(state): State<Shared>) -> R<Json<Value>> {
    Ok(Json(json!(audio_cleanup::log(&state.db.lock().unwrap())?)))
}
