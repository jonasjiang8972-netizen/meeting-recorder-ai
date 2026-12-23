//! Sending minutes to a chat group or mailbox (product PRD 5.13 V4, F-43).
//!
//! Only the minutes text goes out, never audio or transcript, and only after
//! the person confirmed a preview. Feishu, DingTalk and Slack use group-bot
//! webhooks on the vendors' own HTTPS hosts; e-mail is sent by the desktop app
//! (this module only renders it). Every push is logged so a failed one can be
//! sent again from the part where it stopped.

use crate::db::Db;
use crate::export::minutes_markdown;
use crate::model::{Meeting, Minutes, UiLang};
use anyhow::{anyhow, bail, ensure, Result};
use base64::Engine;
use hmac::{Hmac, Mac};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Feishu,
    Dingtalk,
    Slack,
    Email,
}

impl Channel {
    pub const ALL: [Channel; 4] = [Channel::Feishu, Channel::Dingtalk, Channel::Slack, Channel::Email];
    pub fn as_str(&self) -> &'static str {
        match self {
            Channel::Feishu => "feishu",
            Channel::Dingtalk => "dingtalk",
            Channel::Slack => "slack",
            Channel::Email => "email",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }
    /// Official webhook addresses: (host, path prefix).
    fn endpoints(&self) -> &'static [(&'static str, &'static str)] {
        match self {
            Channel::Feishu => &[("open.feishu.cn", "/open-apis/bot/v2/hook/"), ("open.larksuite.com", "/open-apis/bot/v2/hook/")],
            Channel::Dingtalk => &[("oapi.dingtalk.com", "/robot/send")],
            Channel::Slack => &[("hooks.slack.com", "/services/")],
            Channel::Email => &[],
        }
    }
}

/// A group bot's address and optional signing secret (kept in the keychain).
#[derive(Clone, Serialize, Deserialize)]
pub struct Webhook {
    pub url: String,
    #[serde(default)]
    pub secret: String,
}

/// Accepts only the vendor's own HTTPS webhook address.
pub fn check_url(channel: Channel, url: &str) -> Result<()> {
    let u = reqwest::Url::parse(url.trim()).map_err(|_| anyhow!("not a valid webhook address"))?;
    let ok = u.scheme() == "https"
        && u.port().is_none()
        && u.username().is_empty()
        && u.password().is_none()
        && channel.endpoints().iter().any(|(h, p)| u.host_str() == Some(h) && u.path().starts_with(p));
    ensure!(ok, "only the official {} webhook address is accepted", channel.as_str());
    Ok(())
}

/// What a push carries. `sent` counts the parts already delivered.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub title: String,
    pub parts: Vec<String>,
    #[serde(default)]
    pub sent: usize,
}

/// Largest part in bytes. Feishu and DingTalk refuse request bodies over about
/// 20,000 bytes; this leaves room for JSON escaping and the envelope.
const PART_BYTES: usize = 12_000;
/// Counted per line: Feishu wraps every line in its own JSON element.
const LINE_BYTES: usize = 48;

/// Minutes as Markdown without transcript line numbers, which mean nothing
/// outside the app.
pub fn message(meeting: &Meeting, m: &Minutes, ui: UiLang) -> Result<Message> {
    let md = minutes_markdown(meeting, m, ui)?;
    let refs = regex::Regex::new(r" ?\[L\d{4,}(, L\d{4,})*\]")?;
    let text = refs.replace_all(&md, "");
    let body = text.split_once('\n').map_or("", |x| x.1).trim();
    Ok(Message { title: meeting.title.clone(), parts: split(body, PART_BYTES, LINE_BYTES), sent: 0 })
}

