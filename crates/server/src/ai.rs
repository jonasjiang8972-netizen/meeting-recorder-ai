//! AI processing module and usage (product PRD 5.9): HTTP API, background
//! runs, templates, prices and the usage page. The logic lives in mra_core::ai.

use crate::api::{bad, not_found, ApiError, R};
use crate::state::Shared;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use mra_core::ai::{self, Price, Template};
use mra_core::model::{ActionItem, CloudPolicy, MeetingStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A running or failed AI run of one meeting.
#[derive(Debug, Clone, Default, Serialize)]
pub struct AiProgress {
    pub sections: Vec<String>,
    pub done: usize,
    pub total: usize,
    pub running: bool,
    pub error: String,
}

const KEY_AUTO: &str = "web:ai_auto";
const KEY_CONFIRM: &str = "web:ai_confirm_over";

/// Whether the AI pass runs after transcription (default on).
pub fn auto_enabled(state: &Shared) -> bool {
    state.db.lock().unwrap().get_setting(KEY_AUTO).ok().flatten().as_deref() != Some("0")
}

/// Amount above which a manual run asks for confirmation, in `currency`.
pub fn confirm_amount(state: &Shared, currency: &str) -> f64 {
    confirm_over(state, currency)
}

fn confirm_over(state: &Shared, currency: &str) -> f64 {
    state
        .db
        .lock()
        .unwrap()
        .get_setting(KEY_CONFIRM)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<BTreeMap<String, f64>>(&s).ok())
        .and_then(|m| m.get(currency).copied())
        .unwrap_or_else(|| ai::default_confirm_over(currency))
}

fn summary_model(state: &Shared) -> String {
    state.llm_settings().summary_model
}

fn presets(state: &Shared) -> std::collections::HashMap<String, (f64, f64)> {
    let s = state.llm_settings();
    crate::state::provider_config(&state.cfg.region, &s).caps.prices
}

fn current_price(state: &Shared) -> anyhow::Result<Option<Price>> {
    let model = summary_model(state);
    let presets = presets(state);
    let db = state.db.lock().unwrap();
    ai::price_for(&db, &model, &presets)
}

fn conflict(need: &str, msg: &str, extra: Value) -> Response {
    let mut v = json!({"error": msg, "need": need});
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
        o.extend(e);
    }
    (StatusCode::CONFLICT, Json(v)).into_response()
}

// ---------------------------------------------------------------- meeting AI

