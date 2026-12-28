//! Minutes by a small on-device model (product PRD 5.13 V2, architecture 4.14).
//!
//! A 2B model cannot hold a whole meeting, so it only does two small jobs:
//! pull items out of ~1,500-token pieces, each with the lines that support it,
//! and write the final summary. Checking evidence, merging duplicates and
//! limiting counts is plain code here. The model itself is behind
//! `LocalModel`, so this is tested without one.

use serde::{Deserialize, Serialize};
use crate::chunk::make_chunks;
use crate::llm::strip_code_fence;
use crate::model::{ActionItem, EvidenceItem, Minutes, Segment, UiLang, OWNER_TBD};
use crate::summarize::{Partial, Validator};
use anyhow::{bail, Result};

/// Transcript tokens per piece; with prompt and answer this fits a 4,096 context.
pub const CHUNK_TOKENS: usize = 1_500;
const MAP_OUT: usize = 900;
const SUMMARY_OUT: usize = 500;
/// Items kept per list, so an over-eager model cannot flood the minutes.
const MAX_ITEMS: usize = 15;

pub struct LocalRequest<'a> {
    pub system: &'a str,
    pub user: &'a str,
    /// JSON schema the answer must follow; None for free text.
    pub schema: Option<&'a str>,
    pub max_tokens: usize,
}

pub trait LocalModel {
    fn generate(&mut self, req: &LocalRequest) -> Result<String>;
}

/// Bounded lists and strings: a small model that starts repeating itself
/// still closes its JSON.
pub const MAP_SCHEMA: &str = r##"{
"type":"object","additionalProperties":false,
"required":["points","decisions","action_items","risks","open_questions"],
"properties":{
 "points":{"type":"array","maxItems":4,"items":{"$ref":"#/$defs/item"}},
 "decisions":{"type":"array","maxItems":3,"items":{"$ref":"#/$defs/item"}},
 "action_items":{"type":"array","maxItems":4,"items":{"type":"object","additionalProperties":false,
  "required":["task","owner","due","evidence"],
  "properties":{"task":{"type":"string","maxLength":120},"owner":{"type":"string","maxLength":20},"due":{"type":"string","maxLength":30},"evidence":{"$ref":"#/$defs/lines"}}}},
 "risks":{"type":"array","maxItems":3,"items":{"$ref":"#/$defs/item"}},
 "open_questions":{"type":"array","maxItems":3,"items":{"$ref":"#/$defs/item"}}},
"$defs":{
 "lines":{"type":"array","minItems":1,"maxItems":3,"items":{"type":"integer","minimum":1,"maximum":99999}},
 "item":{"type":"object","additionalProperties":false,"required":["text","evidence"],
  "properties":{"text":{"type":"string","maxLength":120},"evidence":{"$ref":"#/$defs/lines"}}}}}"##;

fn lang_name(segments: &[Segment], ui: UiLang) -> &'static str {
    // The meeting's own language, by letters; the UI language when unclear.
    let (mut kana, mut han, mut hangul, mut latin) = (0usize, 0usize, 0usize, 0usize);
    for c in segments.iter().flat_map(|s| s.text_final.chars()) {
        match c {
            '\u{3040}'..='\u{30ff}' => kana += 1,
            '\u{4e00}'..='\u{9fff}' => han += 1,
            '\u{ac00}'..='\u{d7a3}' => hangul += 1,
            'a'..='z' | 'A'..='Z' => latin += 1,
            _ => {}
        }
    }
    let cjk = kana + han + hangul;
    // A Latin word is about five letters, a CJK word about two.
    if latin / 5 > cjk / 2 {
        return "English";
    }
    if hangul > kana + han {
        return "Korean";
    }
    if kana * 5 > han && kana > 0 {
        return "Japanese";
    }
    if han > 0 {
        return "Simplified Chinese";
    }
    match ui {
        UiLang::Zh => "Simplified Chinese",
        UiLang::Ja => "Japanese",
        UiLang::En => "English",
    }
}

