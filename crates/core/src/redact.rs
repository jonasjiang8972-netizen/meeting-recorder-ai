//! Redaction middleware (product PRD 7 / architecture PRD 4.5).
//! Sensitive entities are swapped for placeholders before text leaves the
//! machine and restored locally afterwards. The mapping lives in memory only.

use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;

static EMAIL: Lazy<Regex> = Lazy::new(|| Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap());
// Phone numbers: CN mobile, JP mobile/landline, generic international.
static PHONE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(\+?\d{1,3}[-\s]?)?(1[3-9]\d{9}|0\d{1,4}-\d{1,4}-\d{3,4}|\d{3,4}-\d{3,4}-\d{4})").unwrap()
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

    pub fn redact(&mut self, text: &str, opt: &RedactOptions) -> String {
        let mut out = text.to_string();
        let mut custom: Vec<&String> = opt.custom.iter().filter(|s| !s.trim().is_empty()).collect();
        custom.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        for c in custom {
            if out.contains(c.as_str()) {
                let p = self.placeholder("N", c);
                out = out.replace(c.as_str(), &p);
            }
        }
        let rules: [(&Lazy<Regex>, &'static str, bool); 3] =
            [(&EMAIL, "E", opt.emails), (&PHONE, "T", opt.phones), (&MONEY, "M", opt.money)];
        for (re, kind, on) in rules {
            if !on {
                continue;
            }
            let found: Vec<String> = re.find_iter(&out).map(|m| m.as_str().to_string()).collect();
            for f in found {
                let p = self.placeholder(kind, &f);
                out = out.replace(&f, &p);
            }
        }
        out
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

    pub fn is_empty(&self) -> bool {
        self.back.is_empty()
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
}
