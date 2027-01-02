//! Pushing minutes to a chat group or mailbox (PRD 5.15 W4). Nothing is sent
//! without a confirmed preview, and local-only meetings are refused. Webhook
//! addresses, signing secrets and the mail password are sealed (see secrets.rs)
//! and never returned by the API.

use crate::api::{bad, not_found, R};
use crate::secrets;
use crate::state::Shared;
use anyhow::{anyhow, Result};
use axum::extract::{Path, State};
use axum::Json;
use mra_core::export;
use mra_core::mail::{Mail, Target};
use mra_core::model::CloudPolicy;
use mra_core::push::{self, Channel, Message, Webhook};
use serde::Deserialize;
use serde_json::{json, Value};

fn key(c: Channel) -> String {
    format!("push:{}", c.as_str())
}

fn target(state: &Shared, c: Channel) -> Option<Target> {
    let s = state.db.lock().unwrap().get_setting(&key(c)).ok().flatten()?;
    serde_json::from_str(&s).ok()
}

fn channel(s: &str) -> R<Channel> {
    Channel::parse(s).ok_or_else(|| bad("unknown channel"))
}

/// Configured targets by channel; null when not set up.
fn targets_json(state: &Shared) -> Value {
    Channel::ALL.iter().map(|c| (c.as_str().to_string(), json!(target(state, *c)))).collect::<serde_json::Map<_, _>>().into()
}

pub async fn targets(State(state): State<Shared>) -> Json<Value> {
    Json(targets_json(&state))
}

#[derive(Deserialize)]
pub struct PutTarget {
    #[serde(default)]
    name: String,
    /// Empty keeps the stored address (renaming).
    #[serde(default)]
    url: String,
    #[serde(default)]
    secret: String,
    mail: Option<Mail>,
    /// Empty keeps the stored password.
    #[serde(default)]
    password: String,
}

pub async fn put_target(State(state): State<Shared>, Path(c): Path<String>, Json(p): Json<PutTarget>) -> R<Json<Value>> {
    let c = channel(&c)?;
    let t = if c == Channel::Email { save_mail(&state, p)? } else { save_webhook(&state, c, p)? };
    state.db.lock().unwrap().set_setting(&key(c), &serde_json::to_string(&t)?)?;
    Ok(Json(json!({"ok": true})))
}

fn save_webhook(state: &Shared, c: Channel, p: PutTarget) -> R<Target> {
    let signed = if p.url.trim().is_empty() {
        target(state, c).ok_or_else(|| bad("enter the webhook address"))?.signed
    } else {
        push::check_url(c, &p.url).map_err(|e| bad(e.to_string()))?;
        let hook = Webhook { url: p.url.trim().into(), secret: p.secret.trim().into() };
        secrets::set(state, &key(c), &serde_json::to_string(&hook)?)?;
        !hook.secret.is_empty()
    };
    Ok(Target { name: p.name.trim().chars().take(40).collect(), signed, mail: None })
}

fn save_mail(state: &Shared, p: PutTarget) -> R<Target> {
    let c = Channel::Email;
    let mail = p.mail.ok_or_else(|| bad("mail settings missing"))?;
    mail.boxes().map_err(|e| bad(format!("{e:#}")))?;
    if mail.host.trim().is_empty() || mail.port == 0 {
        return Err(bad("SMTP server missing"));
    }
    if !p.password.is_empty() {
        secrets::set(state, &key(c), &p.password)?;
    } else {
        // The stored password belongs to the stored server and user only.
        let same = target(state, c).and_then(|t| t.mail).is_some_and(|m| m.host == mail.host && m.user == mail.user);
        if !same {
            return Err(bad("enter the password"));
        }
    }
    Ok(Target { name: mail.to.clone(), signed: false, mail: Some(mail) })
}

pub async fn delete_target(State(state): State<Shared>, Path(c): Path<String>) -> R<Json<Value>> {
    let c = channel(&c)?;
    secrets::delete(&state, &key(c))?;
    state.db.lock().unwrap().conn.execute("DELETE FROM settings WHERE key=?1", [key(c)])?;
    Ok(Json(json!({"ok": true})))
}

/// Refuses local-only meetings and meetings without minutes.
fn message_for(state: &Shared, id: &str) -> R<Message> {
    let ui = state.ui_lang();
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(id)?.ok_or_else(not_found)?;
    if m.cloud_policy == CloudPolicy::LocalOnly {
        return Err(bad("local_only: this meeting is set to local only and cannot be pushed"));
    }
    let mins = db.latest_summary(id)?.ok_or_else(|| bad("no_minutes: this meeting has no minutes yet"))?.3;
    Ok(push::message(&m, &mins, ui)?)
}

