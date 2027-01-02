//! HTTP API and static web UI.

use crate::asr::CloudAsrConfig;
use crate::state::{mask_key, provider_config, LlmSettings, Shared};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use mra_core::export;
use mra_core::model::*;
use mra_core::store;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

pub struct ApiError(StatusCode, String);

impl ApiError {
    pub fn message(&self) -> String {
        self.1.clone()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl<E: std::fmt::Display> From<E> for ApiError {
    fn from(e: E) -> Self {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

pub fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}
pub fn not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "not found".into())
}

pub type R<T> = Result<T, ApiError>;

/// Content-Disposition for a download with a UTF-8 file name.
pub fn attachment(fname: &str) -> String {
    let enc: String = fname
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    let ext = fname.rsplit('.').next().unwrap_or("bin");
    format!("attachment; filename=\"download.{ext}\"; filename*=UTF-8''{enc}")
}

const INDEX_HTML: &str = include_str!("../web/index.html");
const APP_JS: &str = include_str!("../web/app.js");
const SELFCHECK_JS: &str = include_str!("../web/selfcheck.js");
const V1_JS: &str = include_str!("../web/v1.js");
const STYLE_CSS: &str = include_str!("../web/style.css");

pub fn router(state: Shared) -> Router {
    let upload_limit = state.cfg.max_upload_mb * 1024 * 1024;
    let api = Router::new()
        .route("/api/meetings", get(list_meetings).post(create_meeting).layer(DefaultBodyLimit::max(upload_limit)))
        .route("/api/meetings/{id}", get(get_meeting).patch(patch_meeting).delete(delete_meeting))
        .route("/api/meetings/{id}/speakers", put(rename_speaker))
        .route("/api/meetings/{id}/speakers/merge", post(merge_speakers))
        .route("/api/meetings/{id}/speakers/remember", post(crate::voices::remember))
        .route("/api/voices", get(crate::voices::list).put(crate::voices::switch).delete(crate::voices::delete_all))
        .route("/api/voices/{vid}", axum::routing::delete(crate::voices::delete_one))
        .route("/api/push/targets", get(crate::push::targets))
        .route("/api/push/targets/{channel}", put(crate::push::put_target).delete(crate::push::delete_target))
        .route("/api/push/{log}/retry", post(crate::push::retry))
        .route("/api/meetings/{id}/push", get(crate::push::preview).post(crate::push::send))
        .route("/api/meetings/{id}/push/history", get(crate::push::history))
        .route("/api/meetings/{id}/learn", post(crate::insight::learn))
        .route("/api/glossary/unlearn", post(crate::insight::unlearn))
        .route("/api/storage/auto-cleanup", get(crate::manage::auto_cleanup_preview).put(crate::manage::set_auto_cleanup))
        .route("/api/storage/cleanup-log", get(crate::manage::cleanup_log))
        .route("/api/meetings/{id}/reprocess", post(reprocess))
        .route("/api/meetings/{id}/undo-ai", post(undo_ai))
        .route("/api/meetings/{id}/export/{fmt}", get(export_meeting))
        .route("/api/meetings/{id}/translate", post(crate::translate::start))
        .route("/api/meetings/{id}/live-captions", get(crate::live::get))
        .route("/api/meetings/{id}/ai", get(crate::ai::get))
        .route("/api/meetings/{id}/ai/estimate", post(crate::ai::estimate))
        .route("/api/meetings/{id}/ai/run", post(crate::ai::run))
        .route("/api/meetings/{id}/ai/actions", put(crate::ai::put_actions))
        .route("/api/meetings/{id}/ai/actions.csv", get(crate::ai::actions_csv))
        .route("/api/ai/templates", get(crate::ai::list_templates).post(crate::ai::create_template))
        .route("/api/ai/templates/{tid}", put(crate::ai::update_template).delete(crate::ai::delete_template))
        .route("/api/meetings/{id}/ai/ask", post(crate::insight::ask))
        .route("/api/meetings/{id}/ai/qa", axum::routing::delete(crate::insight::delete_qa))
        .route("/api/cross", get(crate::insight::get_cross))
        .route("/api/cross/run", post(crate::insight::run_cross))
        .route("/api/glossary", get(crate::insight::list_terms).post(crate::insight::add_term))
        .route("/api/glossary/{tid}", put(crate::insight::update_term).delete(crate::insight::delete_term))
        .route("/api/glossary.csv", get(crate::insight::export_terms).post(crate::insight::import_terms))
        .route("/api/usage", get(crate::ai::usage))
        .route("/api/usage.csv", get(crate::ai::usage_csv))
        .route("/api/settings/ai", get(crate::ai::get_prices).put(crate::ai::put_prices))
        .route("/api/live", get(crate::live::ws))
        .route("/api/meetings/{id}/translation/{lang}", get(crate::translate::get_one).delete(crate::translate::delete_one))
        .route("/api/meetings/{id}/audio/{kind}", get(crate::manage::audio))
        .route("/api/meetings/{id}/audio", axum::routing::delete(crate::manage::delete_audio_one))
        .route("/api/meetings/{id}/segments/{seg}", put(crate::manage::edit_segment))
        .route("/api/meetings/{id}/retranscribe", post(crate::manage::retranscribe_one))
        .route("/api/batch", post(crate::manage::batch))
        .route("/api/export.zip", get(crate::manage::export_zip))
        .route("/api/storage", get(crate::manage::storage_overview))
        .route("/api/storage/cleanup", post(crate::manage::cleanup))
        .route("/api/prefs", put(crate::manage::put_prefs))
        .route("/api/search", get(search))
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/settings/test-llm", post(test_llm))
        .route("/api/logout", post(logout))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_login));
    Router::new()
        .route("/", get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], INDEX_HTML) }))
        .route("/app.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], APP_JS) }))
        .route("/selfcheck.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], SELFCHECK_JS) }))
        .route("/v1.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], V1_JS) }))
        .route("/style.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLE_CSS) }))
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/me", get(me))
        .route("/api/login", post(login))
        .merge(api)
        .with_state(state)
}

// ---------------- auth ----------------

fn hash(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

fn session_cookie(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|c| {
        let c = c.trim();
        c.strip_prefix("mra_session=").map(String::from)
    })
}

fn logged_in(state: &Shared, h: &HeaderMap) -> bool {
    if state.cfg.password.is_empty() {
        return true;
    }
    let Some(tok) = session_cookie(h) else { return false };
    let db = state.db.lock().unwrap();
    db.conn
        .query_row("SELECT 1 FROM web_sessions WHERE token_hash=?1", [hash(&tok)], |_| Ok(()))
        .is_ok()
}

async fn require_login(State(state): State<Shared>, req: Request, next: Next) -> Response {
    if logged_in(&state, req.headers()) {
        next.run(req).await
    } else {
        ApiError(StatusCode::UNAUTHORIZED, "login required".into()).into_response()
    }
}

/// Constant-time comparison of the password hashes.
fn same(a: &str, b: &str) -> bool {
    let (x, y) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    x.iter().zip(y.iter()).fold(0u8, |acc, (p, q)| acc | (p ^ q)) == 0
}

#[derive(Deserialize)]
struct LoginReq {
    password: String,
}

async fn login(State(state): State<Shared>, headers: HeaderMap, Json(r): Json<LoginReq>) -> R<Response> {
    if state.cfg.password.is_empty() {
        return Ok(Json(json!({"ok": true})).into_response());
    }
    if !same(&r.password, &state.cfg.password) {
        // Slows down guessing.
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        return Err(ApiError(StatusCode::UNAUTHORIZED, "wrong password".into()));
    }
    let tok: String = {
        use rand::RngCore;
        let mut b = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut b);
        hex::encode(b)
    };
    state.db.lock().unwrap().conn.execute(
        "INSERT INTO web_sessions(token_hash,created_at) VALUES(?1,?2)",
        params![hash(&tok), chrono::Utc::now().timestamp()],
    )?;
    let secure = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https");
    let cookie = format!(
        "mra_session={tok}; Path=/; HttpOnly; SameSite=Strict; Max-Age=2592000{}",
        if secure { "; Secure" } else { "" }
    );
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({"ok": true}))).into_response())
}

