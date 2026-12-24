//! Desktop commands for the features shared with the web version (PRD 5.8–5.11):
//! AI processing and usage, Q&A, cross-meeting summaries, translation,
//! speakers, tags and storage. The logic lives in mra-core; these mirror the
//! web server's JSON so both UIs see the same shapes.

use crate::state::{AppState, Progress};
use chrono::Datelike;
use mra_core::ai::{self, Price, Template};
use mra_core::insight::{self as ins, CrossInput};
use mra_core::model::{ActionItem, CloudPolicy, MeetingStatus, UiLang};
use mra_core::store;
use mra_core::translate as tr;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

const KEY_AUTO: &str = "ai_auto";
const KEY_CONFIRM: &str = "ai_confirm_over";

/// Whether the AI pass runs after transcription (default on).
pub fn auto_enabled(state: &AppState) -> bool {
    state.setting(KEY_AUTO).as_deref() != Some("0")
}

fn confirm_over(state: &AppState, currency: &str) -> f64 {
    state
        .setting(KEY_CONFIRM)
        .and_then(|s| serde_json::from_str::<BTreeMap<String, f64>>(&s).ok())
        .and_then(|m| m.get(currency).copied())
        .unwrap_or_else(|| ai::default_confirm_over(currency))
}

fn current_price(state: &AppState) -> anyhow::Result<Option<Price>> {
    let model = state.summary_model();
    let presets = state.price_presets();
    ai::price_for(&state.db.lock().unwrap(), &model, &presets)
}

fn est_json(state: &AppState, e: &ai::Estimate, samples: Option<usize>) -> anyhow::Result<Value> {
    let price = current_price(state)?;
    let cost = price.as_ref().map(|p| (p.cost(e.input.0, e.output.0), p.cost(e.input.1, e.output.1)));
    let currency = price.map(|p| p.currency).unwrap_or_else(|| "CNY".into());
    let over = confirm_over(state, &currency);
    Ok(json!({
        "calls": e.calls, "input": [e.input.0, e.input.1], "output": [e.output.0, e.output.1],
        "cost": cost.map(|c| [c.0, c.1]), "currency": currency, "calibrated": e.calibrated,
        "samples": samples, "reads_transcript": e.reads_transcript, "confirm_over": over,
        "needs_confirm": cost.is_some_and(|c| c.1 > over), "model": state.summary_model(),
    }))
}

fn calibration(state: &AppState) -> anyhow::Result<ai::Calibration> {
    let model = state.summary_model();
    ai::calibration(&state.db.lock().unwrap(), &model)
}

/// A reply the UI must act on before the run starts (confirm cost, overwrite edits).
fn need(what: &str, msg: &str, estimate: Value) -> Value {
    json!({"ok": false, "need": what, "error": msg, "estimate": estimate})
}

/// Checks that a meeting may send text to the AI model.
fn cloud_ok(state: &AppState, id: &str, what: &str) -> CmdResult<()> {
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(id).map_err(err)?.ok_or("meeting not found")?;
    if m.cloud_policy == CloudPolicy::LocalOnly {
        return Err(format!("local_only: this meeting is set to local only; {what} would send its text to the AI model"));
    }
    if m.status != MeetingStatus::Done || db.segments(id).map_err(err)?.is_empty() {
        return Err("the meeting is not processed yet".into());
    }
    drop(db);
    if !state.has_llm() {
        return Err("no_key: no AI key configured; add one in Settings".into());
    }
    Ok(())
}

/// The glossary domain of a meeting (its own, else the default one).
fn domain_of(state: &AppState, id: &str) -> Option<String> {
    let m = state.db.lock().unwrap().get_meeting(id).ok().flatten()?;
    m.domain_id.or_else(|| state.setting("default_domain"))
}

// ---------------------------------------------------------------- meeting AI (PRD 5.9 / 5.10)

#[tauri::command(async)]
pub fn ai_get(state: State<AppState>, id: String) -> CmdResult<Value> {
    let ui = state.ui_lang();
    let (m, sections, templates, usage, segs, qa) = {
        let db = state.db.lock().unwrap();
        let m = db.get_meeting(&id).map_err(err)?.ok_or("meeting not found")?;
        let segs = db.segments(&id).map_err(err)?;
        let hash = ai::transcript_hash(&segs);
        let mut sections = serde_json::Map::new();
        for s in ai::sections(&db, &id).map_err(err)? {
            sections.insert(
                s.section.clone(),
                json!({"data": s.data, "stale": s.src_hash != hash, "edited": s.edited, "model": s.model,
                       "created_at": s.created_at, "template_id": s.template_id}),
            );
        }
        let templates = ai::all_templates(&db).map_err(err)?;
        let usage = ai::meeting_usage(&db, &id).map_err(err)?;
        let qa = ins::qa_list(&db, &id).map_err(err)?;
        (m, sections, templates, usage, segs, qa)
    };
    let domain = m.domain_id.clone().or_else(|| state.setting("default_domain"));
    let terms = domain.as_deref().map(|d| state.db.lock().unwrap().terms(d).unwrap_or_default()).unwrap_or_default();
    let cal = calibration(&state).map_err(err)?;
    let qa_est = ins::estimate_qa(&segs, "", ui, &qa, cal);
    let price = current_price(&state).map_err(err)?;
    let currency = price.as_ref().map(|p| p.currency.clone()).unwrap_or_else(|| "CNY".into());
    let tid = m.template_id.clone().filter(|t| templates.iter().any(|x| &x.id == t)).unwrap_or_else(|| ai::DEFAULT_TEMPLATE.into());
    Ok(json!({
        "template_id": tid,
        "templates": templates,
        "sections": sections,
        "progress": state.ai_running.lock().unwrap().get(&id).cloned(),
        "usage": usage,
        "local_only": m.cloud_policy == CloudPolicy::LocalOnly,
        "has_key": state.has_llm(),
        "model": state.summary_model(),
        "price": price,
        "confirm_over": confirm_over(&state, &currency),
        "currency": currency,
        "email_langs": tr::TARGETS.iter().map(|t| json!({"code": t.0, "name": t.2})).collect::<Vec<_>>(),
        "extras": {
            "talk": ins::talk_stats(&segs, ui),
            "glossary_hits": ins::glossary_hits(&segs, &terms),
            "glossary_terms": terms.iter().map(|t| t.term.clone()).collect::<Vec<_>>(),
            "domain_id": domain,
            "qa": qa,
            "qa_estimate": est_json(&state, &qa_est, None).map_err(err)?,
        },
    }))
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
    est: Value,
    calls: usize,
}

