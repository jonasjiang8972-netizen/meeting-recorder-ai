//! AI processing, second batch (product PRD 5.10): Q&A, cross-meeting
//! summaries and the glossary. Logic lives in mra_core::insight.

use crate::ai::AiProgress;
use crate::api::{attachment, bad, not_found, ApiError, R};
use crate::state::Shared;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use mra_core::ai;
use mra_core::dict::Term;
use mra_core::insight::{self as ins, CrossInput};
use mra_core::learn::{self, Learned};
use mra_core::model::{CloudPolicy, MeetingStatus};
use serde::Deserialize;
use serde_json::{json, Value};

pub const GLOSSARY_DOMAIN: &str = "web";

fn est_json(state: &Shared, e: &ai::Estimate) -> anyhow::Result<Value> {
    let model = state.llm_settings().summary_model;
    let presets = crate::state::provider_config(&state.cfg.region, &state.llm_settings()).caps.prices;
    let price = ai::price_for(&state.db.lock().unwrap(), &model, &presets)?;
    let cost = price.as_ref().map(|p| (p.cost(e.input.0, e.output.0), p.cost(e.input.1, e.output.1)));
    let currency = price.map(|p| p.currency).unwrap_or_else(|| "CNY".into());
    let over = crate::ai::confirm_amount(state, &currency);
    Ok(json!({
        "calls": e.calls, "input": [e.input.0, e.input.1], "output": [e.output.0, e.output.1],
        "cost": cost.map(|c| [c.0, c.1]), "currency": currency, "calibrated": e.calibrated,
        "reads_transcript": e.reads_transcript, "confirm_over": over,
        "needs_confirm": cost.is_some_and(|c| c.1 > over), "model": model,
    }))
}

fn conflict(msg: &str, est: Value) -> Response {
    (StatusCode::CONFLICT, Json(json!({"error": msg, "need": "confirm", "estimate": est}))).into_response()
}

fn calibration(state: &Shared) -> anyhow::Result<ai::Calibration> {
    let model = state.llm_settings().summary_model;
    ai::calibration(&state.db.lock().unwrap(), &model)
}

// ---------------------------------------------------------------- per-meeting extras

/// Talk statistics, glossary hits, Q&A history and the cost of one question.
pub fn meeting_extras(state: &Shared, id: &str) -> anyhow::Result<Value> {
    let ui = state.ui_lang();
    let (segs, terms, qa) = {
        let db = state.db.lock().unwrap();
        (db.segments(id)?, db.terms(GLOSSARY_DOMAIN)?, ins::qa_list(&db, id)?)
    };
    let cal = calibration(state)?;
    let e = ins::estimate_qa(&segs, "", ui, &qa, cal);
    Ok(json!({
        "talk": ins::talk_stats(&segs, ui),
        "glossary_hits": ins::glossary_hits(&segs, &terms),
        "qa": qa,
        "glossary_terms": terms.iter().map(|t| t.term.clone()).collect::<Vec<_>>(),
        "qa_estimate": est_json(state, &e)?,
    }))
}

#[derive(Deserialize)]
pub struct AskReq {
    question: String,
    #[serde(default)]
    confirm: bool,
}

pub async fn ask(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<AskReq>) -> Result<Response, ApiError> {
    let q = r.question.trim().chars().take(1000).collect::<String>();
    if q.is_empty() {
        return Err(bad("the question is empty"));
    }
    let (segs, history) = {
        let db = state.db.lock().unwrap();
        let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
        if m.cloud_policy == CloudPolicy::LocalOnly {
            return Err(bad("this meeting is set to local only; a question would send its text to the AI model"));
        }
        if m.status != MeetingStatus::Done {
            return Err(bad("the meeting is not processed yet"));
        }
        (db.segments(&id)?, ins::qa_list(&db, &id)?)
    };
    let ui = state.ui_lang();
    let e = ins::estimate_qa(&segs, &q, ui, &history, calibration(&state)?);
    let ej = est_json(&state, &e)?;
    if ej["needs_confirm"].as_bool() == Some(true) && !r.confirm {
        return Ok(conflict("the estimated cost is above the confirmation amount", ej));
    }
    let client = state.llm_recording(ins::FEATURE_QA, Some(&id))?.ok_or_else(|| bad("no AI key configured; add one in Settings"))?;
    let model = state.llm_settings().summary_model;
    let (a, _) = ins::ask(&client, &model, &segs, ui, &history, &q).await.map_err(|e| bad(format!("{e:#}")))?;
    let qid = ins::save_qa(&state.db.lock().unwrap(), &id, &q, &a, &model)?;
    Ok(Json(json!({"id": qid, "question": q, "answer": a, "model": model})).into_response())
}