async fn logout(State(state): State<Shared>, headers: HeaderMap) -> R<Response> {
    if let Some(t) = session_cookie(&headers) {
        state.db.lock().unwrap().conn.execute("DELETE FROM web_sessions WHERE token_hash=?1", [hash(&t)])?;
    }
    Ok(([(header::SET_COOKIE, "mra_session=; Path=/; Max-Age=0")], Json(json!({"ok": true}))).into_response())
}

async fn me(State(state): State<Shared>, headers: HeaderMap) -> Json<Value> {
    #[cfg(feature = "local-asr")]
    let packs = crate::asr::local::installed_packs(&state.cfg.models_dir);
    #[cfg(not(feature = "local-asr"))]
    let packs: Vec<String> = vec![];
    let diar = cfg!(feature = "local-asr")
        && state.cfg.diarization
        && state.cfg.models_dir.join(crate::diarize::EMBEDDING_FILE).is_file();
    Json(json!({
        "auth_required": !state.cfg.password.is_empty(),
        "logged_in": logged_in(&state, &headers),
        "profile": state.profile_name(),
        "asr": state.asr_name(),
        "diarization": diar,
        "packs": packs,
        "ui_lang": state.cfg.ui_lang,
        "max_minutes": state.cfg.max_minutes,
        "max_upload_mb": state.cfg.max_upload_mb,
        "version": env!("CARGO_PKG_VERSION"),
        "threads": state.cfg.threads, "keep_models": state.cfg.keep_models, "system": crate::sysinfo::info(),
    }))
}

