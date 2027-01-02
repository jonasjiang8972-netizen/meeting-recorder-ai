//! Pushing minutes to a chat group or mailbox (PRD 5.13 V4, F-43). Nothing is
//! sent without a confirmed preview; local-only meetings are refused.
//! Webhook addresses, signing secrets and the mail password live in the OS
//! keychain and never reach the UI again.

use crate::keychain;
use crate::state::AppState;
use anyhow::{anyhow, Result};
use mra_core::export;
use mra_core::mail::{Mail, Target};
use mra_core::model::CloudPolicy;
use mra_core::push::{self, Channel, Message, Webhook};
use serde_json::{json, Value};
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

fn key(c: Channel) -> String {
    format!("push:{}", c.as_str())
}

fn target(state: &AppState, c: Channel) -> Option<Target> {
    state.setting(&key(c)).filter(|s| !s.is_empty()).and_then(|s| serde_json::from_str(&s).ok())
}

fn channel(s: &str) -> CmdResult<Channel> {
    Channel::parse(s).ok_or_else(|| "unknown channel".into())
}

/// Configured targets by channel; null when not set up.
#[tauri::command(async)]
pub fn push_targets(state: State<AppState>) -> Value {
    Channel::ALL.iter().map(|c| (c.as_str().to_string(), json!(target(&state, *c)))).collect::<serde_json::Map<_, _>>().into()
}

/// Saves a group bot. An empty address keeps the stored one (renaming).
#[tauri::command(async)]
pub fn push_save_webhook(state: State<AppState>, channel_id: String, name: String, url: String, secret: String) -> CmdResult<()> {
    let c = channel(&channel_id)?;
    let old = || target(&state, c).ok_or("enter the webhook address");
    let signed = if url.trim().is_empty() {
        old()?.signed
    } else {
        push::check_url(c, &url).map_err(err)?;
        let hook = Webhook { url: url.trim().into(), secret: secret.trim().into() };
        keychain::set(&key(c), &serde_json::to_string(&hook).map_err(err)?).map_err(err)?;
        !hook.secret.is_empty()
    };
    let t = Target { name: name.trim().chars().take(40).collect(), signed, mail: None };
    state.db.lock().unwrap().set_setting(&key(c), &serde_json::to_string(&t).map_err(err)?).map_err(err)
}

/// Saves the mailbox. An empty password keeps the stored one.
#[tauri::command(async)]
pub fn push_save_mail(state: State<AppState>, mail: Mail, password: String) -> CmdResult<()> {
    mail.boxes().map_err(err)?;
    if mail.host.trim().is_empty() || mail.port == 0 {
        return Err("SMTP server missing".into());
    }
    let c = Channel::Email;
    if !password.is_empty() {
        keychain::set(&key(c), &password).map_err(err)?;
    } else {
        // The stored password belongs to the stored server and user only.
        let same = target(&state, c).and_then(|t| t.mail).is_some_and(|m| m.host == mail.host && m.user == mail.user);
        if !same {
            return Err("enter the password".into());
        }
    }
    let t = Target { name: mail.to.clone(), signed: false, mail: Some(mail) };
    state.db.lock().unwrap().set_setting(&key(c), &serde_json::to_string(&t).map_err(err)?).map_err(err)
}

#[tauri::command(async)]
pub fn push_remove(state: State<AppState>, channel_id: String) -> CmdResult<()> {
    let c = channel(&channel_id)?;
    keychain::delete(&key(c)).map_err(err)?;
    state.db.lock().unwrap().set_setting(&key(c), "").map_err(err)
}

/// Refuses local-only meetings and meetings without minutes.
fn message_for(state: &AppState, id: &str) -> CmdResult<Message> {
    let ui = state.ui_lang();
    let (m, mins) = {
        let db = state.db.lock().unwrap();
        (db.get_meeting(id).map_err(err)?.ok_or("not found")?, db.latest_summary(id).map_err(err)?)
    };
    if m.cloud_policy == CloudPolicy::LocalOnly {
        return Err("local_only: this meeting is set to local only and cannot be pushed".into());
    }
    push::message(&m, &mins.ok_or("no minutes")?.3, ui).map_err(err)
}