fn plan(state: &AppState, id: &str, r: &RunReq) -> CmdResult<Plan> {
    let model = state.summary_model();
    let db = state.db.lock().unwrap();
    let mut t = ai::template(&db, &r.template_id).map_err(err)?;
    let sections: Vec<String> = ai::SECTIONS.iter().filter(|s| r.sections.iter().any(|x| x == *s)).map(|s| s.to_string()).collect();
    if sections.is_empty() {
        return Err("pick at least one section".into());
    }
    let segs = db.segments(id).map_err(err)?;
    let existing = ai::stored_result(&db, id).map_err(err)?;
    let cal = ai::calibration(&db, &model).map_err(err)?;
    drop(db);
    if !r.tone.is_empty() {
        t.email_tone = r.tone.clone();
    }
    let e = ai::estimate(&segs, &t, &sections, state.ui_lang(), Some(&existing), cal.clone());
    let est = est_json(state, &e, Some(cal.samples)).map_err(err)?;
    Ok(Plan { template: t, sections, est, calls: e.calls })
}

#[tauri::command(async)]
pub fn ai_estimate(state: State<AppState>, id: String, req: RunReq) -> CmdResult<Value> {
    Ok(plan(&state, &id, &req)?.est)
}

#[tauri::command(async)]
pub fn ai_run(app: AppHandle, state: State<AppState>, id: String, req: RunReq) -> CmdResult<Value> {
    cloud_ok(&state, &id, "AI processing")?;
    if state.is_busy(&id) {
        return Err("the meeting is being processed".into());
    }
    let p = plan(&state, &id, &req)?;
    if p.sections.iter().any(|s| s == "actions") && !req.overwrite_edited {
        let edited = ai::sections(&state.db.lock().unwrap(), &id).map_err(err)?.iter().any(|s| s.section == "actions" && s.edited);
        if edited {
            return Ok(need("overwrite", "the action items were edited by hand; regenerating replaces those edits", Value::Null));
        }
    }
    if p.est["needs_confirm"].as_bool() == Some(true) && !req.confirm {
        return Ok(need("confirm", "the estimated cost is above the confirmation amount", p.est.clone()));
    }
    {
        // Checked again under the lock: commands run in parallel, and a double
        // click must not start (and bill) two runs.
        let mut t = state.ai_running.lock().unwrap();
        if t.get(&id).is_some_and(|x| x.running) {
            return Err("the meeting is being processed".into());
        }
        t.insert(id.clone(), Progress { what: p.sections.clone(), running: true, total: p.calls, ..Default::default() });
    }
    {
        // Remember the meeting type for the next automatic run.
        let db = state.db.lock().unwrap();
        if let Ok(Some(mut m)) = db.get_meeting(&id) {
            if m.template_id.as_deref() != Some(p.template.id.as_str()) {
                m.template_id = Some(p.template.id.clone());
                let _ = db.update_meeting(&m);
            }
        }
    }
    let lang = req.lang.clone();
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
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
    Ok(json!({"ok": true}))
}

async fn run_bg(state: &AppState, id: &str, p: Plan, lang: &str) -> anyhow::Result<()> {
    let model = state.summary_model();
    let tsec: Vec<String> = p.sections.iter().filter(|s| ai::TRANSCRIPT_SECTIONS.contains(&s.as_str())).cloned().collect();
    if !tsec.is_empty() {
        let client = state.llm_recording(ai::FEATURE_GENERATE, Some(id)).ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
        let opt = ai::GenOptions::new(&model, p.template.clone(), tsec, state.ui_lang());
        let idc = id.to_string();
        let mut cb = |d: usize, _t: usize| {
            if let Some(x) = state.ai_running.lock().unwrap().get_mut(&idc) {
                x.done = d;
            }
        };
        ai::run_and_store(&state.db, &client, id, &opt, &mut cb).await?;
    }
    if p.sections.iter().any(|s| s == "email") {
        let client = state.llm_recording(ai::FEATURE_EMAIL, Some(id)).ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
        let (r, title, date, hash) = {
            let db = state.db.lock().unwrap();
            let m = db.get_meeting(id)?.ok_or_else(|| anyhow::anyhow!("meeting not found"))?;
            (ai::stored_result(&db, id)?, m.title, date_of(m.started_at), ai::transcript_hash(&db.segments(id)?))
        };
        if r == ai::AiResult::default() {
            anyhow::bail!("generate the minutes first; the email is written from them");
        }
        let lang_name = tr::target_name(lang).unwrap_or("");
        let tone = p.template.email_tone.clone();
        let (e, _) = ai::draft_email(&client, &model, &p.template, &tone, lang_name, &title, &date, &r).await?;
        let data = json!({"subject": e.subject, "body": e.body, "tone": tone, "lang": lang});
        ai::save_section(&state.db.lock().unwrap(), id, "email", &p.template.id, &data, &model, &hash, false)?;
    }
    Ok(())
}

