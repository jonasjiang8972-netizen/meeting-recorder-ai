//! Refine stage: patch-only correction (architecture PRD 7.2).
//!
//! The model returns a list of edits, never a rewritten transcript. Each
//! patch is validated locally and dropped if any rule fails:
//! 1. `line` must be editable in this chunk.
//! 2. `from` must occur verbatim in that line.
//! 3. A length ratio beyond 3x between `from` and `to` is a rewrite → dropped.
//! 4. No whole-line deletion, no new lines.

use crate::chunk::Chunk;
use crate::dict::Term;
use crate::model::Segment;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Patch {
    pub line: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
struct PatchEnvelope {
    #[serde(default)]
    patches: Vec<Patch>,
}

pub const MAX_LEN_RATIO: f64 = 3.0;

pub fn system_prompt() -> &'static str {
    r#"You are a transcript proofreader for business meetings (Chinese, Japanese, English, often mixed).
Fix only speech-recognition errors: misheard industry terms, homophones, wrong names of products or companies, broken numbers.
Rules:
- Do NOT rewrite, polish, summarize, translate or reorder anything.
- Lines inside <context readonly> are for reference only; never patch them.
- Each patch replaces an exact substring ("from") of one line with "to". "from" must be copied verbatim from that line.
- Prefer the glossary spelling when a phrase is a plausible mis-recognition of a glossary term.
- If you are not confident, do not patch.
Return JSON only: {"patches":[{"line":"L0012","from":"...","to":"...","reason":"..."}]}. Return {"patches":[]} if nothing needs fixing."#
}

pub fn user_prompt(chunk: &Chunk, glossary: &[&Term]) -> String {
    let mut s = String::from("Glossary (term ⇐ common mis-recognitions):\n");
    for t in glossary {
        if t.aliases.is_empty() {
            s.push_str(&format!("- {}\n", t.term));
        } else {
            s.push_str(&format!("- {} ⇐ {}\n", t.term, t.aliases.join(" / ")));
        }
    }
    s.push_str("\nTranscript:\n");
    s.push_str(&chunk.text);
    s
}

pub fn parse_patches(json: &str) -> anyhow::Result<Vec<Patch>> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    if v.is_array() {
        return Ok(serde_json::from_value(v)?);
    }
    Ok(serde_json::from_value::<PatchEnvelope>(v)?.patches)
}

pub fn parse_line_no(s: &str) -> Option<i64> {
    s.trim().trim_start_matches(['L', 'l']).parse().ok()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidPatch {
    pub line_no: i64,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Rejection {
    NotEditable,
    FromNotFound,
    Rewrite,
    DeletesLine,
    NoOp,
}

pub fn validate(
    patches: &[Patch],
    chunk: &Chunk,
    by_line: &HashMap<i64, &Segment>,
) -> (Vec<ValidPatch>, Vec<(Patch, Rejection)>) {
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for p in patches {
        let Some(n) = parse_line_no(&p.line) else {
            bad.push((p.clone(), Rejection::NotEditable));
            continue;
        };
        if !chunk.editable.contains(&n) {
            bad.push((p.clone(), Rejection::NotEditable));
            continue;
        }
        let Some(seg) = by_line.get(&n) else {
            bad.push((p.clone(), Rejection::NotEditable));
            continue;
        };
        if p.from.is_empty() || !seg.text_final.contains(&p.from) {
            bad.push((p.clone(), Rejection::FromNotFound));
            continue;
        }
        if p.from == p.to {
            bad.push((p.clone(), Rejection::NoOp));
            continue;
        }
        if p.to.trim().is_empty() || p.from.trim() == seg.text_final.trim() && p.to.trim().is_empty() {
            bad.push((p.clone(), Rejection::DeletesLine));
            continue;
        }
        let a = p.from.chars().count().max(1) as f64;
        let b = p.to.chars().count().max(1) as f64;
        if a / b > MAX_LEN_RATIO || b / a > MAX_LEN_RATIO || p.to.contains('\n') {
            bad.push((p.clone(), Rejection::Rewrite));
            continue;
        }
        ok.push(ValidPatch { line_no: n, from: p.from.clone(), to: p.to.clone() });
    }
    (ok, bad)
}

/// Applies a patch to a line; first occurrence only.
pub fn apply_to(text: &str, from: &str, to: &str) -> String {
    text.replacen(from, to, 1)
}

/// Recomputes a segment's final text from its raw text and the list of
/// corrections still in "applied" state, in insertion order. Used for undo.
pub fn rebuild_final(raw: &str, applied: &[(String, String)]) -> String {
    let mut t = raw.to_string();
    for (from, to) in applied {
        if t.contains(from.as_str()) {
            t = apply_to(&t, from, to);
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::make_chunks;
    use crate::model::{TrackKind, UiLang};

    fn seg(n: i64, text: &str) -> Segment {
        Segment {
            id: n,
            meeting_id: "m".into(),
            line_no: n,
            track_kind: TrackKind::Mic,
            speaker_id: None,
            start_ms: n * 1000,
            end_ms: n * 1000 + 900,
            lang: "zh".into(),
            text_raw: text.into(),
            text_final: text.into(),
            asr_engine: "t".into(),
        }
    }

    #[test]
    fn validation_rules() {
        let segs = vec![seg(1, "我们用酷伯内踢斯部署"), seg(2, "下周交付")];
        let chunks = make_chunks(&segs, 4000, UiLang::Zh);
        let by_line: HashMap<i64, &Segment> = segs.iter().map(|s| (s.line_no, s)).collect();
        let patches = vec![
            Patch { line: "L0001".into(), from: "酷伯内踢斯".into(), to: "Kubernetes".into(), reason: String::new() },
            Patch { line: "L0009".into(), from: "x".into(), to: "y".into(), reason: String::new() },
            Patch { line: "L0002".into(), from: "下下周".into(), to: "下周".into(), reason: String::new() },
            Patch { line: "L0002".into(), from: "下周".into(), to: "下周一之前务必完成全部交付并通知客户".into(), reason: String::new() },
            Patch { line: "L0002".into(), from: "下周交付".into(), to: "".into(), reason: String::new() },
        ];
        let (ok, bad) = validate(&patches, &chunks[0], &by_line);
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].to, "Kubernetes");
        let kinds: Vec<Rejection> = bad.into_iter().map(|b| b.1).collect();
        assert_eq!(kinds, vec![Rejection::NotEditable, Rejection::FromNotFound, Rejection::Rewrite, Rejection::DeletesLine]);
    }

    #[test]
    fn parse_both_shapes() {
        assert_eq!(parse_patches(r#"{"patches":[{"line":"L1","from":"a","to":"b"}]}"#).unwrap().len(), 1);
        assert_eq!(parse_patches(r#"[{"line":"L1","from":"a","to":"b"}]"#).unwrap().len(), 1);
    }

    #[test]
    fn undo_rebuild() {
        let t = rebuild_final("a b c", &[("a".into(), "A".into()), ("c".into(), "C".into())]);
        assert_eq!(t, "A b C");
    }
}
