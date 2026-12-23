//! Pushing minutes to a chat group or mailbox (PRD 5.13 V4, F-43). Nothing is
//! sent without a confirmed preview; local-only meetings are refused.
//! Webhook addresses, signing secrets and the mail password live in the OS
//! keychain and never reach the UI again.

use crate::keychain;
use crate::state::AppState;
use anyhow::{anyhow, ensure, Context, Result};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use mra_core::export;
use mra_core::model::CloudPolicy;
use mra_core::push::{self, Channel, Message, SendError, Webhook};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

/// The part of a target the UI may see.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Target {
    /// Name the person gave it, e.g. "产品组群".
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub signed: bool,
    #[serde(default)]
    pub mail: Option<Mail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mail {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub from: String,
    /// Recipients, separated by commas.
    pub to: String,
    #[serde(default)]
    pub attach_pdf: bool,
}

impl Mail {
    fn boxes(&self) -> Result<(Mailbox, Vec<Mailbox>)> {
        let from = self.from.trim().parse().context("sender address")?;
        let to = self
            .to
            .split([',', ';', '，', '；'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().with_context(|| format!("recipient address {s}")))
            .collect::<Result<Vec<Mailbox>>>()?;
        ensure!(!to.is_empty(), "no recipient");
        Ok((from, to))
    }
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
    let (n, r) = match prepare(state, id, c, &m) {
        Ok(Ready::Hook(h)) => {
            let mut save = |m: &Message| {
                if let Err(e) = push::log_progress(&state.db.lock().unwrap(), log, m) {
                    tracing::warn!("push progress: {e:#}");
                }
            };
            push::send(c, &h, &mut m, &mut save).await
        }
        Ok(Ready::Mail(transport, mail)) => {
            let send = || async {
                transport.send((*mail).clone()).await.map(|_| ()).map_err(|e| {
                    let s = format!("{e}");
                    if e.is_permanent() || e.is_client() {
                        SendError::Fatal(s)
                    } else {
                        SendError::Retry(s)
                    }
                })
            };
            let (n, r) = push::with_retry(Duration::from_secs(2), send).await;
            if r.is_ok() {
                m.sent = m.parts.len();
            }
            (n, r.map_err(|e| anyhow!("{e}")))
        }
        Err(e) => (0, Err(e)),
    };
    let error = r.err().map(err);
    push::log_finish(&state.db.lock().unwrap(), log, n, &m, error.as_deref()).map_err(err)?;
    error.map_or(Ok(()), Err)
}

enum Ready {
    Hook(Webhook),
    Mail(AsyncSmtpTransport<Tokio1Executor>, Box<lettre::Message>),
}

fn prepare(state: &AppState, id: &str, c: Channel, m: &Message) -> Result<Ready> {
    let secret = keychain::get(&key(c))?;
    if c != Channel::Email {
        let s = secret.ok_or_else(|| anyhow!("the webhook address is missing from the keychain"))?;
        return Ok(Ready::Hook(serde_json::from_str(&s)?));
    }
    let mail = target(state, c).and_then(|t| t.mail).ok_or_else(|| anyhow!("e-mail is not set up"))?;
    let pdf = if mail.attach_pdf { Some(pdf_without_transcript(state, id)?) } else { None };
    let letter = letter(&mail, m, pdf)?;
    let host = mail.host.trim();
    // TLS always: from the start on port 465, else STARTTLS or nothing.
    let b = if mail.port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
    }?;
    let password = secret.ok_or_else(|| anyhow!("the mail password is missing from the keychain"))?;
    let t = b.port(mail.port).credentials(Credentials::new(mail.user.trim().into(), password)).timeout(Some(Duration::from_secs(20))).build();
    Ok(Ready::Mail(t, Box::new(letter)))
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

fn letter(mail: &Mail, m: &Message, pdf: Option<(String, Vec<u8>)>) -> Result<lettre::Message> {
    let (from, to) = mail.boxes()?;
    let mut b = lettre::Message::builder().from(from).subject(m.title.replace(['\r', '\n'], " "));
    for t in to {
        b = b.to(t);
    }
    let text = SinglePart::plain(push::plain_text(m));
    Ok(match pdf {
        Some((name, bytes)) => {
            b.multipart(MultiPart::mixed().singlepart(text).singlepart(Attachment::new(name).body(bytes, ContentType::parse("application/pdf")?)))?
        }
        None => b.singlepart(text)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mail(to: &str) -> Mail {
        Mail { host: "smtp.example.com".into(), port: 465, user: "me".into(), from: "Me <me@example.com>".into(), to: to.into(), attach_pdf: true }
    }

    #[test]
    fn letter_has_subject_text_and_pdf() {
        let m = Message { title: "周会\r\nBcc: x@evil.com".into(), parts: vec!["## 摘要\n- 好".into()], sent: 0 };
        let l = letter(&mail("a@example.com, b@example.com"), &m, Some(("纪要.pdf".into(), b"%PDF-1".to_vec()))).unwrap();
        assert_eq!(l.envelope().to().len(), 2);
        let raw = String::from_utf8_lossy(&l.formatted()).into_owned();
        assert!(raw.contains("application/pdf") && raw.contains("multipart/mixed"));
        assert!(!raw.lines().any(|l| l.starts_with("Bcc:")));
        assert!(letter(&mail("not an address"), &m, None).is_err());
        assert!(letter(&mail(" ,"), &m, None).is_err());
    }
}