fn date_of(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Hand edits to the action items (edit, tick done, add, remove).
#[tauri::command(async)]
pub fn ai_put_actions(state: State<AppState>, id: String, items: Vec<ActionItem>) -> CmdResult<()> {
    let db = state.db.lock().unwrap();
    let cur = ai::sections(&db, &id).map_err(err)?.into_iter().find(|s| s.section == "actions");
    let (tid, model, hash) = match cur {
        Some(s) => (s.template_id, s.model, s.src_hash),
        None => (ai::DEFAULT_TEMPLATE.into(), String::new(), ai::transcript_hash(&db.segments(&id).map_err(err)?)),
    };
    let items: Vec<ActionItem> = items.into_iter().filter(|a| !a.task.trim().is_empty()).collect();
    ai::save_section(&db, &id, "actions", &tid, &serde_json::to_value(&items).map_err(err)?, &model, &hash, true).map_err(err)?;
    Ok(())
}

/// Action items as CSV (task tools) or a Markdown checklist.
#[tauri::command(async)]
pub fn ai_actions_text(state: State<AppState>, id: String, format: String) -> CmdResult<String> {
    let r = ai::stored_result(&state.db.lock().unwrap(), &id).map_err(err)?;
    Ok(if format == "csv" { ai::actions_csv(&r.action_items) } else { ai::actions_markdown(&r.action_items) })
}

/// The AI result as Markdown (copy, exports), if there is one.
pub fn ai_markdown(db: &mra_core::db::Db, id: &str) -> anyhow::Result<Option<String>> {
    let secs = ai::sections(db, id)?;
    if secs.is_empty() {
        return Ok(None);
    }
    let r = ai::stored_result(db, id)?;
    let email = secs.iter().find(|s| s.section == "email").and_then(|s| serde_json::from_value::<ai::Email>(s.data.clone()).ok());
    Ok(Some(ai::result_markdown(&r, email.as_ref())))
}

#[tauri::command(async)]
pub fn ai_result_markdown(state: State<AppState>, id: String) -> CmdResult<Option<String>> {
    ai_markdown(&state.db.lock().unwrap(), &id).map_err(err)
}

// ---------------------------------------------------------------- templates

#[tauri::command(async)]
pub fn ai_templates(state: State<AppState>) -> CmdResult<Value> {
    let db = state.db.lock().unwrap();
    Ok(json!({"templates": ai::all_templates(&db).map_err(err)?, "sections": ai::SECTIONS, "max_instructions": ai::MAX_INSTRUCTIONS}))
}

#[tauri::command(async)]
pub fn ai_save_template(state: State<AppState>, mut template: Template) -> CmdResult<Template> {
    let db = state.db.lock().unwrap();
    if template.id.is_empty() {
        template.id = format!("c_{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    } else if !ai::custom_templates(&db).map_err(err)?.iter().any(|x| x.id == template.id) {
        return Err("only your own templates can be changed".into());
    }
    let t = ai::clean_template(template).map_err(err)?;
    ai::save_template(&db, &t).map_err(err)?;
    Ok(t)
}

#[tauri::command(async)]
pub fn ai_delete_template(state: State<AppState>, id: String) -> CmdResult<()> {
    let db = state.db.lock().unwrap();
    ai::delete_template(&db, &id).map_err(err)?;
    db.conn.execute("UPDATE meetings SET template_id=NULL WHERE template_id=?1", [&id]).map_err(err)?;
    Ok(())
}

// ---------------------------------------------------------------- usage (U2–U4)

fn local_starts() -> (i64, i64, i64) {
    let now = chrono::Local::now();
    let day = now.date_naive().and_hms_opt(0, 0, 0).unwrap().and_local_timezone(chrono::Local).earliest().unwrap_or(now);
    let month = chrono::NaiveDate::from_ymd_opt(now.year(), now.month(), 1)
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .and_then(|d| d.and_local_timezone(chrono::Local).earliest())
        .unwrap_or(now);
    let d30 = day - chrono::Duration::days(29);
    (day.timestamp_millis(), month.timestamp_millis(), d30.timestamp_millis())
}

fn tz_min() -> i64 {
    chrono::Local::now().offset().local_minus_utc() as i64 / 60
}

#[tauri::command(async)]
pub fn usage_overview(state: State<AppState>, from: Option<i64>, to: Option<i64>) -> CmdResult<Value> {
    let (day, month, d30) = local_starts();
    let tz = tz_min();
    let (from, to) = (from.unwrap_or(0), to.unwrap_or(i64::MAX));
    let db = state.db.lock().unwrap();
    let total = |a: i64| -> anyhow::Result<Value> {
        Ok(serde_json::to_value(ai::usage_summary(&db, a, i64::MAX, "all", tz)?.pop().unwrap_or_default())?)
    };
    let mut meetings = ai::usage_summary(&db, from, to, "meeting", tz).map_err(err)?;
    meetings.sort_by(|a, b| {
        let c = |g: &ai::UsageGroup| g.cost.values().sum::<f64>();
        c(b).partial_cmp(&c(a)).unwrap_or(std::cmp::Ordering::Equal).then(b.tokens_in.cmp(&a.tokens_in))
    });
    meetings.truncate(20);
    let titles: BTreeMap<String, String> =
        meetings.iter().filter_map(|g| db.get_meeting(&g.key).ok().flatten().map(|m| (g.key.clone(), m.title))).collect();
    Ok(json!({
        "today": total(day).map_err(err)?,
        "month": total(month).map_err(err)?,
        "all": total(0).map_err(err)?,
        "days": ai::usage_summary(&db, d30, i64::MAX, "day", tz).map_err(err)?,
        "features": ai::usage_summary(&db, from, to, "feature", tz).map_err(err)?,
        "models": ai::usage_summary(&db, from, to, "model", tz).map_err(err)?,
        "meetings": meetings,
        "titles": titles,
    }))
}

/// Writes the usage ledger as CSV (opens in Excel: BOM + CRLF).
#[tauri::command(async)]
pub fn usage_csv(state: State<AppState>, path: String, from: Option<i64>, to: Option<i64>) -> CmdResult<()> {
    let rows = ai::usage_rows(&state.db.lock().unwrap(), from.unwrap_or(0), to.unwrap_or(i64::MAX)).map_err(err)?;
    let qt = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}time,meeting_id,feature,provider,model,tokens_in,tokens_out,cost,currency,ms\r\n");
    for r in rows {
        let t = chrono::DateTime::from_timestamp_millis(r.ts)
            .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string())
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
    std::fs::write(path, out).map_err(err)
}

#[tauri::command(async)]
pub fn ai_prices(state: State<AppState>) -> CmdResult<Value> {
    let presets: BTreeMap<String, (f64, f64)> = state.price_presets().into_iter().collect();
    let confirm: BTreeMap<String, f64> = ai::CURRENCIES.iter().map(|c| (c.to_string(), confirm_over(&state, c))).collect();
    let auto = auto_enabled(&state);
    let model = state.summary_model();
    let db = state.db.lock().unwrap();
    Ok(json!({
        "prices": ai::prices(&db).map_err(err)?,
        "presets": presets.into_iter().map(|(m, (i, o))| json!({"model": m, "input": i, "output": o, "currency": "USD"})).collect::<Vec<_>>(),
        "currencies": ai::CURRENCIES,
        "confirm_over": confirm,
        "auto": auto,
        "model": model,
    }))
}

#[tauri::command(async)]
pub fn ai_set_prices(state: State<AppState>, prices: BTreeMap<String, Price>, confirm_over: BTreeMap<String, f64>, auto: bool) -> CmdResult<()> {
    if confirm_over.values().any(|v| !v.is_finite() || *v < 0.0) {
        return Err("invalid confirmation amount".into());
    }
    let db = state.db.lock().unwrap();
    ai::set_prices(&db, &prices).map_err(err)?;
    db.set_setting(KEY_CONFIRM, &serde_json::to_string(&confirm_over).map_err(err)?).map_err(err)?;
    db.set_setting(KEY_AUTO, if auto { "1" } else { "0" }).map_err(err)?;
    Ok(())
}

// ---------------------------------------------------------------- Q&A (B4)

#[tauri::command]
pub async fn qa_ask(state: State<'_, AppState>, id: String, question: String, confirm: bool) -> CmdResult<Value> {
    let q = question.trim().chars().take(1000).collect::<String>();
    if q.is_empty() {
        return Err("the question is empty".into());
    }
    cloud_ok(&state, &id, "a question")?;
    let (segs, history) = {
        let db = state.db.lock().unwrap();
        (db.segments(&id).map_err(err)?, ins::qa_list(&db, &id).map_err(err)?)
    };
    let ui = state.ui_lang();
    let e = ins::estimate_qa(&segs, &q, ui, &history, calibration(&state).map_err(err)?);
    let ej = est_json(&state, &e, None).map_err(err)?;
    if ej["needs_confirm"].as_bool() == Some(true) && !confirm {
        return Ok(need("confirm", "the estimated cost is above the confirmation amount", ej));
    }
    let client = state.llm_recording(ins::FEATURE_QA, Some(&id)).ok_or("no AI key configured")?;
    let model = state.summary_model();
    let (a, _) = ins::ask(&client, &model, &segs, ui, &history, &q).await.map_err(err)?;
    let qid = ins::save_qa(&state.db.lock().unwrap(), &id, &q, &a, &model).map_err(err)?;
    Ok(json!({"ok": true, "id": qid, "question": q, "answer": a, "model": model}))
}

#[tauri::command(async)]
pub fn qa_delete(state: State<AppState>, id: String, qa_id: Option<i64>) -> CmdResult<()> {
    ins::delete_qa(&state.db.lock().unwrap(), &id, qa_id).map_err(err)
}

/// Adds a keyword from the AI result to the meeting's glossary (B3).
#[tauri::command(async)]
pub fn glossary_add_from_meeting(state: State<AppState>, id: String, term: String) -> CmdResult<()> {
    let term = term.trim().chars().take(100).collect::<String>();
    if term.is_empty() {
        return Err("the term is empty".into());
    }
    let domain = domain_of(&state, &id).ok_or("pick a glossary for this meeting first")?;
    let mut db = state.db.lock().unwrap();
    if db.terms(&domain).map_err(err)?.iter().any(|t| t.term == term) {
        return Err("this term is already in the glossary".into());
    }
    let t = mra_core::dict::Term {
        id: format!("user:{}", uuid::Uuid::new_v4().simple()),
        domain_id: domain,
        term,
        aliases: vec![],
        lang: String::new(),
        weight: 1.0,
        note: String::new(),
        source: "learned".into(),
        source_url: String::new(),
    };
    db.insert_terms(std::slice::from_ref(&t)).map_err(err)?;
    Ok(())
}

// ---------------------------------------------------------------- cross-meeting (B5)

struct Members {
    key: String,
    /// (id, title, started_at, has AI result)
    list: Vec<(String, String, i64, bool)>,
}

fn members(state: &AppState, tag: &str, ids: &[String]) -> CmdResult<Members> {
    let db = state.db.lock().unwrap();
    let ids: Vec<String> = if !tag.trim().is_empty() {
        store::meetings_with_tag(&db, tag.trim()).map_err(err)?
    } else {
        ids.iter().take(200).cloned().collect()
    };
    if ids.is_empty() {
        return Err("pick a tag or some meetings".into());
    }
    let mut list = Vec::new();
    for id in &ids {
        if let Some(m) = db.get_meeting(id).map_err(err)? {
            let has = !ai::sections(&db, id).map_err(err)?.is_empty();
            list.push((m.id, m.title, m.started_at, has));
        }
    }
    list.sort_by_key(|x| x.2);
    let key = if !tag.trim().is_empty() { format!("tag:{}", tag.trim()) } else { ins::ids_key(&ids) };
    Ok(Members { key, list })
}

fn inputs(state: &AppState, m: &Members) -> anyhow::Result<Vec<CrossInput>> {
    let db = state.db.lock().unwrap();
    let mut v = Vec::new();
    for (id, title, at, has) in &m.list {
        // Local-only meetings never leave the computer, not even as minutes.
        let local = db.get_meeting(id)?.is_some_and(|m| m.cloud_policy == CloudPolicy::LocalOnly);
        if !has || local {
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

#[tauri::command(async)]
pub fn cross_get(state: State<AppState>, tag: String, ids: Vec<String>) -> CmdResult<Value> {
    let tags: Vec<String> = store::all_tags(&state.db.lock().unwrap()).map_err(err)?.into_iter().map(|t| t.0).collect();
    if tag.trim().is_empty() && ids.is_empty() {
        return Ok(json!({"tags": tags}));
    }
    let m = members(&state, &tag, &ids)?;
    let inp = inputs(&state, &m).map_err(err)?;
    let used: Vec<String> = inp.iter().map(|i| i.meeting_id.clone()).collect();
    let db = state.db.lock().unwrap();
    let stored = ins::load_cross(&db, &m.key).map_err(err)?;
    let hash = ins::members_hash(&db, &used).map_err(err)?;
    drop(db);
    let stale = stored.as_ref().is_some_and(|s| s.member_hash != hash || s.members != used);
    let est = ins::estimate_cross(&inp, calibration(&state).map_err(err)?);
    Ok(json!({
        "tags": tags,
        "key": m.key,
        "members": m.list.iter().map(|x| json!({"id": x.0, "title": x.1, "started_at": x.2, "has_ai": x.3,
                                                 "used": used.contains(&x.0)})).collect::<Vec<_>>(),
        "stored": stored,
        "stale": stale,
        "progress": state.ai_running.lock().unwrap().get(&m.key).cloned(),
        "estimate": if used.len() >= 2 { est_json(&state, &est, None).map_err(err)? } else { Value::Null },
        "has_key": state.has_llm(),
    }))
}

#[tauri::command(async)]
pub fn cross_run(app: AppHandle, state: State<AppState>, tag: String, ids: Vec<String>, confirm: bool) -> CmdResult<Value> {
    let m = members(&state, &tag, &ids)?;
    let inp = inputs(&state, &m).map_err(err)?;
    if inp.len() < 2 {
        return Err("at least two of these meetings need AI results first".into());
    }
    if !state.has_llm() {
        return Err("no_key: no AI key configured; add one in Settings".into());
    }
    let ej = est_json(&state, &ins::estimate_cross(&inp, calibration(&state).map_err(err)?), None).map_err(err)?;
    if ej["needs_confirm"].as_bool() == Some(true) && !confirm {
        return Ok(need("confirm", "the estimated cost is above the confirmation amount", ej));
    }
    {
        let mut t = state.ai_running.lock().unwrap();
        if t.get(&m.key).is_some_and(|p| p.running) {
            return Err("this summary is already running".into());
        }
        t.insert(m.key.clone(), Progress { what: vec!["cross".into()], running: true, total: 1, ..Default::default() });
    }
    let key = m.key.clone();
    let used: Vec<String> = inp.iter().map(|i| i.meeting_id.clone()).collect();
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let res: anyhow::Result<()> = async {
            let client = st.llm_recording(ins::FEATURE_CROSS, None).ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
            let model = st.summary_model();
            let k2 = key.clone();
            let mut cb = |d: usize, t: usize| {
                if let Some(x) = st.ai_running.lock().unwrap().get_mut(&k2) {
                    x.done = d;
                    x.total = t;
                }
            };
            let (r, _) = ins::cross_summary(&client, &model, &inp, &mut cb).await?;
            let db = st.db.lock().unwrap();
            let hash = ins::members_hash(&db, &used)?;
            ins::save_cross(&db, &key, &used, &hash, &r, &model)?;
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
    Ok(json!({"ok": true, "key": m.key}))
}

// ---------------------------------------------------------------- translation (PRD 5.8 T1–T5)

#[tauri::command(async)]
pub fn translation_overview(state: State<AppState>, id: String) -> CmdResult<Value> {
    let has_key = state.has_llm();
    let (m, languages) = {
        let db = state.db.lock().unwrap();
        (db.get_meeting(&id).map_err(err)?.ok_or("meeting not found")?, store::translation_summary(&db, &id).map_err(err)?)
    };
    Ok(json!({
        "languages": languages,
        "progress": state.translating.lock().unwrap().get(&id).cloned(),
        "targets": tr::TARGETS.iter().map(|t| json!({"code": t.0, "name": t.2})).collect::<Vec<_>>(),
        "local_only": m.cloud_policy == CloudPolicy::LocalOnly,
        "has_key": has_key,
    }))
}

#[tauri::command(async)]
pub fn translation_get(state: State<AppState>, id: String, lang: String) -> CmdResult<Value> {
    let t = store::translation(&state.db.lock().unwrap(), &id, &lang).map_err(err)?;
    let lines: serde_json::Map<String, Value> =
        t.lines.into_iter().map(|(n, (x, stale))| (n.to_string(), json!({"text": x, "stale": stale}))).collect();
    Ok(json!({"lang": lang, "lines": lines, "minutes": t.minutes.as_ref().map(|m| &m.0), "minutes_stale": t.minutes.map(|m| m.1)}))
}

#[tauri::command(async)]
pub fn translation_start(app: AppHandle, state: State<AppState>, id: String, lang: String) -> CmdResult<()> {
    if tr::target_name(&lang).is_none() {
        return Err("unsupported language".into());
    }
    cloud_ok(&state, &id, "translation")?;
    if state.processing.lock().unwrap().contains(&id) || state.ai_running.lock().unwrap().get(&id).is_some_and(|p| p.running) {
        return Err("the meeting is being processed".into());
    }
    {
        let mut t = state.translating.lock().unwrap();
        if t.get(&id).is_some_and(|p| p.running) {
            return Err("a translation of this meeting is already running".into());
        }
        t.insert(id.clone(), Progress { what: vec![lang.clone()], running: true, ..Default::default() });
    }
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let res: anyhow::Result<()> = async {
            let client = st.llm_recording("translate", Some(&id)).ok_or_else(|| anyhow::anyhow!("no AI key configured"))?;
            let model = st.summary_model();
            let idc = id.clone();
            let progress = |d: usize, t: usize| {
                if let Some(p) = st.translating.lock().unwrap().get_mut(&idc) {
                    p.done = d;
                    p.total = t;
                }
            };
            store::run_translation(&st.db, &client, &model, &id, &lang, &progress).await?;
            Ok(())
        }
        .await;
        let mut t = st.translating.lock().unwrap();
        match res {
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
    Ok(())
}

#[tauri::command(async)]
pub fn translation_delete(state: State<AppState>, id: String, lang: String) -> CmdResult<()> {
    if state.translating.lock().unwrap().get(&id).is_some_and(|p| p.running) {
        return Err("a translation of this meeting is running".into());
    }
    store::delete_translation(&state.db.lock().unwrap(), &id, &lang).map_err(err)?;
    state.translating.lock().unwrap().remove(&id);
    Ok(())
}

/// Exports the transcript with a translation: "only" the translation or "both" (T4).
#[tauri::command(async)]
pub fn export_translation(state: State<AppState>, id: String, lang: String, mode: String, path: String) -> CmdResult<()> {
    let ui = tr::export_lang(&lang, state.ui_lang());
    let (segs, lines) = {
        let db = state.db.lock().unwrap();
        (db.segments(&id).map_err(err)?, store::translation_for_export(&db, &id, &lang).map_err(err)?.0)
    };
    let mut out = String::new();
    for s in &segs {
        let who = s.speaker_id.clone().unwrap_or_else(|| s.track_kind.label(ui).to_string());
        let ts = mra_core::model::fmt_ts(s.start_ms);
        let t = lines.get(&s.line_no).cloned().unwrap_or_default();
        if mode == "only" {
            out.push_str(&format!("[{ts}] {who}: {t}\n"));
        } else {
            out.push_str(&format!("[{ts}] {who}: {}\n", s.text_final));
            if !t.is_empty() {
                out.push_str(&format!("        {t}\n"));
            }
        }
    }
    std::fs::write(path, out).map_err(err)
}

// ---------------------------------------------------------------- live captions (T6)

#[tauri::command(async)]
pub fn captions_get(state: State<AppState>, id: String) -> CmdResult<Value> {
    let (lang, caps) = store::captions(&state.db.lock().unwrap().conn, &id).map_err(err)?;
    Ok(json!({"lang": lang, "captions": caps}))
}

#[tauri::command(async)]
pub fn captions_export(state: State<AppState>, id: String, path: String) -> CmdResult<()> {
    let (_, caps) = store::captions(&state.db.lock().unwrap().conn, &id).map_err(err)?;
    std::fs::write(path, store::captions_txt(&caps)).map_err(err)
}

// ---------------------------------------------------------------- speakers (D1)

#[tauri::command(async)]
pub fn speakers_get(state: State<AppState>, id: String) -> CmdResult<Vec<store::Speaker>> {
    store::speakers(&state.db.lock().unwrap(), &id).map_err(err)
}

#[tauri::command(async)]
pub fn speaker_rename(state: State<AppState>, id: String, old: String, new: String) -> CmdResult<()> {
    let db = state.db.lock().unwrap();
    // Speakers without a diarization row (e.g. "我") are renamed in the transcript only.
    if let Some(s) = store::speakers(&db, &id).map_err(err)?.into_iter().find(|s| s.name == old) {
        store::rename_speaker(&db, &id, &old, &new).map_err(err)?;
        // Named by hand now; the stored voice itself is not touched.
        mra_core::voiceprint::clear_match(&db, &id, &s.track, s.idx).map_err(err)
    } else {
        db.conn
            .execute("UPDATE segments SET speaker_id=?3 WHERE meeting_id=?1 AND speaker_id=?2", rusqlite::params![id, old, new.trim()])
            .map(|_| ())
            .map_err(err)
    }
}

/// Merges two speakers that are one person (F-15); talk time follows.
#[tauri::command(async)]
pub fn speaker_merge(state: State<AppState>, id: String, from: String, into: String) -> CmdResult<()> {
    let ui = state.ui_lang();
    {
        let db = state.db.lock().unwrap();
        store::merge_speakers(&db, &id, &from, &into).map_err(err)?;
        let key = format!("analysis:{id}");
        let old = db.get_setting(&key).map_err(err)?.and_then(|s| serde_json::from_str::<mra_core::analyzer::Analysis>(&s).ok());
        if let Some(mut a) = old {
            a.talk_time = mra_core::analyzer::analyze(&db.segments(&id).map_err(err)?, None, ui).talk_time;
            db.set_setting(&key, &serde_json::to_string(&a).map_err(err)?).map_err(err)?;
        }
    }
    crate::commands::write_archive(&state, &id);
    Ok(())
}

#[tauri::command(async)]
pub fn speaker_set_gender(state: State<AppState>, id: String, name: String, gender: String) -> CmdResult<()> {
    store::set_speaker_gender(&state.db.lock().unwrap(), &id, &name, &gender).map_err(err)
}

// ---------------------------------------------------------------- tags and storage (D6)

#[tauri::command(async)]
pub fn tags_all(state: State<AppState>) -> CmdResult<Vec<(String, usize)>> {
    store::all_tags(&state.db.lock().unwrap()).map_err(err)
}

#[tauri::command(async)]
pub fn tags_set(state: State<AppState>, id: String, tags: Vec<String>) -> CmdResult<Vec<String>> {
    store::set_tags(&state.db.lock().unwrap(), &id, &tags).map_err(err)
}

/// Tags of many meetings at once (meeting list).
#[tauri::command(async)]
pub fn tags_of_many(state: State<AppState>, ids: Vec<String>) -> BTreeMap<String, Vec<String>> {
    let db = state.db.lock().unwrap();
    ids.into_iter().map(|id| (store::tags_of(&db, &id), id)).map(|(t, id)| (id, t)).collect()
}

fn storage_of(state: &AppState, id: &str, ui: UiLang) -> anyhow::Result<Value> {
    let db = state.db.lock().unwrap();
    let s = mra_core::storage::meeting_storage(&db, id, ui, false)?;
    let extra = store::translations_size(&db, id) + store::captions_size(&db.conn, id);
    let folder = db.get_meeting(id)?.map(|m| m.folder).unwrap_or_default();
    drop(db);
    let files = mra_core::storage::dir_size(std::path::Path::new(&folder));
    Ok(json!({"detail": s, "translations": extra, "folder_bytes": files}))
}

#[tauri::command(async)]
pub fn storage_meeting(state: State<AppState>, id: String) -> CmdResult<Value> {
    storage_of(&state, &id, state.ui_lang()).map_err(err)
}

/// Disk use of all meetings, the database and the models.
#[tauri::command(async)]
pub fn storage_overview(state: State<AppState>) -> CmdResult<Value> {
    let ids: Vec<(String, String)> =
        state.db.lock().unwrap().list_meetings(10_000, 0).map_err(err)?.into_iter().map(|m| (m.id, m.folder)).collect();
    let mut per: Vec<Value> = Vec::new();
    let mut total = 0u64;
    for (id, folder) in ids {
        let b = mra_core::storage::dir_size(std::path::Path::new(&folder));
        total += b;
        per.push(json!({"id": id, "bytes": b}));
    }
    Ok(json!({
        "meetings": per,
        "meetings_total": total,
        "database": mra_core::storage::sqlite_size(&state.data_dir.join("meetings.db")),
        "models": mra_core::storage::dir_size(&state.data_dir.join("models")),
        "data_dir": state.data_dir.to_string_lossy(),
    }))
}

/// Deletes a meeting's audio but keeps transcript, minutes and AI results.
#[tauri::command(async)]
pub fn delete_audio(state: State<AppState>, id: String) -> CmdResult<u64> {
    if state.recorder.lock().unwrap().as_ref().is_some_and(|r| r.meeting_id == id) {
        return Err("the meeting is being recorded".into());
    }
    let tracks = state.db.lock().unwrap().tracks(&id).map_err(err)?;
    let mut freed = 0;
    for (_, path, _) in tracks {
        let p = std::path::Path::new(&path);
        freed += mra_core::storage::file_size(p);
        let _ = std::fs::remove_file(p);
    }
    Ok(freed)
}

/// Writes a ZIP with each meeting's transcript, minutes and AI result (D6).
#[tauri::command(async)]
pub fn export_zip(state: State<AppState>, ids: Vec<String>, path: String, lang: Option<String>) -> CmdResult<usize> {
    use std::io::Write;
    let ui = state.ui_lang();
    let f = std::fs::File::create(&path).map_err(err)?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut names = std::collections::HashSet::new();
    let mut n = 0;
    for id in &ids {
        let (m, segs, minutes, ai_md, translated) = {
            let db = state.db.lock().unwrap();
            let Some(m) = db.get_meeting(id).map_err(err)? else { continue };
            let translated = match lang.as_deref().filter(|l| !l.is_empty()) {
                Some(l) => Some((l, store::translation_for_export(&db, id, l).map_err(err)?.0)),
                None => None,
            };
            (m, db.segments(id).map_err(err)?, db.latest_summary(id).map_err(err)?, ai_markdown(&db, id).map_err(err)?, translated)
        };
        let mut base = mra_core::export::archive_name(&m);
        while !names.insert(base.clone()) {
            base.push('_');
        }
        z.start_file(format!("{base}/transcript.txt"), opt).map_err(err)?;
        z.write_all(mra_core::export::transcript_text(&segs, ui).as_bytes()).map_err(err)?;
        if let Some((_, _, _, mins)) = minutes {
            if let Ok(md) = mra_core::export::minutes_markdown(&m, &mins, ui) {
                z.start_file(format!("{base}/minutes.md"), opt).map_err(err)?;
                z.write_all(md.as_bytes()).map_err(err)?;
            }
        }
        if let Some(md) = ai_md {
            z.start_file(format!("{base}/ai.md"), opt).map_err(err)?;
            z.write_all(md.as_bytes()).map_err(err)?;
        }
        if let Some((l, lines)) = translated {
            if !lines.is_empty() {
                let mut s = String::new();
                for seg in &segs {
                    s.push_str(&format!("[{}] {}\n", mra_core::model::fmt_ts(seg.start_ms), seg.text_final));
                    if let Some(t) = lines.get(&seg.line_no) {
                        s.push_str(&format!("        {t}\n"));
                    }
                }
                z.start_file(format!("{base}/transcript.{l}.txt"), opt).map_err(err)?;
                z.write_all(s.as_bytes()).map_err(err)?;
            }
        }
        n += 1;
    }
    z.finish().map_err(err)?;
    Ok(n)
}

// ---------------------------------------------------------------- speaker models (D1)

#[tauri::command(async)]
pub fn speakers_pack(state: State<AppState>) -> Value {
    json!({
        "installed": crate::speakers::installed(&state.data_dir.join("models")),
        "size_mb": crate::speakers::SIZE_MB,
        "enabled": state.setting("diarization").as_deref() != Some("0"),
        "room_mode": state.setting("room_mode").as_deref() == Some("1"),
        "gender_labels": state.setting("gender_labels").as_deref() != Some("0"),
    })
}

#[tauri::command]
pub async fn speakers_pack_install(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    use tauri::Emitter;
    let app2 = app.clone();
    let progress: crate::models::ProgressFn = std::sync::Arc::new(move |p| {
        let _ = app2.emit("download", p);
    });
    let res = crate::speakers::install(&state.data_dir.join("models"), progress).await;
    if let Err(e) = &res {
        let _ = app.emit(
            "download",
            crate::models::DownloadProgress {
                pack: crate::speakers::PACK_ID.into(),
                file: String::new(),
                done: 0,
                total: 0,
                stage: "error",
                message: Some(err(e)),
            },
        );
    }
    res.map_err(err)
}

#[tauri::command(async)]
pub fn speakers_pack_remove(state: State<AppState>) -> CmdResult<()> {
    crate::speakers::remove(&state.data_dir.join("models")).map_err(err)
}

/// Writes text the UI built (CSV, Markdown) to a path the person picked in a save dialog.
#[tauri::command(async)]
pub fn save_text(path: String, text: String) -> CmdResult<()> {
    std::fs::write(path, text).map_err(err)
}

/// Languages a meeting can be translated into (for the live-caption option before recording).
#[tauri::command]
pub fn translation_targets() -> Value {
    json!(tr::TARGETS.iter().map(|t| json!({"code": t.0, "name": t.2})).collect::<Vec<_>>())
}
