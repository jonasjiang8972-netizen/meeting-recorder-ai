//! Redaction middleware (product PRD 7 / architecture PRD 4.5).
//! Sensitive entities are swapped for placeholders before text leaves the
//! machine and restored locally afterwards. The mapping lives in memory only.
//! `Redacting` wraps the LLM client, so every feature's calls go through it.

use crate::llm::{ChatRequest, LlmClient, Usage};
use anyhow::Result;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;
use std::sync::Mutex;

static EMAIL: Lazy<Regex> = Lazy::new(|| Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap());
// Phone numbers: CN mobile, JP mobile/landline, generic international.
static PHONE: Lazy<Regex> = Lazy::new(|| {
    // The country code needs a "+" (or is 86): otherwise the line number in
    // "L0012 13812345678" would be taken for one.
    Regex::new(r"(\+\d{1,3}[-\s]?|\b86[-\s]?)?(1[3-9]\d[-\s]?\d{4}[-\s]?\d{4}|0\d{1,4}-\d{1,4}-\d{3,4}|\d{3,4}-\d{3,4}-\d{4})").unwrap()
});
// Money: ¥1,200 / 1200万元 / 300万円 / $5k / 5,000 USD
static MONEY: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"([¥$￥€]\s?\d[\d,]*(\.\d+)?\s?[kKmM万亿億]?)|(\d[\d,]*(\.\d+)?\s?(万|亿|億|千)?\s?(元|円|美元|美金|ドル|USD|JPY|CNY|RMB))").unwrap()
});

#[derive(Debug, Default, Clone)]
pub struct RedactOptions {
    pub emails: bool,
    pub phones: bool,
    pub money: bool,
    /// Person names, customer names, project code names… supplied by the user.
    pub custom: Vec<String>,
}

impl RedactOptions {
    pub fn all(custom: Vec<String>) -> Self {
        Self { emails: true, phones: true, money: true, custom }
    }
}

#[derive(Debug, Default)]
pub struct Redactor {
    forward: HashMap<String, String>,
    back: HashMap<String, String>,
    counters: HashMap<&'static str, usize>,
}

impl Redactor {
    pub fn new() -> Self {
        Self::default()
    }

    fn placeholder(&mut self, kind: &'static str, value: &str) -> String {
        if let Some(p) = self.forward.get(value) {
            return p.clone();
        }
        let n = self.counters.entry(kind).or_insert(0);
        *n += 1;
        let p = format!("⟦{kind}{n}⟧");
        self.forward.insert(value.to_string(), p.clone());
        self.back.insert(p.clone(), value.to_string());
        p
    }

    /// Replaces what `find` matches in the text pieces that are not placeholders yet.
    fn pass(&mut self, pieces: Vec<Piece>, kind: &'static str, find: impl Fn(&str) -> Vec<(usize, usize)>) -> Vec<Piece> {
        let mut out = Vec::with_capacity(pieces.len());
        for p in pieces {
            let Piece::Text(t) = p else {
                out.push(p);
                continue;
            };
            let mut at = 0;
            for (a, b) in find(&t) {
                if a > at {
                    out.push(Piece::Text(t[at..a].to_string()));
                }
                out.push(Piece::Hidden(self.placeholder(kind, &t[a..b])));
                at = b;
            }
            if at < t.len() {
                out.push(Piece::Text(t[at..].to_string()));
            }
        }
        out
    }

    pub fn redact(&mut self, text: &str, opt: &RedactOptions) -> String {
        let mut pieces = vec![Piece::Text(text.to_string())];
        if opt.emails {
            pieces = self.pass(pieces, "E", |t| EMAIL.find_iter(t).map(|m| (m.start(), m.end())).collect());
        }
        let mut custom: Vec<&str> = opt.custom.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        custom.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        for c in custom {
            pieces = self.pass(pieces, "N", |t| t.match_indices(c).map(|(i, m)| (i, i + m.len())).collect());
        }
        if opt.phones {
            pieces = self.pass(pieces, "T", |t| PHONE.find_iter(t).map(|m| (m.start(), m.end())).collect());
        }
        if opt.money {
            pieces = self.pass(pieces, "M", |t| {
                // "L0012 元…" is a line number, not an amount.
                MONEY.find_iter(t).filter(|m| !t[..m.start()].ends_with('L')).map(|m| (m.start(), m.end())).collect()
            });
        }
        pieces
            .into_iter()
            .map(|p| match p {
                Piece::Text(s) | Piece::Hidden(s) => s,
            })
            .collect()
    }

    pub fn restore(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (p, v) in &self.back {
            if out.contains(p.as_str()) {
                out = out.replace(p.as_str(), v);
            }
        }
        out
    }