/// Splits at line ends; only a single line over the limit is cut inside.
fn split(text: &str, max: usize, line: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut size = 0;
    for l in text.lines() {
        let mut rest = l;
        loop {
            let cur = out.last_mut().expect("never empty");
            if size + rest.len() + 1 + line <= max {
                cur.push_str(rest);
                cur.push('\n');
                size += rest.len() + 1 + line;
                break;
            }
            if cur.is_empty() {
                let mut at = max - 1 - line;
                while !rest.is_char_boundary(at) {
                    at -= 1;
                }
                cur.push_str(&rest[..at]);
                rest = &rest[at..];
            }
            out.push(String::new());
            size = 0;
        }
    }
    let mut out: Vec<String> = out.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn hmac_b64(key: &[u8], msg: &[u8]) -> String {
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(msg);
    base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes())
}

/// Request URL and body for one part.
fn request(channel: Channel, hook: &Webhook, title: &str, text: &str, now_ms: i64) -> Result<(reqwest::Url, Value)> {
    let mut url = reqwest::Url::parse(hook.url.trim()).map_err(|_| anyhow!("not a valid webhook address"))?;
    let secret = hook.secret.trim();
    let body = match channel {
        Channel::Feishu => {
            let content: Vec<Value> = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| match l.strip_prefix("## ") {
                    Some(h) => json!([{"tag": "text", "text": h, "style": ["bold"]}]),
                    None => json!([{"tag": "text", "text": bullet(l)}]),
                })
                .collect();
            let mut b = json!({"msg_type": "post", "content": {"post": {"zh_cn": {"title": title, "content": content}}}});
            if !secret.is_empty() {
                let ts = (now_ms / 1000).to_string();
                b["sign"] = json!(hmac_b64(format!("{ts}\n{secret}").as_bytes(), b""));
                b["timestamp"] = json!(ts);
            }
            b
        }
        Channel::Dingtalk => {
            if !secret.is_empty() {
                let ts = now_ms.to_string();
                let sign = hmac_b64(secret.as_bytes(), format!("{ts}\n{secret}").as_bytes());
                url.query_pairs_mut().append_pair("timestamp", &ts).append_pair("sign", &sign);
            }
            // DingTalk joins single line breaks into one paragraph.
            let text = text.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
            json!({"msgtype": "markdown", "markdown": {"title": title, "text": format!("# {title}\n\n{text}")}})
        }
        Channel::Slack => {
            let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            let mrkdwn: Vec<String> = text
                .lines()
                .map(|l| match l.strip_prefix("## ") {
                    Some(h) => format!("*{}*", esc(h)),
                    None => esc(&bullet(l)),
                })
                .collect();
            // Header text is limited to 150 characters, section text to 3,000.
            let mut blocks = vec![json!({"type": "header", "text": {"type": "plain_text", "text": title.chars().take(150).collect::<String>()}})];
            blocks.extend(split(&mrkdwn.join("\n"), 2_900, 0).into_iter().filter(|p| !p.is_empty()).map(|p| json!({"type": "section", "text": {"type": "mrkdwn", "text": p}})));
            json!({"text": title, "blocks": blocks})
        }
        Channel::Email => bail!("e-mail has no webhook"),
    };
    Ok((url, body))
}

fn bullet(l: &str) -> String {
    match l.strip_prefix("- ") {
        Some(b) => format!("• {}", b.trim_start_matches("[ ] ").replacen("[x] ", "✓ ", 1)),
        None => l.to_string(),
    }
}

/// Plain-text body for an e-mail.
pub fn plain_text(m: &Message) -> String {
    m.parts.join("\n").lines().map(|l| bullet(l.trim_start_matches("## "))).collect::<Vec<_>>().join("\n")
}

#[derive(Debug)]
pub enum SendError {
    /// Network trouble or a rate limit: worth trying again.
    Retry(String),
    /// Wrong address, secret or content.
    Fatal(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (SendError::Retry(s) | SendError::Fatal(s)) = self;
        f.write_str(s)
    }
}

