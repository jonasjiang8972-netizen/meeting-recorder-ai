//! Post-meeting translation (PRD 5.8 T1-T5): storage, background task, API.
//! The prompts, batching and validation live in mra_core::translate.

use crate::api::{bad, not_found, R};
use crate::state::Shared;
use axum::extract::{Path, State};
use axum::Json;
use mra_core::model::{CloudPolicy, MeetingStatus, Minutes};
use mra_core::translate as tr;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS web_translations (
    meeting_id TEXT NOT NULL,
    lang TEXT NOT NULL,
    line_no INTEGER NOT NULL,
    text TEXT NOT NULL,
    src_hash TEXT NOT NULL,
    PRIMARY KEY (meeting_id, lang, line_no)
);
CREATE TABLE IF NOT EXISTS web_translation_minutes (
    meeting_id TEXT NOT NULL,
    lang TEXT NOT NULL,
    minutes_json TEXT NOT NULL,
    src_hash TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    PRIMARY KEY (meeting_id, lang)
);
"#;

/// A running or failed translation of one meeting.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TlProgress {
    pub lang: String,
    pub done: usize,
    pub total: usize,
    pub running: bool,
    pub error: String,
}

/// Short hash of a source text, to tell when a translation is stale.
pub fn src_hash(s: &str) -> String {
    hex::encode(&Sha256::digest(s.as_bytes())[..8])
}

/// Removes every translation of a meeting (meeting deleted or re-transcribed).
pub fn clear(conn: &rusqlite::Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM web_translations WHERE meeting_id=?1", [id])?;
    conn.execute("DELETE FROM web_translation_minutes WHERE meeting_id=?1", [id])?;
    Ok(())
}

