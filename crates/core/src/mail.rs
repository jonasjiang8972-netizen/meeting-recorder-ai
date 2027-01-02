//! Sending minutes by e-mail (PRD 5.13 V4), shared by the desktop app and the
//! web server. The password is the caller's to keep; it is never stored here.

use crate::push::{self, Message, SendError};
use anyhow::{anyhow, ensure, Context, Result};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use serde::{Deserialize, Serialize};
use std::time::Duration;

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
    /// Sender and recipients; an error names the address that is wrong.
    pub fn boxes(&self) -> Result<(Mailbox, Vec<Mailbox>)> {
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

/// Sends one message, with a PDF (name, bytes) attached if given. Returns the
/// attempts made and the error that stopped it, if any.
pub async fn send(mail: &Mail, password: &str, m: &mut Message, pdf: Option<(String, Vec<u8>)>) -> (u32, Result<()>) {
    let (transport, letter) = match prepare(mail, password, m, pdf) {
        Ok(v) => v,
        Err(e) => return (0, Err(e)),
    };
    let once = || async {
        transport.send(letter.clone()).await.map(|_| ()).map_err(|e| {
            let s = format!("{e}");
            if e.is_permanent() || e.is_client() {
                SendError::Fatal(s)
            } else {
                SendError::Retry(s)
            }
        })
    };
    let (n, r) = push::with_retry(Duration::from_secs(2), once).await;
    if r.is_ok() {
        m.sent = m.parts.len();
    }
    (n, r.map_err(|e| anyhow!("{e}")))
}

fn prepare(mail: &Mail, password: &str, m: &Message, pdf: Option<(String, Vec<u8>)>) -> Result<(AsyncSmtpTransport<Tokio1Executor>, lettre::Message)> {
    let letter = letter(mail, m, pdf)?;
    let host = mail.host.trim();
    // TLS always: from the start on port 465, else STARTTLS or nothing.
    let b = if mail.port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
    }?;
    let login = Credentials::new(mail.user.trim().into(), password.into());
    Ok((b.port(mail.port).credentials(login).timeout(Some(Duration::from_secs(20))).build(), letter))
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