#[derive(Deserialize)]
pub struct QaDelQ {
    id: Option<i64>,
}

pub async fn delete_qa(State(state): State<Shared>, Path(id): Path<String>, Query(q): Query<QaDelQ>) -> R<Json<Value>> {
    ins::delete_qa(&state.db.lock().unwrap(), &id, q.id)?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------- cross-meeting

#[derive(Deserialize, Default)]
pub struct CrossQ {
    #[serde(default)]
    tag: String,
    /// Comma-separated meeting ids.
    #[serde(default)]
    ids: String,
    #[serde(default)]
    confirm: bool,
}

struct Members {
    key: String,
    /// (id, title, started_at, has an AI result that may go to the provider)
    list: Vec<(String, String, i64, bool)>,
}

fn members(state: &Shared, q: &CrossQ) -> R<Members> {
    let db = state.db.lock().unwrap();
    let ids: Vec<String> = if !q.tag.trim().is_empty() {
        let mut st = db.conn.prepare("SELECT meeting_id,tags FROM web_meta")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut v = Vec::new();
        for row in rows {
            let (id, tags) = row?;
            let tags: Vec<String> = serde_json::from_str(&tags).unwrap_or_default();
            if tags.iter().any(|t| t == q.tag.trim()) {
                v.push(id);
            }
        }
        v
    } else {
        q.ids.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(200).collect()
    };
    if ids.is_empty() {
        return Err(bad("pick a tag or some meetings"));
    }
    let mut list = Vec::new();
    for id in &ids {
        if let Some(m) = db.get_meeting(id)? {
            // Local-only meetings never leave the server, not even as minutes.
            let has = m.cloud_policy != CloudPolicy::LocalOnly && !ai::sections(&db, id)?.is_empty();
            list.push((m.id, m.title, m.started_at, has));
        }
    }
    list.sort_by_key(|x| x.2);
    let key = if !q.tag.trim().is_empty() { format!("tag:{}", q.tag.trim()) } else { ins::ids_key(&ids) };
    Ok(Members { key, list })
}

fn date_of(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn inputs(state: &Shared, m: &Members) -> anyhow::Result<Vec<CrossInput>> {
    let db = state.db.lock().unwrap();
    let mut v = Vec::new();
    for (id, title, at, has) in &m.list {
        if !has {
            continue;
        }
        v.push(CrossInput {
            meeting_id: id.clone(),
            title: title.clone(),
            date: date_of(*at),
            lines: db.segments(id)?.iter().map(|s| s.line_no).collect(),
            result: ai::stored_result(&db, id)?,
        });
    }
    Ok(v)
}

fn with_ai(m: &Members) -> Vec<String> {
    m.list.iter().filter(|x| x.3).map(|x| x.0.clone()).collect()
}

pub async fn get_cross(State(state): State<Shared>, Query(q): Query<CrossQ>) -> R<Json<Value>> {
    let all_tags: Vec<String> = {
        let db = state.db.lock().unwrap();
        let mut st = db.conn.prepare("SELECT tags FROM web_meta")?;
        let mut set = std::collections::BTreeSet::new();
        for t in st.query_map([], |r| r.get::<_, String>(0))? {
            for x in serde_json::from_str::<Vec<String>>(&t?).unwrap_or_default() {
                set.insert(x);
            }
        }
        set.into_iter().collect()
    };
    if q.tag.trim().is_empty() && q.ids.trim().is_empty() {
        return Ok(Json(json!({"tags": all_tags})));
    }
    let m = members(&state, &q)?;
    let ids = with_ai(&m);
    let db = state.db.lock().unwrap();
    let stored = ins::load_cross(&db, &m.key)?;
    let hash = ins::members_hash(&db, &ids)?;
    drop(db);
    let stale = stored.as_ref().is_some_and(|s| s.member_hash != hash || s.members != ids);
    let est = ins::estimate_cross(&inputs(&state, &m)?, calibration(&state)?);
    Ok(Json(json!({
        "tags": all_tags,
        "key": m.key,
        "members": m.list.iter().map(|x| json!({"id": x.0, "title": x.1, "started_at": x.2, "has_ai": x.3})).collect::<Vec<_>>(),
        "stored": stored,
        "stale": stale,
        "progress": state.ai_running.lock().unwrap().get(&m.key).cloned(),
        "estimate": if ids.len() >= 2 { est_json(&state, &est)? } else { Value::Null },
    })))
}

pub async fn run_cross(State(state): State<Shared>, Json(q): Json<CrossQ>) -> Result<Response, ApiError> {
    let m = members(&state, &q)?;
    let inputs = inputs(&state, &m)?;
    if inputs.len() < 2 {
        return Err(bad("at least two of these meetings need AI results first"));
    }
    if !state.llm_settings().is_set() {
        return Err(bad("no AI key configured; add one in Settings"));
    }
    let ej = est_json(&state, &ins::estimate_cross(&inputs, calibration(&state)?))?;
    if ej["needs_confirm"].as_bool() == Some(true) && !q.confirm {
        return Ok(conflict("the estimated cost is above the confirmation amount", ej));
    }
    {
        let mut t = state.ai_running.lock().unwrap();
        if t.get(&m.key).is_some_and(|p| p.running) {
            return Err(bad("this summary is already running"));
        }
        t.insert(m.key.clone(), AiProgress { sections: vec!["cross".into()], running: true, total: 1, ..Default::default() });
    }
    let st = state.clone();
    let key = m.key.clone();
    let ids = with_ai(&m);
    tokio::spawn(async move {
        let res: anyhow::Result<()> = async {
            let client = st.llm_recording(ins::FEATURE_CROSS, None)?.ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
            let model = st.llm_settings().summary_model;
            let st2 = st.clone();
            let k2 = key.clone();
            let mut cb = move |d: usize, t: usize| {
                if let Some(x) = st2.ai_running.lock().unwrap().get_mut(&k2) {
                    x.done = d;
                    x.total = t;
                }
            };
            let (r, _) = ins::cross_summary(&client, &model, &inputs, &mut cb).await?;
            let db = st.db.lock().unwrap();
            let hash = ins::members_hash(&db, &ids)?;
            ins::save_cross(&db, &key, &ids, &hash, &r, &model)?;
            Ok(())
        }
        .await;
        let mut t = st.ai_running.lock().unwrap();
        match res {
            Ok(()) => {
                t.remove(&key);
            }
            Err(e) => {
                tracing::warn!(key = %key, "cross summary failed: {e:#}");
                if let Some(p) = t.get_mut(&key) {
                    p.running = false;
                    p.error = format!("{e:#}");
                }
            }
        }
    });
    Ok(Json(json!({"ok": true, "key": m.key})).into_response())
}

// ---------------------------------------------------------------- glossary

pub fn ensure_domain(db: &mra_core::db::Db) -> anyhow::Result<()> {
    if !db.domains()?.iter().any(|d| d.0 == GLOSSARY_DOMAIN) {
        db.upsert_domain(GLOSSARY_DOMAIN, "Web 词库", "Web 用語集", false)?;
    }
    Ok(())
}

pub async fn list_terms(State(state): State<Shared>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    // Learned terms link to the meeting they came from.
    Ok(Json(json!({"terms": db.terms(GLOSSARY_DOMAIN)?, "origins": learn::origins(&db, GLOSSARY_DOMAIN)?})))
}

#[derive(Deserialize)]
pub struct TermReq {
    term: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    from_meeting: String,
}

fn make_term(id: String, r: TermReq) -> R<Term> {
    let term = r.term.trim().chars().take(100).collect::<String>();
    if term.is_empty() {
        return Err(bad("the term is empty"));
    }
    Ok(Term {
        id,
        domain_id: GLOSSARY_DOMAIN.into(),
        term,
        aliases: r.aliases.into_iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).take(20).collect(),
        lang: String::new(),
        weight: 1.0,
        note: r.note.trim().chars().take(500).collect(),
        source: if r.from_meeting.is_empty() { "user".into() } else { "learned".into() },
        source_url: String::new(),
    })
}

pub async fn add_term(State(state): State<Shared>, Json(r): Json<TermReq>) -> R<Json<Value>> {
    let mut db = state.db.lock().unwrap();
    ensure_domain(&db)?;
    if db.terms(GLOSSARY_DOMAIN)?.iter().any(|t| t.term == r.term.trim()) {
        return Err(bad("this term is already in the glossary"));
    }
    let from = r.from_meeting.clone();
    let t = make_term(format!("web:{}", uuid::Uuid::new_v4().simple()), r)?;
    db.insert_terms(std::slice::from_ref(&t))?;
    if db.get_meeting(&from)?.is_some() {
        db.set_term_meeting(&t.id, &from)?;
    }
    Ok(Json(json!({"ok": true, "term": t})))
}

pub async fn update_term(State(state): State<Shared>, Path(tid): Path<String>, Json(r): Json<TermReq>) -> R<Json<Value>> {
    let mut db = state.db.lock().unwrap();
    let old = db.terms(GLOSSARY_DOMAIN)?.into_iter().find(|t| t.id == tid).ok_or_else(not_found)?;
    let origin = db.term_meeting(&tid)?;
    // Editing changes the words only, not where the term came from.
    let t = Term { source: old.source, source_url: old.source_url, lang: old.lang, weight: old.weight, ..make_term(tid, r)? };
    db.insert_terms(std::slice::from_ref(&t))?;
    if let Some((m, _)) = origin {
        db.set_term_meeting(&t.id, &m)?;
    }
    Ok(Json(json!({"ok": true, "term": t})))
}

#[derive(Deserialize)]
pub struct LearnReq {
    from: String,
    to: String,
}

/// Adds "from is misheard for to" and records the meeting; the answer undoes it.
pub async fn learn(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<LearnReq>) -> R<Json<Learned>> {
    let mut db = state.db.lock().unwrap();
    db.get_meeting(&id)?.ok_or_else(not_found)?;
    Ok(Json(learn::learn(&mut db, &id, GLOSSARY_DOMAIN, &r.from, &r.to, "web").map_err(|e| bad(e.to_string()))?))
}

pub async fn unlearn(State(state): State<Shared>, Json(l): Json<Learned>) -> R<Json<Value>> {
    learn::unlearn(&mut state.db.lock().unwrap(), GLOSSARY_DOMAIN, &l)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_term(State(state): State<Shared>, Path(tid): Path<String>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    if !tid.starts_with("web:") {
        return Err(bad("not a glossary term of this server"));
    }
    db.delete_term(&tid)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn import_terms(State(state): State<Shared>, body: String) -> R<Json<Value>> {
    let terms = mra_core::dict::import_terms(&body, GLOSSARY_DOMAIN, true).map_err(|e| bad(e.to_string()))?;
    let mut db = state.db.lock().unwrap();
    ensure_domain(&db)?;
    let have: std::collections::HashSet<String> = db.terms(GLOSSARY_DOMAIN)?.into_iter().map(|t| t.term).collect();
    let new: Vec<Term> = terms
        .into_iter()
        .filter(|t| !have.contains(&t.term))
        .map(|mut t| {
            t.id = format!("web:{}", uuid::Uuid::new_v4().simple());
            t
        })
        .collect();
    let n = db.insert_terms(&new)?;
    Ok(Json(json!({"ok": true, "added": n})))
}

pub async fn export_terms(State(state): State<Shared>) -> R<Response> {
    let terms = state.db.lock().unwrap().terms(GLOSSARY_DOMAIN)?;
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}term,aliases,lang,note,source_url\r\n");
    for t in terms {
        out.push_str(&format!("{},{},{},{},{}\r\n", q(&t.term), q(&t.aliases.join("|")), q(&t.lang), q(&t.note), q(&t.source_url)));
    }
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, attachment("glossary.csv"))], out)
        .into_response())
}

/// The glossary used by refine and local term marking (None when empty).
pub fn glossary(state: &Shared) -> Option<mra_core::dict::Glossary> {
    let terms = state.db.lock().unwrap().terms(GLOSSARY_DOMAIN).ok()?;
    (!terms.is_empty()).then(|| mra_core::dict::Glossary::new(terms))
}