/// Stored translation of one language: line -> (text, stale), minutes.
pub fn load(state: &Shared, id: &str, lang: &str) -> anyhow::Result<(BTreeMap<i64, (String, bool)>, Option<(Minutes, bool)>)> {
    let db = state.db.lock().unwrap();
    let segs = db.segments(id)?;
    let cur: BTreeMap<i64, String> = segs.iter().map(|s| (s.line_no, src_hash(&s.text_final))).collect();
    let mut st = db.conn.prepare("SELECT line_no,text,src_hash FROM web_translations WHERE meeting_id=?1 AND lang=?2")?;
    let lines = st
        .query_map(params![id, lang], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(n, _, _)| cur.contains_key(n))
        .map(|(n, t, h)| (n, (t, cur.get(&n) != Some(&h))))
        .collect();
    let mins_hash = db.latest_summary(id)?.map(|x| src_hash(&serde_json::to_string(&x.3).unwrap_or_default()));
    let minutes = db
        .conn
        .query_row(
            "SELECT minutes_json,src_hash FROM web_translation_minutes WHERE meeting_id=?1 AND lang=?2",
            params![id, lang],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .ok()
        .and_then(|(j, h)| serde_json::from_str::<Minutes>(&j).ok().map(|m| (m, mins_hash.as_deref() != Some(h.as_str()))));
    Ok((lines, minutes))
}

/// Languages with a stored translation, with counts.
pub fn summary(state: &Shared, id: &str) -> anyhow::Result<Value> {
    let langs: Vec<String> = {
        let db = state.db.lock().unwrap();
        let mut st = db.conn.prepare(
            "SELECT lang FROM web_translations WHERE meeting_id=?1 UNION SELECT lang FROM web_translation_minutes WHERE meeting_id=?1",
        )?;
        let v = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        v
    };
    let total = state.db.lock().unwrap().segments(id)?.len();
    let mut out = Vec::new();
    for l in langs {
        let (lines, mins) = load(state, id, &l)?;
        let stale = lines.values().filter(|x| x.1).count();
        out.push(json!({"lang": l, "lines": lines.len() - stale, "stale": stale, "total": total,
                        "minutes": mins.is_some(), "minutes_stale": mins.map(|m| m.1).unwrap_or(false)}));
    }
    let progress = state.translating.lock().unwrap().get(id).cloned();
    Ok(json!({"languages": out, "progress": progress,
              "targets": tr::TARGETS.iter().map(|t| json!({"code": t.0, "name": t.2})).collect::<Vec<_>>()}))
}

#[derive(Deserialize)]
pub struct StartReq {
    lang: String,
}

pub async fn start(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<StartReq>) -> R<Json<Value>> {
    let lang = r.lang;
    if tr::target_name(&lang).is_none() {
        return Err(bad("unsupported language"));
    }
    {
        let db = state.db.lock().unwrap();
        let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
        if m.cloud_policy == CloudPolicy::LocalOnly {
            return Err(bad("this meeting is set to local only; translation would send its text to the AI model"));
        }
        if m.status != MeetingStatus::Done || db.segments(&id)?.is_empty() {
            return Err(bad("the meeting is not processed yet"));
        }
    }
    if state.is_busy(&id) {
        return Err(bad("the meeting is being processed"));
    }
    if state.llm_client()?.is_none() {
        return Err(bad("no AI key configured; add one in Settings"));
    }
    {
        let mut t = state.translating.lock().unwrap();
        if t.get(&id).is_some_and(|p| p.running) {
            return Err(bad("a translation of this meeting is already running"));
        }
        t.insert(id.clone(), TlProgress { lang: lang.clone(), running: true, ..Default::default() });
    }
    let st = state.clone();
    tokio::spawn(async move {
        let r = run(&st, &id, &lang).await;
        let mut t = st.translating.lock().unwrap();
        match r {
            Ok(()) => {
                t.remove(&id);
            }
            Err(e) => {
                tracing::warn!(meeting = %id, "translation failed: {e:#}");
                if let Some(p) = t.get_mut(&id) {
                    p.running = false;
                    p.error = format!("{e:#}");
                }
            }
        }
    });
    Ok(Json(json!({"ok": true})))
}

async fn run(state: &Shared, id: &str, lang: &str) -> anyhow::Result<()> {
    let client = state.llm_recording("translate", Some(id))?.ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
    let model = state.llm_settings().summary_model;
    let (all, summary) = {
        let db = state.db.lock().unwrap();
        (db.segments(id)?, db.latest_summary(id)?)
    };
    let (have, mins) = load(state, id, lang)?;
    let todo: Vec<_> = all.iter().filter(|s| !matches!(have.get(&s.line_no), Some((_, false)))).cloned().collect();
    let hashes: BTreeMap<i64, String> = all.iter().map(|s| (s.line_no, src_hash(&s.text_final))).collect();
    let stage = format!("translate:{lang}");
    let mut on_batch = |lines: &BTreeMap<i64, String>, done: usize, total: usize| -> anyhow::Result<()> {
        let db = state.db.lock().unwrap();
        for (n, t) in lines {
            db.conn.execute(
                "INSERT INTO web_translations(meeting_id,lang,line_no,text,src_hash) VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(meeting_id,lang,line_no) DO UPDATE SET text=excluded.text, src_hash=excluded.src_hash",
                params![id, lang, n, t, hashes.get(n).cloned().unwrap_or_default()],
            )?;
        }
        drop(db);
        if let Some(p) = state.translating.lock().unwrap().get_mut(id) {
            p.done = done;
            p.total = total + 1;
        }
        Ok(())
    };
    if let Some(p) = state.translating.lock().unwrap().get_mut(id) {
        p.total = todo.len() + 1;
    }
    let mut usage = mra_core::llm::Usage::default();
    if !todo.is_empty() {
        usage += tr::translate_segments(&client, &model, lang, &all, &todo, &mut on_batch).await?;
    }
    if let Some((_, _, _, m)) = summary {
        if !matches!(mins, Some((_, false))) {
            let (t, u) = tr::translate_minutes(&client, &model, lang, &m).await?;
            usage += u;
            let h = src_hash(&serde_json::to_string(&m)?);
            state.db.lock().unwrap().conn.execute(
                "INSERT INTO web_translation_minutes(meeting_id,lang,minutes_json,src_hash,model,created_at) VALUES(?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(meeting_id,lang) DO UPDATE SET minutes_json=excluded.minutes_json, src_hash=excluded.src_hash,
                 model=excluded.model, created_at=excluded.created_at",
                params![id, lang, serde_json::to_string(&t)?, h, model, chrono::Utc::now().timestamp_millis()],
            )?;
        }
    }
    // Token usage goes with the meeting's other LLM calls (one row per run).
    let db = state.db.lock().unwrap();
    let idx: i64 = db
        .conn
        .query_row("SELECT COALESCE(MAX(chunk_index),-1)+1 FROM chunk_jobs WHERE meeting_id=?1 AND stage=?2", params![id, stage], |r| r.get(0))?;
    db.set_chunk(id, &stage, idx as usize, "done", None, None, usage.tokens_in, usage.tokens_out, usage.cost_usd)?;
    Ok(())
}

pub async fn get_one(State(state): State<Shared>, Path((id, lang)): Path<(String, String)>) -> R<Json<Value>> {
    let (lines, mins) = load(&state, &id, &lang)?;
    let lines: serde_json::Map<String, Value> =
        lines.into_iter().map(|(n, (t, stale))| (n.to_string(), json!({"text": t, "stale": stale}))).collect();
    Ok(Json(json!({"lang": lang, "lines": lines, "minutes": mins.as_ref().map(|m| &m.0), "minutes_stale": mins.map(|m| m.1)})))
}

pub async fn delete_one(State(state): State<Shared>, Path((id, lang)): Path<(String, String)>) -> R<Json<Value>> {
    if state.translating.lock().unwrap().get(&id).is_some_and(|p| p.running) {
        return Err(bad("a translation of this meeting is running"));
    }
    let db = state.db.lock().unwrap();
    db.conn.execute("DELETE FROM web_translations WHERE meeting_id=?1 AND lang=?2", params![id, lang])?;
    db.conn.execute("DELETE FROM web_translation_minutes WHERE meeting_id=?1 AND lang=?2", params![id, lang])?;
    drop(db);
    state.translating.lock().unwrap().remove(&id);
    Ok(Json(json!({"ok": true})))
}

/// Translation of `lang` for export: line -> text (fresh and stale) and minutes.
pub fn for_export(state: &Shared, id: &str, lang: &str) -> anyhow::Result<(BTreeMap<i64, String>, Option<Minutes>)> {
    let (lines, mins) = load(state, id, lang)?;
    Ok((lines.into_iter().map(|(n, (t, _))| (n, t)).collect(), mins.map(|m| m.0)))
}

/// Bytes of stored translations of a meeting.
pub fn size(conn: &rusqlite::Connection, id: &str) -> u64 {
    conn.query_row(
        "SELECT COALESCE((SELECT SUM(LENGTH(CAST(text AS BLOB))) FROM web_translations WHERE meeting_id=?1),0)
              + COALESCE((SELECT SUM(LENGTH(CAST(minutes_json AS BLOB))) FROM web_translation_minutes WHERE meeting_id=?1),0)",
        [id],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0) as u64
}