/// Reads the vendor's answer: Feishu and DingTalk report errors inside HTTP 200.
fn judge(channel: Channel, status: u16, body: &str) -> Result<(), SendError> {
    let short: String = body.chars().take(200).collect();
    if status == 429 || status >= 500 {
        return Err(SendError::Retry(format!("HTTP {status}: {short}")));
    }
    if !(200..300).contains(&status) {
        return Err(SendError::Fatal(format!("HTTP {status}: {short}")));
    }
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    // Codes meaning "too many requests".
    let (code, limited): (Option<i64>, &[i64]) = match channel {
        Channel::Feishu => (v["code"].as_i64().or(v["StatusCode"].as_i64()), &[9499, 11232]),
        Channel::Dingtalk => (v["errcode"].as_i64(), &[-1, 130101]),
        _ => return Ok(()),
    };
    match code {
        Some(0) => Ok(()),
        Some(c) if limited.contains(&c) => Err(SendError::Retry(short)),
        _ => Err(SendError::Fatal(short)),
    }
}

async fn post(http: &reqwest::Client, channel: Channel, hook: &Webhook, title: &str, text: &str) -> Result<(), SendError> {
    // Signed at send time: signatures expire, and a retry may come later.
    let (url, body) = request(channel, hook, title, text, chrono::Utc::now().timestamp_millis()).map_err(|e| SendError::Fatal(e.to_string()))?;
    // The address is a secret, so it must not appear in error messages.
    let net = |e: reqwest::Error| SendError::Retry(format!("network: {}", e.without_url()));
    let resp = http.post(url).json(&body).send().await.map_err(net)?;
    let status = resp.status().as_u16();
    judge(channel, status, &resp.text().await.map_err(net)?)
}

/// Retries after the first attempt.
pub const RETRIES: u32 = 3;

/// Runs `send` up to 1 + RETRIES times while the error is worth retrying,
/// waiting `base`, 2x, 4x in between. Returns the attempts made.
pub async fn with_retry<F, Fut>(base: Duration, mut send: F) -> (u32, Result<(), SendError>)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<(), SendError>>,
{
    let mut n = 0;
    loop {
        n += 1;
        match send().await {
            Err(SendError::Retry(_)) if n <= RETRIES => tokio::time::sleep(base * 2u32.pow(n - 1)).await,
            r => return (n, r),
        }
    }
}

/// Sends the parts not yet delivered, updating `m.sent`. Returns the attempts
/// made and the error that stopped it, if any. `on_part` runs after each
/// delivered part, to save how far it got.
pub async fn send(channel: Channel, hook: &Webhook, m: &mut Message, on_part: &mut (dyn FnMut(&Message) + Send)) -> (u32, Result<()>) {
    if let Err(e) = check_url(channel, &hook.url) {
        return (0, Err(e));
    }
    send_parts(channel, hook, m, Duration::from_secs(2), on_part).await
}

async fn send_parts(
    channel: Channel,
    hook: &Webhook,
    m: &mut Message,
    base: Duration,
    on_part: &mut (dyn FnMut(&Message) + Send),
) -> (u32, Result<()>) {
    // No redirects: the text goes to the checked host or nowhere.
    let http = match reqwest::Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).build() {
        Ok(c) => c,
        Err(e) => return (0, Err(e.into())),
    };
    let (total, mut attempts) = (m.parts.len(), 0);
    while m.sent < total {
        let title = if total > 1 { format!("{} ({}/{total})", m.title, m.sent + 1) } else { m.title.clone() };
        let text = &m.parts[m.sent];
        let (n, r) = with_retry(base, || post(&http, channel, hook, &title, text)).await;
        attempts += n;
        if let Err(e) = r {
            return (attempts, Err(anyhow!("{e}")));
        }
        m.sent += 1;
        on_part(m);
    }
    (attempts, Ok(()))
}

// ---------------------------------------------------------------- history

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub id: i64,
    pub meeting_id: String,
    pub channel: String,
    /// "sending", "sent" or "failed".
    pub status: String,
    pub attempts: i64,
    pub error: String,
    pub created_at: i64,
}