/// Exactly what would be sent, and where it can go. Sends nothing.
pub async fn preview(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    let m = message_for(&state, &id)?;
    Ok(Json(json!({"title": m.title, "parts": m.parts, "text": push::plain_text(&m), "targets": targets_json(&state)})))
}

pub async fn history(State(state): State<Shared>, Path(id): Path<String>) -> R<Json<Value>> {
    Ok(Json(json!(push::log_of(&state.db.lock().unwrap(), &id)?)))
}

#[derive(Deserialize)]
pub struct SendReq {
    channel: String,
    /// What the person saw: if the minutes changed since, nothing is sent.
    parts: Vec<String>,
}

pub async fn send(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<SendReq>) -> R<Json<Value>> {
    let c = channel(&r.channel)?;
    let m = message_for(&state, &id)?;
    if m.parts != r.parts {
        return Err(bad("changed: the minutes changed after the preview"));
    }
    if target(&state, c).is_none() {
        return Err(bad("this target is not set up"));
    }
    let log = push::log_start(&state.db.lock().unwrap(), &id, c, &m)?;
    deliver(state, id, c, m, log).await
}

/// Sends a failed push again, starting with the first part not delivered.
pub async fn retry(State(state): State<Shared>, Path(log): Path<i64>) -> R<Json<Value>> {
    let id: String = {
        let db = state.db.lock().unwrap();
        db.conn.query_row("SELECT meeting_id FROM push_log WHERE id=?1", [log], |r| r.get(0)).map_err(|_| not_found())?
    };
    // The meeting may have been set to local only since.
    message_for(&state, &id)?;
    let taken = push::log_retake(&state.db.lock().unwrap(), log)?;
    let (_, c, m) = taken.ok_or_else(|| bad("only a failed push can be sent again"))?;
    deliver(state, id, c, m, log).await
}

/// Runs as its own task, so closing the page does not cut a push in half.
async fn deliver(state: Shared, id: String, c: Channel, mut m: Message, log: i64) -> R<Json<Value>> {
    let error = tokio::spawn(async move {
        let (n, r) = match prepare(&state, &id, c).await {
            Ok(Ready::Hook(h)) => {
                let st = state.clone();
                let mut save = move |m: &Message| {
                    if let Err(e) = push::log_progress(&st.db.lock().unwrap(), log, m) {
                        tracing::warn!("push progress: {e:#}");
                    }
                };
                push::send(c, &h, &mut m, &mut save).await
            }
            Ok(Ready::Mail { mail, password, pdf }) => mra_core::mail::send(&mail, &password, &mut m, pdf).await,
            Err(e) => (0, Err(e)),
        };
        let error = r.err().map(|e| format!("{e:#}"));
        push::log_finish(&state.db.lock().unwrap(), log, n, &m, error.as_deref())?;
        anyhow::Ok(error)
    })
    .await??;
    Ok(Json(json!({"ok": error.is_none(), "error": error})))
}

enum Ready {
    Hook(Webhook),
    Mail { mail: Mail, password: String, pdf: Option<(String, Vec<u8>)> },
}

async fn prepare(state: &Shared, id: &str, c: Channel) -> Result<Ready> {
    let secret = secrets::get(state, &key(c))?.ok_or_else(|| anyhow!("this target is not set up"))?;
    if c != Channel::Email {
        return Ok(Ready::Hook(serde_json::from_str(&secret)?));
    }
    let mail = target(state, c).and_then(|t| t.mail).ok_or_else(|| anyhow!("e-mail is not set up"))?;
    let pdf = if mail.attach_pdf { Some(pdf_without_transcript(state, id).await?) } else { None };
    Ok(Ready::Mail { mail, password: secret, pdf })
}

/// Pushes never carry the transcript, so neither does the attachment.
async fn pdf_without_transcript(state: &Shared, id: &str) -> Result<(String, Vec<u8>)> {
    let ui = state.ui_lang();
    let (m, mins) = {
        let db = state.db.lock().unwrap();
        (db.get_meeting(id)?.ok_or_else(|| anyhow!("not found"))?, db.latest_summary(id)?.map(|x| x.3).unwrap_or_default())
    };
    let _one = state.heavy.lock().await;
    tokio::task::spawn_blocking(move || Ok((format!("{}.pdf", export::archive_name(&m)), mra_pdf::minutes_only_pdf(&m, &mins, ui)?))).await?
}