fn map_prompt(lang: &str) -> String {
    format!(
        "You take meeting minutes. The transcript lines look like `L0012 [time] [speaker] text`.\n\
         Extract only what is said in the lines:\n\
         - points: the main topics and facts\n\
         - decisions: what was agreed\n\
         - action_items: a task somebody will do, who (owner) and when (due); leave owner or due empty if not said\n\
         - risks: problems or dangers mentioned\n\
         - open_questions: questions left without an answer\n\
         \"evidence\" lists the line numbers as integers (L0012 is 12). Leave a list empty when nothing fits; never guess.\n\
         One short sentence per item, written in {lang}. Do not copy lines marked <context readonly>."
    )
}

/// Bigram overlap (Dice) of two sentences, ignoring punctuation.
fn similarity(a: &str, b: &str) -> f32 {
    let grams = |s: &str| {
        let c: Vec<char> = s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let mut v: Vec<(char, char)> = c.windows(2).map(|w| (w[0], w[1])).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let (x, y) = (grams(a), grams(b));
    if x.is_empty() || y.is_empty() {
        return if a.trim() == b.trim() { 1.0 } else { 0.0 };
    }
    let common = x.iter().filter(|g| y.binary_search(g).is_ok()).count();
    2.0 * common as f32 / (x.len() + y.len()) as f32
}

const SAME: f32 = 0.7;

fn join_lines(a: &mut Vec<i64>, b: &[i64]) {
    a.extend(b);
    a.sort_unstable();
    a.dedup();
}

fn merge_items(items: Vec<EvidenceItem>) -> Vec<EvidenceItem> {
    let mut out: Vec<EvidenceItem> = Vec::new();
    for i in items {
        match out.iter_mut().find(|o| similarity(&o.text, &i.text) >= SAME) {
            Some(o) => join_lines(&mut o.evidence, &i.evidence),
            None => out.push(i),
        }
    }
    out.truncate(MAX_ITEMS);
    out
}

fn merge_actions(items: Vec<ActionItem>) -> Vec<ActionItem> {
    let mut out: Vec<ActionItem> = Vec::new();
    for i in items {
        let same = |o: &&mut ActionItem| {
            similarity(&o.task, &i.task) >= SAME && (o.owner == i.owner || o.owner == OWNER_TBD || i.owner == OWNER_TBD)
        };
        match out.iter_mut().find(same) {
            Some(o) => {
                join_lines(&mut o.evidence, &i.evidence);
                if o.owner == OWNER_TBD {
                    o.owner = i.owner;
                }
                if o.due.is_empty() {
                    o.due = i.due;
                }
            }
            None => out.push(i),
        }
    }
    out.truncate(MAX_ITEMS);
    out
}

/// Keeps only evidence from the piece the model was shown.
fn only_lines(p: &mut Partial, ok: &[i64]) {
    let f = |v: &mut Vec<i64>| v.retain(|n| ok.contains(n));
    for list in [&mut p.points, &mut p.decisions, &mut p.risks, &mut p.open_questions] {
        list.iter_mut().for_each(|i| f(&mut i.evidence));
    }
    p.action_items.iter_mut().for_each(|a| f(&mut a.evidence));
}

/// Whether this processor can run the bundled llama.cpp, which is built with
/// AVX2 on x86.
pub fn cpu_supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("fma")
            && std::is_x86_feature_detected!("f16c")
            && std::is_x86_feature_detected!("bmi2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    true
}

/// Work for the `mra-local-llm` program: one JSON line on its stdin, which
/// then stays open; when it closes, the program quits.
#[derive(Debug, Serialize, Deserialize)]
pub struct Job {
    pub ui: UiLang,
    pub segments: Vec<Segment>,
}

/// One JSON line each on its stdout; the last is `Minutes` or `Error`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Progress(usize, usize),
    Minutes(Minutes),
    Error(String),
}