/// Exactly what would be sent. Sends nothing.
#[tauri::command(async)]
pub fn push_preview(state: State<AppState>, id: String) -> CmdResult<Value> {
    let m = message_for(&state, &id)?;
    Ok(json!({"title": m.title, "parts": m.parts, "text": push::plain_text(&m)}))
}

/// Sends the confirmed preview. `parts` is what the person saw: if the minutes
/// changed since, nothing is sent.
#[tauri::command]
pub async fn push_send(state: State<'_, AppState>, id: String, channel_id: String, parts: Vec<String>) -> CmdResult<()> {
    let c = channel(&channel_id)?;
    let m = message_for(&state, &id)?;
    if m.parts != parts {
        return Err("changed: the minutes changed after the preview".into());
    }
    if target(&state, c).is_none() {
        return Err("this target is not set up".into());
    }
    let log = push::log_start(&state.db.lock().unwrap(), &id, c, &m).map_err(err)?;
    deliver(&state, &id, c, m, log).await
}

/// Sends a failed push again, starting with the first part not delivered.
#[tauri::command]
pub async fn push_retry(state: State<'_, AppState>, log_id: i64) -> CmdResult<()> {
    let id: String = state
        .db
        .lock()
        .unwrap()
        .conn
        .query_row("SELECT meeting_id FROM push_log WHERE id=?1", [log_id], |r| r.get(0))
        .map_err(err)?;
    // The meeting may have been set to local only since.
    message_for(&state, &id)?;
    let taken = push::log_retake(&state.db.lock().unwrap(), log_id).map_err(err)?;
    let (_, c, m) = taken.ok_or("only a failed push can be sent again")?;
    deliver(&state, &id, c, m, log_id).await
}

#[tauri::command(async)]
pub fn push_history(state: State<AppState>, id: String) -> CmdResult<Vec<push::LogEntry>> {
    push::log_of(&state.db.lock().unwrap(), &id).map_err(err)
}

async fn deliver(state: &AppState, id: &str, c: Channel, mut m: Message, log: i64) -> CmdResult<()> {
    let (n, r) = match prepare(state, id, c) {
        Ok(Ready::Hook(h)) => {
            let mut save = |m: &Message| {
                if let Err(e) = push::log_progress(&state.db.lock().unwrap(), log, m) {
                    tracing::warn!("push progress: {e:#}");
                }
            };
            push::send(c, &h, &mut m, &mut save).await
        }
        Ok(Ready::Mail { mail, password, pdf }) => mra_core::mail::send(&mail, &password, &mut m, pdf).await,
        Err(e) => (0, Err(e)),
    };
    let error = r.err().map(err);
    push::log_finish(&state.db.lock().unwrap(), log, n, &m, error.as_deref()).map_err(err)?;
    error.map_or(Ok(()), Err)
}

enum Ready {
    Hook(Webhook),
    Mail { mail: Mail, password: String, pdf: Option<(String, Vec<u8>)> },
}

fn prepare(state: &AppState, id: &str, c: Channel) -> Result<Ready> {
    let secret = keychain::get(&key(c))?;
    if c != Channel::Email {
        let s = secret.ok_or_else(|| anyhow!("the webhook address is missing from the keychain"))?;
        return Ok(Ready::Hook(serde_json::from_str(&s)?));
    }
    let mail = target(state, c).and_then(|t| t.mail).ok_or_else(|| anyhow!("e-mail is not set up"))?;
    let password = secret.ok_or_else(|| anyhow!("the mail password is missing from the keychain"))?;
    let pdf = if mail.attach_pdf { Some(pdf_without_transcript(state, id)?) } else { None };
    Ok(Ready::Mail { mail, password, pdf })
}

/// Pushes never carry the transcript, so neither does the attachment.
fn pdf_without_transcript(state: &AppState, id: &str) -> Result<(String, Vec<u8>)> {
    let ui = state.ui_lang();
    let (m, mins) = {
        let db = state.db.lock().unwrap();
        (db.get_meeting(id)?.ok_or_else(|| anyhow!("not found"))?, db.latest_summary(id)?.map(|x| x.3).unwrap_or_default())
    };
    Ok((format!("{}.pdf", export::archive_name(&m)), mra_pdf::minutes_only_pdf(&m, &mins, ui)?))
}
