//! Industry glossary (product PRD 5.3, architecture PRD 4.4).
//!
//! * Deterministic, zero-cost replacement: a known mis-recognition (alias)
//!   found verbatim in a line is replaced with the canonical term and recorded
//!   as a `source=dict` correction.
//! * Per-chunk term selection: only glossary entries relevant to a chunk go
//!   into the LLM prompt, never the whole glossary.
//! * Import from txt / csv (F-21).

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Term {
    pub id: String,
    pub domain_id: String,
    pub term: String,
    /// Common mis-recognitions, e.g. "瀑布流" for "瀑布模型".
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub lang: String,
    #[serde(default = "one")]
    pub weight: f64,
    #[serde(default)]
    pub note: String,
    /// builtin / import / learned
    #[serde(default = "import_src")]
    pub source: String,
    #[serde(default)]
    pub source_url: String,
}

fn one() -> f64 {
    1.0
}
fn import_src() -> String {
    "import".into()
}

/// A dictionary replacement applied to one line.
#[derive(Debug, Clone, PartialEq)]
pub struct DictHit {
    pub from: String,
    pub to: String,
    pub term_id: String,
}

pub struct Glossary {
    terms: Vec<Term>,
    /// (alias, term index), longest alias first so longer matches win.
    aliases: Vec<(String, usize)>,
}

impl Glossary {
    pub fn new(terms: Vec<Term>) -> Self {
        let mut aliases: Vec<(String, usize)> = terms
            .iter()
            .enumerate()
            .flat_map(|(i, t)| {
                t.aliases
                    .iter()
                    .filter(|a| !a.trim().is_empty() && **a != t.term)
                    .map(move |a| (a.clone(), i))
            })
            .collect();
        aliases.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()));
        Self { terms, aliases }
    }

    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    pub fn len(&self) -> usize {
        self.terms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Applies alias → term replacements. Returns the new text and hits.
    /// A region already replaced is not touched again.
    pub fn apply(&self, text: &str) -> (String, Vec<DictHit>) {
        let mut out = text.to_string();
        let mut hits = Vec::new();
        for (alias, idx) in &self.aliases {
            let term = &self.terms[*idx];
            // Skip if the canonical term already appears where the alias would match
            // (alias is a substring of the term, e.g. alias "K8" term "K8s").
            if term.term.contains(alias.as_str()) && out.contains(term.term.as_str()) {
                continue;
            }
            if is_ascii_word(alias) {
                let replaced = replace_ascii_word(&out, alias, &term.term);
                if replaced != out {
                    out = replaced;
                    hits.push(DictHit { from: alias.clone(), to: term.term.clone(), term_id: term.id.clone() });
                }
            } else if out.contains(alias.as_str()) {
                out = out.replace(alias.as_str(), &term.term);
                hits.push(DictHit { from: alias.clone(), to: term.term.clone(), term_id: term.id.clone() });
            }
        }
        (out, hits)
    }

    /// Picks the glossary entries relevant to `chunk_text` for the prompt:
    /// exact term / alias hits, then fuzzy hits (edit distance for Latin
    /// words), then fills up with the highest-weight entries until `budget`.
    pub fn select_for_chunk(&self, chunk_text: &str, budget: usize) -> Vec<&Term> {
        let lower = chunk_text.to_lowercase();
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.len() >= 4)
            .collect();
        let mut scored: Vec<(f64, usize)> = Vec::new();
        for (i, t) in self.terms.iter().enumerate() {
            let tl = t.term.to_lowercase();
            let mut score = 0.0;
            if lower.contains(&tl) {
                score = 3.0;
            } else if t.aliases.iter().any(|a| !a.is_empty() && lower.contains(&a.to_lowercase())) {
                score = 4.0;
            } else if is_ascii_word(&t.term) && t.term.len() >= 4 {
                if words.iter().any(|w| levenshtein(w, &tl) <= max_edits(tl.len())) {
                    score = 2.0;
                }
            } else if shares_bigram(&lower, &tl) {
                score = 1.0;
            }
            if score > 0.0 {
                scored.push((score * t.weight, i));
            }
        }
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut picked: Vec<usize> = scored.into_iter().map(|(_, i)| i).take(budget).collect();
        if picked.len() < budget.min(10) {
            // A few high-weight entries as general context.
            let mut by_weight: Vec<usize> = (0..self.terms.len()).filter(|i| !picked.contains(i)).collect();
            by_weight.sort_by(|a, b| {
                self.terms[*b].weight.partial_cmp(&self.terms[*a].weight).unwrap_or(std::cmp::Ordering::Equal)
            });
            for i in by_weight.into_iter().take(budget.min(10) - picked.len()) {
                if self.terms[i].weight > 1.0 {
                    picked.push(i);
                }
            }
        }
        picked.into_iter().map(|i| &self.terms[i]).collect()
    }
}