/// Starts a history entry; it stays "sending" if the app quits meanwhile.
pub fn log_start(db: &Db, meeting_id: &str, channel: Channel, m: &Message) -> Result<i64> {
    db.conn.execute(
        "INSERT INTO push_log(meeting_id,channel,status,payload,created_at) VALUES(?1,?2,'sending',?3,?4)",
        params![meeting_id, channel.as_str(), serde_json::to_string(m)?, chrono::Utc::now().timestamp_millis()],
    )?;
    Ok(db.conn.last_insert_rowid())
}

/// Saves the delivered parts, so a push cut off by a quit resumes after them.
pub fn log_progress(db: &Db, id: i64, m: &Message) -> Result<()> {
    db.conn.execute("UPDATE push_log SET payload=?2 WHERE id=?1", params![id, serde_json::to_string(m)?])?;
    Ok(())
}

pub fn log_finish(db: &Db, id: i64, attempts: u32, m: &Message, error: Option<&str>) -> Result<()> {
    db.conn.execute(
        "UPDATE push_log SET status=?2, attempts=attempts+?3, error=?4, payload=?5 WHERE id=?1",
        params![id, if error.is_some() { "failed" } else { "sent" }, attempts, error.unwrap_or(""), serde_json::to_string(m)?],
    )?;
    Ok(())
}