    /// `restore` for a JSON document: values are escaped, so a quote in one
    /// cannot break the answer.
    pub fn restore_json(&self, json: &str) -> String {
        let mut out = json.to_string();
        for (p, v) in &self.back {
            if out.contains(p.as_str()) {
                let quoted = serde_json::Value::from(v.as_str()).to_string();
                out = out.replace(p.as_str(), &quoted[1..quoted.len() - 1]);
            }
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.back.is_empty()
    }
}

enum Piece {
    Text(String),
    Hidden(String),
}

/// Added to the system prompt when a request contains placeholders.
const PLACEHOLDER_NOTE: &str = "\n\nTokens such as ⟦N1⟧, ⟦T1⟧, ⟦E1⟧ or ⟦M1⟧ stand for hidden names, phone numbers, e-mail addresses and amounts. Copy them unchanged, brackets included, wherever that value belongs.";

/// Hides sensitive text from the provider in every call and puts it back into
/// the answer (PRD 5.15 W7). With `opt` None requests pass through unchanged.
pub struct Redacting<C> {
    pub inner: C,
    opt: Option<RedactOptions>,
    map: Mutex<Redactor>,
}

impl<C> Redacting<C> {
    pub fn new(inner: C, opt: Option<RedactOptions>) -> Self {
        Self { inner, opt, map: Mutex::new(Redactor::new()) }
    }
}

#[async_trait::async_trait]
impl<C: LlmClient> LlmClient for Redacting<C> {
    async fn chat_json(&self, req: &ChatRequest) -> Result<(String, Usage)> {
        let Some(opt) = &self.opt else { return self.inner.chat_json(req).await };
        let mut hidden = req.clone();
        {
            let mut m = self.map.lock().unwrap();
            hidden.system = m.redact(&req.system, opt);
            hidden.user = m.redact(&req.user, opt);
        }
        if hidden.system.contains('⟦') || hidden.user.contains('⟦') {
            hidden.system.push_str(PLACEHOLDER_NOTE);
        }
        let (raw, usage) = self.inner.chat_json(&hidden).await?;
        Ok((self.map.lock().unwrap().restore_json(&raw), usage))
    }

    fn provider_name(&self) -> String {
        self.inner.provider_name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut r = Redactor::new();
        let opt = RedactOptions::all(vec!["华为".into(), "山田太郎".into()]);
        let src = "请联系山田太郎 yamada@example.co.jp 或 13812345678，华为报价 120万元";
        let red = r.redact(src, &opt);
        assert!(!red.contains("山田太郎"));
        assert!(!red.contains("example.co.jp"));
        assert!(!red.contains("13812345678"));
        assert!(!red.contains("120万元"));
        assert_eq!(r.restore(&red), src);
    }

    #[test]
    fn stable_placeholders() {
        let mut r = Redactor::new();
        let opt = RedactOptions::all(vec!["ACME".into()]);
        let a = r.redact("ACME", &opt);
        let b = r.redact("ACME again", &opt);
        assert!(b.starts_with(&a));
    }

    #[test]
    fn hides_whole_amounts_and_keeps_line_numbers() {
        let mut r = Redactor::new();
        let opt = RedactOptions::all(vec!["E".into(), "john".into()]);
        // "20元" inside "120元", a custom word inside an address or a placeholder.
        let src = "L0012 13812345678 付20元和120元\nL0013 090-1234-5678\nL0014 元旦 john@corp.com 138 1234 5678 +86 13912345678";
        let red = r.redact(src, &opt);
        for l in ["L0012 ⟦", "L0013 ⟦", "L0014 元旦 ⟦"] {
            assert!(red.contains(l), "{red}");
        }
        for s in ["138", "139", "090", "20", "corp", "+86"] {
            assert!(!red.contains(s), "{s}: {red}");
        }
        assert_eq!(r.restore(&red), src);
    }

    #[tokio::test]
    async fn every_call_is_redacted_and_restored() {
        let mock = crate::llm::mock::MockLlm::new(vec![r#"{"a":"⟦N1⟧ paid ⟦M1⟧, call ⟦T1⟧"}"#, r#"{"a":"⟦N1⟧"}"#]);
        let c = Redacting::new(mock, Some(RedactOptions::all(vec!["Li \"Leo\" Wei".into()])));
        let req = ChatRequest {
            model: "m".into(),
            system: "Focus on Li \"Leo\" Wei".into(),
            user: "Li \"Leo\" Wei 付了 120万元，电话 13812345678".into(),
            temperature: 0.0,
            disable_thinking: true,
        };
        let v: serde_json::Value = serde_json::from_str(&c.chat_json(&req).await.unwrap().0).unwrap();
        assert_eq!(v["a"], "Li \"Leo\" Wei paid 120万元, call 13812345678");
        let sent = c.inner.requests.lock().unwrap()[0].clone();
        let all = format!("{}{}", sent.system, sent.user);
        assert!(!all.contains("Leo") && !all.contains("120") && !all.contains("138"), "{all}");
        assert!(sent.system.contains("Copy them unchanged"));

        let mock = crate::llm::mock::MockLlm::new(vec!["{}"]);
        let off = Redacting::new(mock, None);
        off.chat_json(&req).await.unwrap();
        assert_eq!(off.inner.requests.lock().unwrap()[0].user, req.user);
    }
}