/// Writes minutes for a transcript. `progress(done, total)` is called per
/// piece; `cancelled` is checked between pieces. Fails only when no piece
/// gave a usable answer, so the caller can keep the rule-based result.
pub fn run(
    model: &mut dyn LocalModel,
    segments: &[Segment],
    ui: UiLang,
    progress: &dyn Fn(usize, usize),
    cancelled: &dyn Fn() -> bool,
) -> Result<Minutes> {
    let chunks = make_chunks(segments, CHUNK_TOKENS, ui);
    let total = chunks.len() + 1;
    let lang = lang_name(segments, ui);
    let system = map_prompt(lang);
    let v = Validator::new(segments);
    let mut all = Partial::default();
    let mut failed = 0;
    for c in &chunks {
        progress(c.index, total);
        if cancelled() {
            bail!("cancelled");
        }
        let req = LocalRequest { system: &system, user: &c.text, schema: Some(MAP_SCHEMA), max_tokens: MAP_OUT };
        let parsed = model.generate(&req).and_then(|raw| Ok(serde_json::from_str::<Partial>(strip_code_fence(&raw))?));
        match parsed {
            Ok(mut p) => {
                only_lines(&mut p, &c.editable);
                let p = v.validate_partial(p);
                all.points.extend(p.points);
                all.decisions.extend(p.decisions);
                all.action_items.extend(p.action_items);
                all.risks.extend(p.risks);
                all.open_questions.extend(p.open_questions);
            }
            Err(e) => {
                tracing::warn!("local model: piece {} skipped: {e:#}", c.index);
                failed += 1;
            }
        }
    }
    let points = merge_items(all.points);
    let mut m = Minutes {
        summary: String::new(),
        decisions: merge_items(all.decisions),
        action_items: merge_actions(all.action_items),
        risks: merge_items(all.risks),
        open_questions: merge_items(all.open_questions),
        source: "local".into(),
    };
    if failed == chunks.len() || (points.is_empty() && m.decisions.is_empty() && m.action_items.is_empty()) {
        bail!("the local model found nothing usable ({failed} of {} pieces failed)", chunks.len());
    }
    progress(chunks.len(), total);
    if cancelled() {
        bail!("cancelled");
    }
    m.summary = summary(model, &points, &m, lang);
    // `summary` falls back on any error, a cancelled answer included.
    if cancelled() {
        bail!("cancelled");
    }
    progress(total, total);
    Ok(m)
}