pub async fn get(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
    let hash = ai::transcript_hash(&db.segments(&id)?);
    let mut sections = serde_json::Map::new();
    for s in ai::sections(&db, &id)? {
        let stale = s.src_hash != hash;
        sections.insert(
            s.section.clone(),
            json!({"data": s.data, "stale": stale, "edited": s.edited, "model": s.model,
                   "created_at": s.created_at, "template_id": s.template_id}),
        );
    }
    let templates = ai::all_templates(&db)?;
    let usage = ai::meeting_usage(&db, &id)?;
    drop(db);
    let extras = crate::insight::meeting_extras(&state, &id)?;
    let price = current_price(&state)?;
    let currency = price.as_ref().map(|p| p.currency.clone()).unwrap_or_else(|| "CNY".into());
    Ok(Json(json!({
        "template_id": m.template_id.clone().unwrap_or_else(|| ai::DEFAULT_TEMPLATE.into()),
        "templates": templates,
        "sections": sections,
        "progress": state.ai_running.lock().unwrap().get(&id).cloned(),
        "usage": usage,
        "local_only": m.cloud_policy == CloudPolicy::LocalOnly,
        "has_key": state.llm_settings().is_set(),
        "model": summary_model(&state),
        "price": price,
        "confirm_over": confirm_over(&state, &currency),
        "currency": currency,
        "extras": extras,
        "email_langs": mra_core::translate::TARGETS.iter().map(|t| json!({"code": t.0, "name": t.2})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct RunReq {
    template_id: String,
    sections: Vec<String>,
    #[serde(default)]
    tone: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    confirm: bool,
    #[serde(default)]
    overwrite_edited: bool,
}

struct Plan {
    template: Template,
    sections: Vec<String>,
    est: ai::Estimate,
    cost: Option<(f64, f64)>,
    currency: String,
    calibration: ai::Calibration,
}

fn plan(state: &Shared, id: &str, r: &RunReq) -> R<Plan> {
    let model = summary_model(state);
    let price = current_price(state)?;
    let db = state.db.lock().unwrap();
    let template = ai::template(&db, &r.template_id)?;
    let sections: Vec<String> = ai::SECTIONS.iter().filter(|s| r.sections.iter().any(|x| x == *s)).map(|s| s.to_string()).collect();
    if sections.is_empty() {
        return Err(bad("pick at least one section"));
    }
    let segs = db.segments(id)?;
    let existing = ai::stored_result(&db, id)?;
    let calibration = ai::calibration(&db, &model)?;
    let mut t = template.clone();
    if !r.tone.is_empty() {
        t.email_tone = r.tone.clone();
    }
    let est = ai::estimate(&segs, &t, &sections, state.ui_lang(), Some(&existing), calibration);
    let cost = price.as_ref().map(|p| (p.cost(est.input.0, est.output.0), p.cost(est.input.1, est.output.1)));
    let currency = price.map(|p| p.currency).unwrap_or_else(|| "CNY".into());
    Ok(Plan { template: t, sections, est, cost, currency, calibration })
}

fn plan_json(state: &Shared, p: &Plan) -> Value {
    let over = confirm_over(state, &p.currency);
    json!({
        "calls": p.est.calls, "input": [p.est.input.0, p.est.input.1], "output": [p.est.output.0, p.est.output.1],
        "cost": p.cost.map(|c| [c.0, c.1]), "currency": p.currency, "calibrated": p.est.calibrated,
        "samples": p.calibration.samples, "reads_transcript": p.est.reads_transcript,
        "confirm_over": over, "needs_confirm": p.cost.is_some_and(|c| c.1 > over),
        "model": summary_model(state),
    })
}

pub async fn estimate(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<RunReq>) -> R<Json<Value>> {
    state.db.lock().unwrap().get_meeting(&id)?.ok_or_else(not_found)?;
    let p = plan(&state, &id, &r)?;
    Ok(Json(plan_json(&state, &p)))
}

pub async fn run(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<RunReq>) -> Result<Response, ApiError> {
    {
        let db = state.db.lock().unwrap();
        let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
        if m.cloud_policy == CloudPolicy::LocalOnly {
            return Err(bad("this meeting is set to local only; AI processing would send its text to the AI model"));
        }
        if m.status != MeetingStatus::Done || db.segments(&id)?.is_empty() {
            return Err(bad("the meeting is not processed yet"));
        }
    }
    if state.is_busy(&id) {
        return Err(bad("the meeting is being processed"));
    }
    if !state.llm_settings().is_set() {
        return Err(bad("no AI key configured; add one in Settings"));
    }
    let p = plan(&state, &id, &r)?;
    if p.sections.iter().any(|s| s == "actions") && !r.overwrite_edited {
        let edited = ai::sections(&state.db.lock().unwrap(), &id)?.iter().any(|s| s.section == "actions" && s.edited);
        if edited {
            return Ok(conflict("overwrite", "the action items were edited by hand; regenerating replaces those edits", json!({})));
        }
    }
    let pj = plan_json(&state, &p);
    if pj["needs_confirm"].as_bool() == Some(true) && !r.confirm {
        return Ok(conflict("confirm", "the estimated cost is above the confirmation amount", json!({"estimate": pj})));
    }
    {
        let mut t = state.ai_running.lock().unwrap();
        if t.get(&id).is_some_and(|p| p.running) {
            return Err(bad("an AI run of this meeting is already running"));
        }
        t.insert(id.clone(), AiProgress { sections: p.sections.clone(), running: true, total: p.est.calls, ..Default::default() });
    }
    // Remember the meeting type for the next automatic run.
    {
        let db = state.db.lock().unwrap();
        if let Some(mut m) = db.get_meeting(&id)? {
            if m.template_id.as_deref() != Some(p.template.id.as_str()) {
                m.template_id = Some(p.template.id.clone());
                db.update_meeting(&m)?;
            }
        }
    }
    let st = state.clone();
    let lang = r.lang.clone();
    tokio::spawn(async move {
        let res = run_bg(&st, &id, p, &lang).await;
        let mut t = st.ai_running.lock().unwrap();
        match res {
            Ok(()) => {
                t.remove(&id);
            }
            Err(e) => {
                tracing::warn!(meeting = %id, "AI run failed: {e:#}");
                if let Some(p) = t.get_mut(&id) {
                    p.running = false;
                    p.error = format!("{e:#}");
                }
            }
        }
    });
    Ok(Json(json!({"ok": true})).into_response())
}

async fn run_bg(state: &Shared, id: &str, p: Plan, lang: &str) -> anyhow::Result<()> {
    let model = summary_model(state);
    let tsec: Vec<String> = p.sections.iter().filter(|s| ai::TRANSCRIPT_SECTIONS.contains(&s.as_str())).cloned().collect();
    if !tsec.is_empty() {
        let client = state.llm_recording(ai::FEATURE_GENERATE, Some(id))?.ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
        let opt = ai::GenOptions::new(&model, p.template.clone(), tsec, state.ui_lang());
        let st = state.clone();
        let idc = id.to_string();
        let mut cb = move |d: usize, _t: usize| {
            if let Some(x) = st.ai_running.lock().unwrap().get_mut(&idc) {
                x.done = d;
            }
        };
        let db = state.db.clone();
        ai::run_and_store(&db, &client, id, &opt, &mut cb).await?;
    }
    if p.sections.iter().any(|s| s == "email") {
        let client = state.llm_recording(ai::FEATURE_EMAIL, Some(id))?.ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
        let (r, title, date, hash) = {
            let db = state.db.lock().unwrap();
            let m = db.get_meeting(id)?.ok_or_else(|| anyhow::anyhow!("meeting not found"))?;
            let date = chrono::DateTime::from_timestamp_millis(m.started_at)
                .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            (ai::stored_result(&db, id)?, m.title, date, ai::transcript_hash(&db.segments(id)?))
        };
        if r == ai::AiResult::default() {
            anyhow::bail!("generate the minutes first; the email is written from them");
        }
        let lang_name = mra_core::translate::target_name(lang).unwrap_or("");
        let tone = p.template.email_tone.clone();
        let (e, _) = ai::draft_email(&client, &model, &p.template, &tone, lang_name, &title, &date, &r).await?;
        let data = json!({"subject": e.subject, "body": e.body, "tone": tone, "lang": lang});
        ai::save_section(&state.db.lock().unwrap(), id, "email", &p.template.id, &data, &model, &hash, false)?;
    }
    if let Some(x) = state.ai_running.lock().unwrap().get_mut(id) {
        x.done = x.total;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct ActionsReq {
    items: Vec<ActionItem>,
}

/// Hand edits to the action items (edit, tick done, add, remove).
pub async fn put_actions(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<ActionsReq>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    db.get_meeting(&id)?.ok_or_else(not_found)?;
    let cur = ai::sections(&db, &id)?.into_iter().find(|s| s.section == "actions");
    let (tid, model, hash) = match cur {
        Some(s) => (s.template_id, s.model, s.src_hash),
        None => (ai::DEFAULT_TEMPLATE.into(), String::new(), ai::transcript_hash(&db.segments(&id)?)),
    };
    let items: Vec<ActionItem> = r.items.into_iter().filter(|a| !a.task.trim().is_empty()).collect();
    ai::save_section(&db, &id, "actions", &tid, &serde_json::to_value(&items)?, &model, &hash, true)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn actions_csv(State(state): State<Shared>, Path(id): Path<String>) -> R<Response> {
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
    let r = ai::stored_result(&db, &id)?;
    let name = format!("{}_actions.csv", mra_core::export::archive_name(&m));
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, crate::api::attachment(&name)),
        ],
        ai::actions_csv(&r.action_items),
    )
        .into_response())
}

/// AI result of a meeting as Markdown (exports), when there is one.
pub fn markdown(db: &mra_core::db::Db, id: &str) -> anyhow::Result<Option<String>> {
    let secs = ai::sections(db, id)?;
    if secs.is_empty() {
        return Ok(None);
    }
    let r = ai::stored_result(db, id)?;
    let email = secs
        .iter()
        .find(|s| s.section == "email")
        .and_then(|s| serde_json::from_value::<ai::Email>(s.data.clone()).ok());
    Ok(Some(ai::result_markdown(&r, email.as_ref())))
}

/// Bytes of stored AI output of a meeting.
pub fn size(conn: &rusqlite::Connection, id: &str) -> u64 {
    conn.query_row(
        "SELECT COALESCE(SUM(LENGTH(CAST(json AS BLOB))),0) FROM ai_outputs WHERE meeting_id=?1",
        [id],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0) as u64
}

// ---------------------------------------------------------------- templates

pub async fn list_templates(State(state): State<Shared>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    Ok(Json(json!({"templates": ai::all_templates(&db)?, "sections": ai::SECTIONS, "max_instructions": ai::MAX_INSTRUCTIONS})))
}

pub async fn create_template(State(state): State<Shared>, Json(mut t): Json<Template>) -> R<Json<Value>> {
    t.id = format!("c_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    let t = ai::clean_template(t).map_err(|e| bad(e.to_string()))?;
    ai::save_template(&state.db.lock().unwrap(), &t)?;
    Ok(Json(json!({"ok": true, "template": t})))
}

pub async fn update_template(State(state): State<Shared>, Path(tid): Path<String>, Json(mut t): Json<Template>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    if !ai::custom_templates(&db)?.iter().any(|x| x.id == tid) {
        return Err(bad("only your own templates can be changed"));
    }
    t.id = tid;
    let t = ai::clean_template(t).map_err(|e| bad(e.to_string()))?;
    ai::save_template(&db, &t)?;
    Ok(Json(json!({"ok": true, "template": t})))
}

pub async fn delete_template(State(state): State<Shared>, Path(tid): Path<String>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    ai::delete_template(&db, &tid)?;
    // Meetings that used it fall back to the general template.
    db.conn.execute("UPDATE meetings SET template_id=NULL WHERE template_id=?1", [&tid])?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------- usage

#[derive(Deserialize)]
pub struct UsageQ {
    /// Minutes east of UTC (browser time zone), for days and months.
    #[serde(default)]
    tz: i64,
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
}

fn local_starts(tz: i64) -> (i64, i64, i64) {
    let off = chrono::FixedOffset::east_opt((tz * 60) as i32).unwrap_or(chrono::FixedOffset::east_opt(0).unwrap());
    let now = chrono::Utc::now().with_timezone(&off);
    let day = now.date_naive().and_hms_opt(0, 0, 0).unwrap().and_local_timezone(off).unwrap();
    let month = chrono::NaiveDate::from_ymd_opt(now.year(), now.month(), 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(off)
        .unwrap();
    let d30 = day - chrono::Duration::days(29);
    (day.timestamp_millis(), month.timestamp_millis(), d30.timestamp_millis())
}

use chrono::Datelike;

pub async fn usage(State(state): State<Shared>, Query(q): Query<UsageQ>) -> R<Json<Value>> {
    let (day, month, d30) = local_starts(q.tz);
    let from = q.from.unwrap_or(0);
    let to = q.to.unwrap_or(i64::MAX);
    let db = state.db.lock().unwrap();
    let total = |a: i64| -> anyhow::Result<Value> {
        Ok(serde_json::to_value(ai::usage_summary(&db, a, i64::MAX, "all", q.tz)?.pop().unwrap_or_default())?)
    };
    let mut meetings = ai::usage_summary(&db, from, to, "meeting", q.tz)?;
    meetings.sort_by(|a, b| {
        let c = |g: &ai::UsageGroup| g.cost.values().sum::<f64>();
        c(b).partial_cmp(&c(a)).unwrap_or(std::cmp::Ordering::Equal).then(b.tokens_in.cmp(&a.tokens_in))
    });
    meetings.truncate(20);
    Ok(Json(json!({
        "today": total(day)?,
        "month": total(month)?,
        "all": total(0)?,
        "days": ai::usage_summary(&db, d30, i64::MAX, "day", q.tz)?,
        "features": ai::usage_summary(&db, from, to, "feature", q.tz)?,
        "models": ai::usage_summary(&db, from, to, "model", q.tz)?,
        "meetings": meetings,
    })))
}

pub async fn usage_csv(State(state): State<Shared>, Query(q): Query<UsageQ>) -> R<Response> {
    let rows = {
        let db = state.db.lock().unwrap();
        ai::usage_rows(&db, q.from.unwrap_or(0), q.to.unwrap_or(i64::MAX))?
    };
    let off = chrono::FixedOffset::east_opt((q.tz * 60) as i32).unwrap_or(chrono::FixedOffset::east_opt(0).unwrap());
    let qt = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}time,meeting_id,feature,provider,model,tokens_in,tokens_out,cost,currency,ms\r\n");
    for r in rows {
        let t = chrono::DateTime::from_timestamp_millis(r.ts)
            .map(|d| d.with_timezone(&off).format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{:.6},{},{}\r\n",
            t,
            qt(r.meeting_id.as_deref().unwrap_or("")),
            qt(&r.feature),
            qt(&r.provider),
            qt(&r.model),
            r.tokens_in,
            r.tokens_out,
            r.cost,
            r.currency,
            r.ms
        ));
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, crate::api::attachment("ai-usage.csv")),
        ],
        out,
    )
        .into_response())
}

// ---------------------------------------------------------------- prices and settings

pub async fn get_prices(State(state): State<Shared>) -> R<Json<Value>> {
    let presets: BTreeMap<String, (f64, f64)> = presets(&state).into_iter().collect();
    let confirm: BTreeMap<String, f64> = ai::CURRENCIES.iter().map(|c| (c.to_string(), confirm_over(&state, c))).collect();
    let auto = auto_enabled(&state);
    let model = summary_model(&state);
    let db = state.db.lock().unwrap();
    Ok(Json(json!({
        "prices": ai::prices(&db)?,
        "presets": presets.into_iter().map(|(m, (i, o))| json!({"model": m, "input": i, "output": o, "currency": "USD"})).collect::<Vec<_>>(),
        "currencies": ai::CURRENCIES,
        "confirm_over": confirm,
        "auto": auto,
        "model": model,
    })))
}

#[derive(Deserialize)]
pub struct PricesReq {
    prices: BTreeMap<String, Price>,
    #[serde(default)]
    confirm_over: BTreeMap<String, f64>,
    auto: bool,
}

pub async fn put_prices(State(state): State<Shared>, Json(r): Json<PricesReq>) -> R<Json<Value>> {
    if r.confirm_over.values().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(bad("invalid confirmation amount"));
    }
    let db = state.db.lock().unwrap();
    ai::set_prices(&db, &r.prices).map_err(|e| bad(e.to_string()))?;
    db.set_setting(KEY_CONFIRM, &serde_json::to_string(&r.confirm_over)?)?;
    db.set_setting(KEY_AUTO, if r.auto { "1" } else { "0" })?;
    Ok(Json(json!({"ok": true})))
}