pub fn log_of(db: &Db, meeting_id: &str) -> Result<Vec<LogEntry>> {
    let mut st = db
        .conn
        .prepare("SELECT id,meeting_id,channel,status,attempts,error,created_at FROM push_log WHERE meeting_id=?1 ORDER BY id DESC LIMIT 50")?;
    let v = st
        .query_map([meeting_id], |r| {
            Ok(LogEntry {
                id: r.get(0)?,
                meeting_id: r.get(1)?,
                channel: r.get(2)?,
                status: r.get(3)?,
                attempts: r.get(4)?,
                error: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Takes a failed push for sending again: marks it "sending" and returns
/// (meeting, channel, message). None if it is not in the failed state.
pub fn log_retake(db: &Db, id: i64) -> Result<Option<(String, Channel, Message)>> {
    if db.conn.execute("UPDATE push_log SET status='sending' WHERE id=?1 AND status='failed'", [id])? == 0 {
        return Ok(None);
    }
    let (m, c, p): (String, String, String) =
        db.conn.query_row("SELECT meeting_id,channel,payload FROM push_log WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(Some((m, Channel::parse(&c).ok_or_else(|| anyhow!("unknown channel"))?, serde_json::from_str(&p)?)))
}

/// Startup: pushes cut off by a quit become "failed" so they can be sent again.
pub fn log_recover(db: &Db) -> Result<usize> {
    Ok(db.conn.execute("UPDATE push_log SET status='failed', error='interrupted' WHERE status='sending'", [])?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::sample_meeting;
    use crate::model::{ActionItem, EvidenceItem};
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    fn minutes() -> Minutes {
        Minutes {
            summary: "讨论了接口。".into(),
            decisions: vec![EvidenceItem { text: "采用方案B".into(), evidence: vec![3, 12] }],
            action_items: vec![ActionItem { task: "写文档 <v2>".into(), owner: "张伟".into(), due: String::new(), evidence: vec![2], done: false }],
            ..Default::default()
        }
    }

    #[test]
    fn only_official_https_hosts() {
        let ok = |c, u| check_url(c, u).is_ok();
        assert!(ok(Channel::Feishu, "https://open.feishu.cn/open-apis/bot/v2/hook/abc"));
        assert!(ok(Channel::Dingtalk, "https://oapi.dingtalk.com/robot/send?access_token=x"));
        assert!(ok(Channel::Slack, "https://hooks.slack.com/services/T/B/x"));
        for u in [
            "http://hooks.slack.com/services/T/B/x",
            "https://hooks.slack.com.evil.com/services/x",
            "https://evil.com/services/x",
            "https://hooks.slack.com@evil.com/services/x",
            "https://hooks.slack.com:8443/services/x",
            "https://hooks.slack.com/other",
            "https://127.0.0.1/services/x",
        ] {
            assert!(!ok(Channel::Slack, u), "{u}");
        }
        assert!(!ok(Channel::Feishu, "https://hooks.slack.com/services/T/B/x"));
    }

    #[test]
    fn message_has_minutes_only_and_no_line_numbers() {
        let d = Db::open_in_memory().unwrap();
        let m = message(&sample_meeting(&d), &minutes(), UiLang::Zh).unwrap();
        assert_eq!(m.title, "技术评审会");
        assert_eq!(m.parts.len(), 1);
        assert!(m.parts[0].contains("采用方案B") && !m.parts[0].contains("L0003"));
        let t = plain_text(&m);
        assert!(t.contains("• 采用方案B") && t.contains("• 写文档 <v2>（负责人：张伟）") && !t.contains("##"));
    }

    #[test]
    fn long_text_is_split_within_limits_and_complete() {
        let text = format!("{}\n{}\n尾", "短行\n".repeat(3000), "长".repeat(9000));
        let parts = split(&text, PART_BYTES, LINE_BYTES);
        assert!(parts.len() > 2 && parts.iter().all(|p| p.len() <= PART_BYTES));
        let only = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        assert_eq!(only(&parts.concat()), only(&text));
        let hook = |u: &str| Webhook { url: u.into(), secret: "s".into() };
        for (c, u) in [(Channel::Feishu, "https://open.feishu.cn/x"), (Channel::Dingtalk, "https://oapi.dingtalk.com/robot/send?access_token=x")] {
            for p in &parts {
                let n = serde_json::to_vec(&request(c, &hook(u), "标题", p, 0).unwrap().1).unwrap().len();
                assert!(n < 20_000, "{c:?} {n}");
            }
        }
        let (_, b) = request(Channel::Slack, &hook("https://hooks.slack.com/services/x"), "t", &parts[0], 0).unwrap();
        let blocks = b["blocks"].as_array().unwrap();
        assert!(blocks.len() <= 50 && blocks[1..].iter().all(|x| x["text"]["text"].as_str().unwrap().chars().count() <= 3000));
    }

    #[test]
    fn signatures_and_escaping() {
        let hook = Webhook { url: "https://oapi.dingtalk.com/robot/send?access_token=x".into(), secret: "SECabc".into() };
        let (u, _) = request(Channel::Dingtalk, &hook, "t", "x", 1_700_000_000_123).unwrap();
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["access_token"], "x");
        assert_eq!(q["timestamp"], "1700000000123");
        assert_eq!(q["sign"], hmac_b64(b"SECabc", b"1700000000123\nSECabc"));
        let (_, b) = request(Channel::Feishu, &hook, "t", "x", 1_700_000_000_123).unwrap();
        assert_eq!(b["timestamp"], "1700000000");
        assert_eq!(b["sign"], hmac_b64(b"1700000000\nSECabc", b""));
        // RFC 4231 test case 2.
        assert_eq!(hmac_b64(b"Jefe", b"what do ya want for nothing?"), "W9zBRr9gdU5qBCQmCJV1x1oAPwidJzmDnexYuWTsOEM=");
        let (_, b) = request(Channel::Slack, &hook, "t", "- [ ] a <b> & c", 0).unwrap();
        assert_eq!(b["blocks"][1]["text"]["text"], "• a &lt;b&gt; &amp; c");
    }

    /// Answers with the given (status, body) pairs in turn and keeps the requests.
    fn serve(answers: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/hook", l.local_addr().unwrap());
        let got = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        std::thread::spawn(move || {
            for ((status, body), s) in answers.into_iter().zip(l.incoming()) {
                let mut s = s.unwrap();
                s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
                let (mut buf, mut b) = (Vec::new(), [0u8; 4096]);
                while let Ok(n @ 1..) = s.read(&mut b) {
                    buf.extend_from_slice(&b[..n]);
                }
                g.lock().unwrap().push(String::from_utf8_lossy(&buf).into_owned());
                let _ = write!(s, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        (url, got)
    }

    #[tokio::test]
    async fn retries_rate_limits_and_resumes_after_the_sent_part() {
        let mut m = Message { title: "周会".into(), parts: vec!["一".into(), "二".into()], sent: 0 };
        // Part 1 passes after a rate limit; part 2 is refused for good.
        let (url, got) = serve(vec![(200, r#"{"code":11232,"msg":"too many"}"#), (200, r#"{"code":0}"#), (200, r#"{"code":19021,"msg":"sign match fail"}"#)]);
        let hook = Webhook { url, secret: String::new() };
        let ms = Duration::from_millis(1);
        let mut saved = Vec::new();
        let (n, r) = send_parts(Channel::Feishu, &hook, &mut m, ms, &mut |m| saved.push(m.sent)).await;
        assert_eq!(saved, [1]);
        assert_eq!((n, m.sent), (3, 1));
        assert!(r.unwrap_err().to_string().contains("sign match fail"));
        assert!(got.lock().unwrap()[2].contains("(2/2)"));
        // Sending again starts at part 2.
        let (url, got) = serve(vec![(200, r#"{"code":0}"#)]);
        let (n, r) = send_parts(Channel::Feishu, &Webhook { url, secret: String::new() }, &mut m, ms, &mut |_| {}).await;
        assert!(r.is_ok() && (n, m.sent) == (1, 2) && got.lock().unwrap()[0].contains('二'));
    }

    #[tokio::test]
    async fn gives_up_after_three_retries_without_leaking_the_address() {
        let mut m = Message { title: "t".into(), parts: vec!["x".into()], sent: 0 };
        let hook = Webhook { url: "http://127.0.0.1:9/secret-token".into(), secret: String::new() };
        let (n, r) = send_parts(Channel::Slack, &hook, &mut m, Duration::from_millis(1), &mut |_| {}).await;
        assert_eq!((n, m.sent), (4, 0));
        assert!(!r.unwrap_err().to_string().contains("secret-token"));
        let (n, r) = send(Channel::Slack, &hook, &mut m, &mut |_| {}).await;
        assert!(n == 0 && r.is_err());
    }

    #[test]
    fn failed_pushes_can_be_taken_again_once() {
        let d = Db::open_in_memory().unwrap();
        let mt = sample_meeting(&d);
        let m = message(&mt, &minutes(), UiLang::Zh).unwrap();
        let id = log_start(&d, &mt.id, Channel::Slack, &m).unwrap();
        assert!(log_retake(&d, id).unwrap().is_none());
        log_finish(&d, id, 4, &m, Some("network")).unwrap();
        assert_eq!(log_retake(&d, id).unwrap().unwrap(), (mt.id.clone(), Channel::Slack, m.clone()));
        assert!(log_retake(&d, id).unwrap().is_none());
        // Quit after one delivered part: it is not sent again.
        log_progress(&d, id, &Message { sent: 1, ..m.clone() }).unwrap();
        assert_eq!(log_recover(&d).unwrap(), 1);
        assert_eq!(log_retake(&d, id).unwrap().unwrap().2.sent, 1);
        log_finish(&d, id, 1, &m, None).unwrap();
        let l = log_of(&d, &mt.id).unwrap();
        assert_eq!((l[0].status.as_str(), l[0].attempts), ("sent", 5));
        d.delete_meeting(&mt.id).unwrap();
        assert!(log_of(&d, &mt.id).unwrap().is_empty());
    }
}