fn summary(model: &mut dyn LocalModel, points: &[EvidenceItem], m: &Minutes, lang: &str) -> String {
    let mut notes = String::new();
    for (title, items) in [("Points", points), ("Decisions", m.decisions.as_slice())] {
        if !items.is_empty() {
            notes.push_str(&format!("{title}:\n"));
            items.iter().for_each(|p| notes.push_str(&format!("- {}\n", p.text)));
        }
    }
    let system = format!(
        "Write a summary of a meeting from these notes, in {lang}: 3 to 5 plain sentences, no headings, no lists. Use only the notes."
    );
    let sep = if matches!(lang, "English" | "Korean") { "; " } else { "；" };
    let fallback = || points.iter().map(|p| p.text.trim_end_matches(['。', '.'])).collect::<Vec<_>>().join(sep);
    match model.generate(&LocalRequest { system: &system, user: &notes, schema: None, max_tokens: SUMMARY_OUT }) {
        Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
        Ok(_) => fallback(),
        Err(e) => {
            tracing::warn!("local model: summary failed: {e:#}");
            fallback()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TrackKind;

    struct Fake {
        answers: Vec<Result<String>>,
        users: Vec<String>,
    }
    impl Fake {
        fn new(a: Vec<Result<&str>>) -> Self {
            Self { answers: a.into_iter().rev().map(|r| r.map(String::from)).collect(), users: vec![] }
        }
    }
    impl LocalModel for Fake {
        fn generate(&mut self, r: &LocalRequest) -> Result<String> {
            self.users.push(r.user.to_string());
            self.answers.pop().unwrap_or_else(|| bail!("no answer"))
        }
    }

    fn segs(texts: &[&str]) -> Vec<Segment> {
        texts
            .iter()
            .enumerate()
            .map(|(i, t)| Segment {
                id: i as i64,
                meeting_id: "m".into(),
                line_no: i as i64 + 1,
                track_kind: TrackKind::Mic,
                speaker_id: None,
                start_ms: 0,
                end_ms: 0,
                lang: "zh".into(),
                text_raw: t.to_string(),
                text_final: t.to_string(),
                asr_engine: "t".into(),
            })
            .collect()
    }

    const NO: &dyn Fn() -> bool = &|| false;

    #[test]
    fn schema_is_valid_json() {
        serde_json::from_str::<serde_json::Value>(MAP_SCHEMA).unwrap();
    }

    #[test]
    fn unsupported_items_are_dropped_and_duplicates_merged() {
        let long = "我们讨论接口方案".repeat(120);
        let s = segs(&[&long, "张伟下周三前整理接口文档", &long, "决定采用方案B"]);
        let mut m = Fake::new(vec![
            Ok(r#"{"points":[{"text":"讨论接口方案","evidence":[1]}],"decisions":[{"text":"编造","evidence":[99]}],
                 "action_items":[{"task":"整理接口文档","owner":"张伟","due":"下周三","evidence":[2]},{"task":"写测试","owner":"李雷","due":"","evidence":[2]}],"risks":[],"open_questions":[]}"#),
            Ok(r#"{"points":[{"text":"讨论接口方案。","evidence":[3]}],"decisions":[{"text":"采用方案B","evidence":[4]}],
                 "action_items":[{"task":"整理接口的文档","owner":"","due":"","evidence":[4]}],"risks":[],"open_questions":[]}"#),
            Ok("会议讨论了接口方案。"),
        ]);
        let steps = std::sync::Mutex::new(vec![]);
        let out = run(&mut m, &s, UiLang::Zh, &|d, t| steps.lock().unwrap().push((d, t)), NO).unwrap();
        assert_eq!(out.source, "local");
        assert_eq!(out.summary, "会议讨论了接口方案。");
        assert_eq!(out.decisions, vec![EvidenceItem { text: "采用方案B".into(), evidence: vec![4] }]);
        assert_eq!(out.action_items.len(), 2);
        assert_eq!((out.action_items[0].owner.as_str(), &out.action_items[0].evidence), ("张伟", &vec![2, 4]));
        assert_eq!(out.action_items[1].owner, OWNER_TBD);
        // The two similar points reach the summary prompt once.
        assert_eq!(m.users[2].matches("讨论接口方案").count(), 1);
        assert_eq!(steps.into_inner().unwrap(), vec![(0, 3), (1, 3), (2, 3), (3, 3)]);
    }

    #[test]
    fn evidence_must_come_from_the_piece_shown() {
        let long = "讨论".repeat(500);
        let s = segs(&[&long, &long]);
        let mut m = Fake::new(vec![
            Ok(r#"{"points":[{"text":"甲乙丙","evidence":[2]},{"text":"丁戊己","evidence":[1]}]}"#),
            Ok(r#"{"points":[]}"#),
            Err(anyhow::anyhow!("x")),
        ]);
        // Summary failed: the points stand in for it.
        assert_eq!(run(&mut m, &s, UiLang::Zh, &|_, _| {}, NO).unwrap().summary, "丁戊己");
    }

    #[test]
    fn a_bad_piece_is_skipped_but_all_bad_fails() {
        let long = "讨论".repeat(500);
        let s = segs(&[&long, &long]);
        let mut m = Fake::new(vec![Ok("not json"), Ok(r#"{"points":[{"text":"议题","evidence":[2]}]}"#), Ok("总结")]);
        assert_eq!(run(&mut m, &s, UiLang::Zh, &|_, _| {}, NO).unwrap().summary, "总结");
        assert!(run(&mut Fake::new(vec![Ok("x"), Ok("x")]), &s, UiLang::Zh, &|_, _| {}, NO).is_err());
        assert!(run(&mut Fake::new(vec![Ok(r#"{"points":[]}"#), Ok(r#"{"points":[]}"#)]), &s, UiLang::Zh, &|_, _| {}, NO).is_err());
        assert!(run(&mut Fake::new(vec![]), &s, UiLang::Zh, &|_, _| {}, &|| true).unwrap_err().to_string().contains("cancelled"));
    }

    #[test]
    fn answers_in_the_meeting_language() {
        let l = |t: &str| lang_name(&segs(&[t]), UiLang::En);
        assert_eq!(l("我们用 Kubernetes 部署服务"), "Simplified Chinese");
        assert_eq!(l("来週までに仕様書を確認します"), "Japanese");
        assert_eq!(l("다음 주까지 확인하겠습니다"), "Korean");
        assert_eq!(l("we ship next week"), "English");
        assert_eq!(l("123"), "English");
    }
}