// ---------------- meetings ----------------

async fn list_meetings(State(state): State<Shared>) -> R<Json<Value>> {
    let ui = state.ui_lang();
    let db = state.db.lock().unwrap();
    let ms = db.list_meetings(100_000, 0)?;
    let prog = state.progress.lock().unwrap().clone();
    let mut meta: std::collections::HashMap<String, (String, String, String)> = std::collections::HashMap::new();
    {
        let mut st = db.conn.prepare("SELECT meeting_id,language,tags,error FROM web_meta")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))? {
            let (k, v) = r?;
            meta.insert(k, v);
        }
    }
    let mut counts: std::collections::HashMap<String, (i64, i64)> = std::collections::HashMap::new();
    {
        let mut st = db.conn.prepare(
            "SELECT meeting_id, COUNT(*), COUNT(DISTINCT speaker_id) FROM segments GROUP BY meeting_id",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))? {
            let (k, v) = r?;
            counts.insert(k, v);
        }
    }
    let mut out = Vec::with_capacity(ms.len());
    for m in ms {
        let (language, tags, error) = meta.get(&m.id).cloned().unwrap_or_default();
        let tags: Value = serde_json::from_str(&tags).unwrap_or(json!([]));
        let (lines, speakers) = counts.get(&m.id).cloned().unwrap_or((0, 0));
        let st = mra_core::storage::meeting_storage(&db, &m.id, ui, false)?;
        out.push(json!({
            "meeting": m, "progress": prog.get(&m.id), "language": language, "tags": tags, "error": error,
            "lines": lines, "speakers": speakers, "storage": st, "size": st.total(),
        }));
    }
    Ok(Json(json!(out)))
}

fn ext_of(name: &str) -> String {
    let e = std::path::Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("bin").to_lowercase();
    if e.chars().all(|c| c.is_ascii_alphanumeric()) && e.len() <= 5 {
        e
    } else {
        "bin".into()
    }
}