fn max_edits(len: usize) -> usize {
    if len >= 8 {
        2
    } else {
        1
    }
}

fn is_ascii_word(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii())
}

fn replace_ascii_word(text: &str, alias: &str, to: &str) -> String {
    // Whole-word, case-insensitive replacement for Latin script.
    let pat = format!(r"(?i)\b{}\b", regex::escape(alias));
    match regex::Regex::new(&pat) {
        Ok(re) => re.replace_all(text, regex::NoExpand(to)).into_owned(),
        Err(_) => text.to_string(),
    }
}

/// CJK fuzzy match: does the chunk contain any 2-char window of the term?
/// Cheap stand-in for pinyin / kana reading matching (TODO: real phonetic match).
fn shares_bigram(text: &str, term: &str) -> bool {
    let chars: Vec<char> = term.chars().collect();
    if chars.len() < 3 || chars.iter().all(|c| c.is_ascii()) {
        return false;
    }
    let hits = chars
        .windows(2)
        .filter(|w| text.contains(&w.iter().collect::<String>()))
        .count();
    hits * 2 >= chars.len() - 1
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Imports a glossary file. CSV columns (header optional):
/// `term, aliases, lang, note, source_url` — aliases separated by `|` or `;`.
/// TXT: one term per line, optionally `term<TAB>alias1|alias2`.
pub fn import_terms(content: &str, domain_id: &str, is_csv: bool) -> Result<Vec<Term>> {
    let mut out = Vec::new();
    let mk = |term: &str, aliases: &str, lang: &str, note: &str, url: &str, n: usize| Term {
        id: format!("{domain_id}:{}:{n}", uuid::Uuid::new_v4().simple()),
        domain_id: domain_id.to_string(),
        term: term.trim().to_string(),
        aliases: aliases
            .split(['|', ';', '；'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        lang: lang.trim().to_string(),
        weight: 1.0,
        note: note.trim().to_string(),
        source: "import".into(),
        source_url: url.trim().to_string(),
    };
    if is_csv {
        let mut rdr = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(content.as_bytes());
        for (n, rec) in rdr.records().enumerate() {
            let rec = rec?;
            let get = |i: usize| rec.get(i).unwrap_or("");
            let first = get(0).trim();
            if first.is_empty() || (n == 0 && (first.eq_ignore_ascii_case("term") || first == "术语" || first == "用語")) {
                continue;
            }
            out.push(mk(first, get(1), get(2), get(3), get(4), n));
        }
    } else {
        for (n, line) in content.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(2, '\t');
            let term = parts.next().unwrap_or("");
            let aliases = parts.next().unwrap_or("");
            out.push(mk(term, aliases, "", "", "", n));
        }
    }
    if out.is_empty() {
        bail!("no terms found");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(term: &str, aliases: &[&str]) -> Term {
        Term {
            id: term.into(),
            domain_id: "d".into(),
            term: term.into(),
            aliases: aliases.iter().map(|s| s.to_string()).collect(),
            lang: String::new(),
            weight: 1.0,
            note: String::new(),
            source: "builtin".into(),
            source_url: String::new(),
        }
    }

    #[test]
    fn replaces_aliases() {
        let g = Glossary::new(vec![t("Kubernetes", &["酷伯内踢斯", "cube netes"]), t("SLA", &["S L A"])]);
        let (out, hits) = g.apply("我们的酷伯内踢斯集群要满足 S L A");
        assert_eq!(out, "我们的Kubernetes集群要满足 SLA");
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn ascii_whole_word_only() {
        let g = Glossary::new(vec![t("PoC", &["pock"])]);
        assert_eq!(g.apply("a pock test").0, "a PoC test");
        assert_eq!(g.apply("apocket").0, "apocket");
    }

    #[test]
    fn selects_relevant() {
        let g = Glossary::new(vec![t("Kubernetes", &[]), t("瀑布模型", &[]), t("SLA", &[])]);
        let sel = g.select_for_chunk("we deploy on kubernets today", 5);
        assert_eq!(sel[0].term, "Kubernetes");
        let sel = g.select_for_chunk("采用瀑布模式开发", 5);
        assert!(sel.iter().any(|t| t.term == "瀑布模型"));
    }

    #[test]
    fn import_csv() {
        let csv = "term,aliases,lang,note,source_url\n需求规格说明书,需求规格书|SRS,zh,,https://example.org\n";
        let v = import_terms(csv, "it", true).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].aliases, vec!["需求规格书", "SRS"]);
        assert_eq!(v[0].source_url, "https://example.org");
    }

    #[test]
    fn import_10k_fast() {
        let mut s = String::new();
        for i in 0..10_000 {
            s.push_str(&format!("term{i},alias{i},en,,\n"));
        }
        let start = std::time::Instant::now();
        let v = import_terms(&s, "x", true).unwrap();
        assert_eq!(v.len(), 10_000);
        assert!(start.elapsed().as_secs_f64() < 5.0);
    }
}