/// multipart: title, cloud_policy (local_only|allow_cloud), num_speakers,
/// and one or two audio parts: `mic` / `system`, or `file` for an upload.
async fn create_meeting(State(state): State<Shared>, mut mp: Multipart) -> R<Json<Value>> {
    let id = uuid::Uuid::new_v4().to_string();
    let dir = state.cfg.audio_dir().join(&id);
    tokio::fs::create_dir_all(&dir).await?;
    let mut title = String::new();
    let mut policy = CloudPolicy::AllowCloud;
    let mut num_speakers = 0i32;
    let mut tracks: Vec<(TrackKind, String)> = Vec::new();
    let mut live = String::new();
    let mut template_id: Option<String> = None;
    let res: R<()> = async {
        while let Some(mut f) = mp.next_field().await.map_err(|e| bad(e.to_string()))? {
            let name = f.name().unwrap_or("").to_string();
            match name.as_str() {
                "title" => title = f.text().await.map_err(|e| bad(e.to_string()))?,
                "cloud_policy" => policy = CloudPolicy::parse(&f.text().await.map_err(|e| bad(e.to_string()))?),
                "num_speakers" => num_speakers = f.text().await.unwrap_or_default().trim().parse().unwrap_or(0),
                // Live captions recorded with this meeting (PRD 5.8 T6), JSON.
                "live_captions" => live = f.text().await.map_err(|e| bad(e.to_string()))?,
                // Meeting type for the AI pass (PRD 5.9 A7).
                "template" => {
                    let t = f.text().await.unwrap_or_default();
                    let t = t.trim();
                    if !t.is_empty() {
                        template_id = Some(t.chars().take(64).collect());
                    }
                }
                "mic" | "system" | "file" => {
                    let kind = if name == "system" { TrackKind::System } else { TrackKind::Mic };
                    if tracks.iter().any(|t| t.0 == kind) {
                        return Err(bad("duplicate track"));
                    }
                    let path = dir.join(format!("{}.{}", kind.as_str(), ext_of(f.file_name().unwrap_or("a.bin"))));
                    let mut out = tokio::fs::File::create(&path).await?;
                    let mut n = 0usize;
                    while let Some(chunk) = f.chunk().await.map_err(|e| bad(e.to_string()))? {
                        n += chunk.len();
                        out.write_all(&chunk).await?;
                    }
                    out.flush().await?;
                    if n > 0 {
                        tracks.push((kind, path.to_string_lossy().into_owned()));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    .await;
    if let Err(e) = res {
        let _ = tokio::fs::remove_dir_all(&dir).await;
        return Err(e);
    }
    if tracks.is_empty() {
        let _ = tokio::fs::remove_dir_all(&dir).await;
        return Err(bad("no audio"));
    }
    if title.trim().is_empty() {
        title = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    }
    let m = Meeting {
        id: id.clone(),
        title: title.trim().chars().take(200).collect(),
        started_at: chrono::Utc::now().timestamp_millis(),
        duration_ms: 0,
        domain_id: None,
        template_id,
        cloud_policy: policy,
        status: MeetingStatus::Transcribing,
        folder: dir.to_string_lossy().into_owned(),
    };
    {
        let db = state.db.lock().unwrap();
        db.insert_meeting(&m)?;
        for (k, p) in &tracks {
            db.add_track(&id, *k, p, "", 0)?;
        }
        db.conn.execute(
            "INSERT INTO web_meta(meeting_id,num_speakers) VALUES(?1,?2)",
            params![id, num_speakers.clamp(0, 20)],
        )?;
        if !live.is_empty() {
            if let Err(e) = crate::live::save(&db.conn, &id, &live, policy == CloudPolicy::LocalOnly) {
                tracing::warn!(meeting = %id, "live captions not saved: {e:#}");
            }
        }
    }
    state.set_progress(&id, "queued", 0, 1);
    state.jobs.send(id.clone())?;
    Ok(Json(json!({ "id": id })))
}

async fn get_meeting(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    // Before taking the db lock: llm_settings() locks it too.
    let llm_configured = state.llm_settings().is_set();
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
    let segments = db.segments(&id)?;
    let summary = db.latest_summary(&id)?.map(|(v, p, model, mins)| json!({"version": v, "provider": p, "model": model, "minutes": mins}));
    let analysis: Value = db
        .get_setting(&format!("analysis:{id}"))?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    let speakers = store::speakers(&db, &id)?;
    let voice_matches = mra_core::voiceprint::matched_names(&db, &id)?;
    let (language, error, timings): (String, String, String) = db
        .conn
        .query_row("SELECT language,error,timings FROM web_meta WHERE meeting_id=?1", [&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap_or_default();
    let timings: Value = serde_json::from_str(&timings).unwrap_or(json!({}));
    let corrections = db.corrections(&id)?;
    let storage = mra_core::storage::meeting_storage(&db, &id, state.ui_lang(), true)?;
    let tags: Value = db
        .conn
        .query_row("SELECT tags FROM web_meta WHERE meeting_id=?1", [&id], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!([]));
    let (tin, tout, cost) = db.usage(&id)?;
    let tl_bytes = crate::translate::size(&db.conn, &id);
    let live_bytes = crate::live::size(&db.conn, &id);
    let ai_bytes = crate::ai::size(&db.conn, &id);
    let ai_usage = mra_core::ai::meeting_usage(&db, &id)?;
    let live_count: i64 = db.conn.query_row("SELECT COUNT(*) FROM web_live_captions WHERE meeting_id=?1", [&id], |r| r.get(0))?;
    let progress = state.progress.lock().unwrap().get(&id).cloned();
    drop(db);
    let translations = crate::translate::summary(&state, &id)?;
    Ok(Json(json!({
        "translations": translations, "translations_bytes": tl_bytes,
        "live_captions": live_count, "live_bytes": live_bytes, "ai_bytes": ai_bytes, "ai_usage": ai_usage,
        "meeting": m, "segments": segments, "summary": summary, "analysis": analysis, "speakers": speakers, "voice_matches": voice_matches,
        "language": language, "error": error, "corrections": corrections, "progress": progress,
        "usage": {"tokens_in": tin, "tokens_out": tout, "cost_usd": cost},
        "llm_configured": llm_configured, "storage": storage, "tags": tags, "timings": timings,
    })))
}

#[derive(Deserialize)]
struct PatchMeeting {
    title: Option<String>,
    cloud_policy: Option<CloudPolicy>,
    tags: Option<Vec<String>>,
}

async fn patch_meeting(State(state): State<Shared>, Path(id): Path<String>, Json(p): Json<PatchMeeting>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    let mut m = db.get_meeting(&id)?.ok_or_else(not_found)?;
    if let Some(t) = p.title.filter(|t| !t.trim().is_empty()) {
        m.title = t.trim().chars().take(200).collect();
    }
    if let Some(c) = p.cloud_policy {
        m.cloud_policy = c;
    }
    db.update_meeting(&m)?;
    drop(db);
    if let Some(t) = p.tags {
        crate::manage::set_tags(&state, &id, &t)?;
    }
    Ok(Json(json!({"ok": true})))
}

async fn delete_meeting(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    crate::manage::delete_meeting(&state, &id)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Rename {
    old: String,
    new: String,
}

/// Renames a speaker everywhere: transcript, speaker list. The new name is what
/// the LLM sees, so action-item owners become real names after a re-run.
async fn rename_speaker(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<Rename>) -> R<Json<Value>> {
    let ui = state.ui_lang();
    let db = state.db.lock().unwrap();
    store::rename_speaker(&db, &id, &r.old, &r.new).map_err(|e| bad(e.to_string()))?;
    // Named by hand now; the stored voice itself is not touched.
    if let Some(s) = store::speakers(&db, &id)?.iter().find(|s| s.name == r.new.trim()) {
        mra_core::voiceprint::clear_match(&db, &id, &s.track, s.idx)?;
    }
    mra_core::analyzer::refresh_talk_time(&db, &id, ui)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Merge {
    from: String,
    into: String,
}

/// Merges two speakers that are one person; talk time follows.
async fn merge_speakers(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<Merge>) -> R<Json<Value>> {
    if state.is_busy(&id) {
        return Err(bad("meeting is being processed"));
    }
    let ui = state.ui_lang();
    let db = state.db.lock().unwrap();
    store::merge_speakers(&db, &id, &r.from, &r.into).map_err(|e| bad(e.to_string()))?;
    mra_core::analyzer::refresh_talk_time(&db, &id, ui)?;
    Ok(Json(json!({"ok": true})))
}

/// Re-runs analysis and minutes (e.g. after adding an API key or renaming speakers).
async fn reprocess(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    crate::manage::regenerate(&state, &id)?;
    Ok(Json(json!({"ok": true})))
}

async fn undo_ai(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    mra_core::pipeline::reject_all_llm(&state.db, &id)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize, Default)]
pub struct ExportQ {
    /// Translation language to include; empty: original only.
    #[serde(default)]
    pub lang: String,
    /// "only" (translation only) or "bilingual" (default).
    #[serde(default)]
    pub mode: String,
}

/// Renders one meeting as md / txt / docx / pdf, with a translation when `q.lang` is set.
/// Slow for PDF: call it from a blocking thread, holding `state.heavy`.
pub fn render_export(state: &Shared, id: &str, fmt: &str, q: &ExportQ) -> R<(Vec<u8>, &'static str, &'static str, String)> {
    let ui = state.ui_lang();
    let tl = if q.lang.is_empty() { None } else { Some(crate::translate::for_export(state, id, &q.lang)?) };
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(id)?.ok_or_else(not_found)?;
    let segs = db.segments(id)?;
    let mins = db.latest_summary(id)?.map(|x| x.3).unwrap_or_default();
    let ai_md = crate::ai::markdown(&db, id)?;
    drop(db);
    let mut name = export::archive_name(&m);
    if let Some((lines, tmins)) = &tl {
        let mode = if q.mode == "only" { export::TranslationMode::Only } else { export::TranslationMode::Bilingual };
        let tui = mra_core::translate::export_lang(&q.lang, ui);
        name = format!("{name}_{}", q.lang);
        let (body, ctype, ext): (Vec<u8>, &str, &str) = match fmt {
            "md" => (
                export::translated_markdown(&m, &mins, tmins.as_ref(), &segs, lines, mode, ui, tui)?.into_bytes(),
                "text/markdown; charset=utf-8",
                "md",
            ),
            "txt" => (
                (export::translated_lines(&segs, lines, mode, tui).join("\n") + "\n").into_bytes(),
                "text/plain; charset=utf-8",
                "txt",
            ),
            "docx" => (
                export::translated_docx(&m, &mins, tmins.as_ref(), &segs, lines, mode, ui, tui)?,
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                "docx",
            ),
            "pdf" => {
                let blocks = export::translated_layout(&m, &mins, tmins.as_ref(), &segs, lines, mode, ui, tui)?;
                (mra_pdf::layout_pdf(&m.title, &blocks, if mode == export::TranslationMode::Only { tui } else { ui }).map_err(pdf_error)?, "application/pdf", "pdf")
            }
            _ => return Err(bad("format must be md, txt, docx or pdf")),
        };
        return Ok((body, ctype, ext, name));
    }
    let (body, ctype, ext): (Vec<u8>, &str, &str) = match fmt {
        "md" => {
            let mut s = match &ai_md {
                Some(a) => format!("# {}\n\n{a}", m.title),
                None => export::minutes_markdown(&m, &mins, ui)?,
            };
            s.push_str("\n---\n\n");
            s.push_str(&export::transcript_text(&segs, ui));
            (s.into_bytes(), "text/markdown; charset=utf-8", "md")
        }
        "txt" => {
            let mut s = String::new();
            if let Some(a) = &ai_md {
                s.push_str(a);
                s.push_str("\n---\n\n");
            }
            s.push_str(&export::transcript_text(&segs, ui));
            (s.into_bytes(), "text/plain; charset=utf-8", "txt")
        }
        "docx" => (
            export::minutes_docx(&m, &mins, &segs, ui)?,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "docx",
        ),
        "pdf" => (mra_pdf::minutes_pdf(&m, &mins, &segs, ui).map_err(pdf_error)?, "application/pdf", "pdf"),
        _ => return Err(bad("format must be md, txt, docx or pdf")),
    };
    Ok((body, ctype, ext, name))
}

/// Missing fonts are the user's to fix, so that error is not a server failure.
fn pdf_error(e: anyhow::Error) -> ApiError {
    let s = format!("{e:#}");
    if s.starts_with(mra_pdf::NO_FONT) {
        bad(s)
    } else {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, s)
    }
}

async fn export_meeting(State(state): State<Shared>, Path((id, fmt)): Path<(String, String)>, Query(q): Query<ExportQ>) -> R<Response> {
    let _one = state.heavy.lock().await;
    let st = state.clone();
    let (body, ctype, ext, name) = tokio::task::spawn_blocking(move || render_export(&st, &id, &fmt, &q)).await??;
    Ok(Response::builder()
        .header(header::CONTENT_TYPE, ctype)
        .header(header::CONTENT_DISPOSITION, attachment(&format!("{name}.{ext}")))
        .body(Body::from(body))?)
}

#[derive(Deserialize)]
struct SearchQ {
    q: String,
}

async fn search(State(state): State<Shared>, Query(q): Query<SearchQ>) -> R<Json<Value>> {
    let q = q.q.trim();
    if q.is_empty() {
        return Ok(Json(json!([])));
    }
    Ok(Json(json!(state.db.lock().unwrap().search(q)?)))
}

// ---------------- settings ----------------

async fn get_settings(State(state): State<Shared>) -> R<Json<Value>> {
    let l = state.llm_settings();
    let a = state.cloud_asr_settings();
    let presets = mra_core::llm::region_presets(&state.cfg.region);
    Ok(Json(json!({
        "llm": {"provider_id": l.provider_id, "base_url": l.base_url, "refine_model": l.refine_model,
                "summary_model": l.summary_model, "api_key": mask_key(&l.api_key)},
        "cloud_asr": {"base_url": a.base_url, "model": a.model, "language": a.language, "api_key": mask_key(&a.api_key)},
        "presets": presets.iter().map(|p| json!({"id": p.id, "name": p.name, "base_url": p.base_url,
                   "refine_model": p.refine_model, "summary_model": p.summary_model})).collect::<Vec<_>>(),
        "asr": state.asr_name(), "prefs": state.prefs(),
    })))
}

#[derive(Deserialize)]
struct PutSettings {
    llm: Option<LlmSettings>,
    cloud_asr: Option<CloudAsrConfig>,
}

/// A masked key ("••••1234") or empty string keeps the stored key.
fn merge_key(new: &str, old: &str) -> String {
    if new.is_empty() || new.starts_with("••••") {
        old.to_string()
    } else {
        new.trim().to_string()
    }
}

async fn put_settings(State(state): State<Shared>, Json(p): Json<PutSettings>) -> R<Json<Value>> {
    let db = state.db.lock().unwrap();
    if let Some(mut l) = p.llm {
        let old: LlmSettings =
            db.get_setting("web:llm")?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
        l.api_key = merge_key(&l.api_key, &old.api_key);
        db.set_setting("web:llm", &serde_json::to_string(&l)?)?;
    }
    if let Some(mut a) = p.cloud_asr {
        let old: CloudAsrConfig =
            db.get_setting("web:cloud_asr")?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
        a.api_key = merge_key(&a.api_key, &old.api_key);
        db.set_setting("web:cloud_asr", &serde_json::to_string(&a)?)?;
    }
    Ok(Json(json!({"ok": true})))
}

async fn test_llm(State(state): State<Shared>) -> R<Json<Value>> {
    let s = state.llm_settings();
    if s.base_url.is_empty() || s.api_key.is_empty() {
        return Err(bad("set base URL and API key first"));
    }
    let c = mra_core::llm::OpenAiCompatClient::new(provider_config(&state.cfg.region, &s), s.api_key)?;
    match c.test_connection().await {
        Ok(msg) => Ok(Json(json!({"ok": true, "message": msg}))),
        Err(e) => Ok(Json(json!({"ok": false, "message": e.to_string()}))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_merge() {
        assert_eq!(merge_key("", "old"), "old");
        assert_eq!(merge_key("••••abcd", "old"), "old");
        assert_eq!(merge_key(" new ", "old"), "new");
    }

    #[test]
    fn ext() {
        assert_eq!(ext_of("a.WEBM"), "webm");
        assert_eq!(ext_of("../../x"), "bin");
        assert_eq!(ext_of("a.m4a"), "m4a");
    }
}
