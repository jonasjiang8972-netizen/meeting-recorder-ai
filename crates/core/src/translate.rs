//! Translation of transcripts and minutes with the user's own LLM key.
//!
//! The transcript goes out in batches of numbered lines and must come back
//! as a JSON object with exactly those line numbers, so every translated
//! line stays tied to its original (timestamps, speakers, evidence links).
//! Minutes are translated as their text fields only; the structure,
//! evidence line numbers and owners are copied from the original, never
//! taken from the model. Storage is left to the caller.

use crate::llm::{chat_validated, strip_code_fence, ChatRequest, LlmClient, Usage};
use crate::model::{fmt_line_no, ActionItem, EvidenceItem, Minutes, Segment, UiLang};
use anyhow::{anyhow, bail, Result};
use std::collections::{BTreeMap, HashMap};

/// Target languages offered: (code, English name used in the prompt, native name).
pub const TARGETS: &[(&str, &str, &str)] = &[
    ("zh", "Simplified Chinese", "简体中文"),
    ("zh-Hant", "Traditional Chinese", "繁體中文"),
    ("en", "English", "English"),
    ("ja", "Japanese", "日本語"),
    ("ko", "Korean", "한국어"),
    ("vi", "Vietnamese", "Tiếng Việt"),
    ("th", "Thai", "ไทย"),
    ("id", "Indonesian", "Bahasa Indonesia"),
    ("ms", "Malay", "Bahasa Melayu"),
    ("hi", "Hindi", "हिन्दी"),
    ("fr", "French", "Français"),
    ("de", "German", "Deutsch"),
    ("es", "Spanish", "Español"),
    ("pt", "Portuguese", "Português"),
    ("ru", "Russian", "Русский"),
    ("ar", "Arabic", "العربية"),
];

pub fn target_name(code: &str) -> Option<&'static str> {
    TARGETS.iter().find(|t| t.0 == code).map(|t| t.1)
}

/// UI language for headings of an exported translation (falls back to `ui`).
pub fn export_lang(code: &str, ui: UiLang) -> UiLang {
    match code {
        "zh" | "zh-Hant" => UiLang::Zh,
        "ja" => UiLang::Ja,
        "en" => UiLang::En,
        _ => ui,
    }
}

/// Characters of transcript text per request. Small enough that output fits
/// any model's limit; large enough for context and few round trips.
pub const BATCH_CHARS: usize = 2500;
/// Lines before a batch sent read-only, for continuity.
const CONTEXT_LINES: usize = 3;

/// Splits segments into batches of at most `max_chars` text characters
/// (a single longer line becomes its own batch).
pub fn batches(segments: &[Segment], max_chars: usize) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let (mut start, mut acc) = (0, 0);
    for (i, s) in segments.iter().enumerate() {
        let n = s.text_final.chars().count();
        if i > start && acc + n > max_chars {
            out.push(start..i);
            start = i;
            acc = 0;
        }
        acc += n;
    }
    if start < segments.len() {
        out.push(start..segments.len());
    }
    out
}

pub fn system_prompt(target: &str) -> String {
    format!(
        r#"You translate business meeting transcripts into {target}.
Rules:
- Translate every line in <lines> into natural, faithful {target}. Keep names of people, products and companies as they are commonly written in {target}; keep numbers, dates and amounts exact.
- Spoken fillers can be dropped, but do not summarize, merge, split or skip lines. Keep a line that is already in {target} as it is.
- Lines in <context> are earlier lines for reference only; do not translate them.
- Return JSON only: {{"L0012": "translation", "L0013": "translation"}} with exactly the line numbers given in <lines>."#
    )
}

pub fn user_prompt(context: &[Segment], batch: &[Segment]) -> String {
    let mut s = String::new();
    if !context.is_empty() {
        s.push_str("<context>\n");
        for c in context {
            s.push_str(&format!("{} {}\n", fmt_line_no(c.line_no), c.text_final));
        }
        s.push_str("</context>\n");
    }
    s.push_str("<lines>\n");
    for b in batch {
        s.push_str(&format!("{} {}\n", fmt_line_no(b.line_no), b.text_final.replace('\n', " ")));
    }
    s.push_str("</lines>");
    s
}

/// Parses `{"L0012": "..."}` (also accepts `{"lines": {...}}` and a list of
/// `{"line": "L0012", "text": "..."}`). Every expected line must be present.
pub fn parse_lines(json: &str, expected: &[i64]) -> Result<BTreeMap<i64, String>> {
    let v: serde_json::Value = serde_json::from_str(strip_code_fence(json))?;
    let v = match v.get("lines") {
        Some(inner) => inner.clone(),
        None => v,
    };
    let mut out = BTreeMap::new();
    let mut put = |k: &str, t: &serde_json::Value| {
        if let (Some(n), Some(t)) = (crate::refine::parse_line_no(k), t.as_str()) {
            out.insert(n, t.trim().to_string());
        }
    };
    match &v {
        serde_json::Value::Object(m) => m.iter().for_each(|(k, t)| put(k, t)),
        serde_json::Value::Array(a) => a.iter().for_each(|x| {
            if let (Some(k), Some(t)) = (x.get("line").and_then(|l| l.as_str()), x.get("text")) {
                put(k, t)
            }
        }),
        _ => bail!("expected a JSON object of line numbers"),
    }
    let missing: Vec<String> = expected.iter().filter(|n| !out.contains_key(n)).map(|n| fmt_line_no(*n)).collect();
    if !missing.is_empty() {
        bail!("missing lines {}", missing.join(", "));
    }
    out.retain(|k, _| expected.contains(k));
    Ok(out)
}

/// Translates `segments` (all lines that still need a translation) batch by
/// batch. `all` is the whole transcript, used for context lines.
/// `on_batch` gets each finished batch so the caller can store it right
/// away and a failure later keeps what is done; it also reports progress.
pub async fn translate_segments(
    client: &dyn LlmClient,
    model: &str,
    target_code: &str,
    all: &[Segment],
    todo: &[Segment],
    on_batch: &mut (dyn FnMut(&BTreeMap<i64, String>, usize, usize) -> Result<()> + Send),
) -> Result<Usage> {
    let target = target_name(target_code).ok_or_else(|| anyhow!("unsupported language {target_code}"))?;
    let index: HashMap<i64, usize> = all.iter().enumerate().map(|(i, s)| (s.line_no, i)).collect();
    let mut usage = Usage::default();
    let ranges = batches(todo, BATCH_CHARS);
    let total = todo.len();
    let mut done = 0;
    for r in ranges {
        let batch = &todo[r];
        let first = index.get(&batch[0].line_no).copied().unwrap_or(0);
        let context = &all[first.saturating_sub(CONTEXT_LINES)..first];
        let expected: Vec<i64> = batch.iter().map(|s| s.line_no).collect();
        let req = ChatRequest {
            model: model.to_string(),
            system: system_prompt(target),
            user: user_prompt(context, batch),
            temperature: 0.2,
            disable_thinking: true,
        };
        let (lines, u) = chat_validated(client, &req, |raw| parse_lines(raw, &expected)).await?;
        usage += u;
        done += batch.len();
        on_batch(&lines, done, total)?;
    }
    Ok(usage)
}

/// Flat list of the translatable texts of `m`, in a fixed order.
fn minutes_texts(m: &Minutes) -> Vec<String> {
    let mut v = vec![m.summary.clone()];
    v.extend(m.decisions.iter().map(|x| x.text.clone()));
    v.extend(m.action_items.iter().flat_map(|a| [a.task.clone(), a.due.clone()]));
    v.extend(m.risks.iter().map(|x| x.text.clone()));
    v.extend(m.open_questions.iter().map(|x| x.text.clone()));
    v
}

fn rebuild(m: &Minutes, t: &[String]) -> Minutes {
    let mut it = t.iter().cloned();
    let mut next = || it.next().unwrap_or_default();
    let summary = next();
    let ev = |xs: &[EvidenceItem], next: &mut dyn FnMut() -> String| -> Vec<EvidenceItem> {
        xs.iter().map(|x| EvidenceItem { text: next(), evidence: x.evidence.clone() }).collect()
    };
    let decisions = ev(&m.decisions, &mut next);
    let action_items = m
        .action_items
        .iter()
        .map(|a| ActionItem { task: next(), due: next(), ..a.clone() })
        .collect();
    let risks = ev(&m.risks, &mut next);
    let open_questions = ev(&m.open_questions, &mut next);
    Minutes { summary, decisions, action_items, risks, open_questions, source: m.source.clone() }
}

/// Translates the minutes' text fields; structure and evidence are kept.
pub async fn translate_minutes(client: &dyn LlmClient, model: &str, target_code: &str, m: &Minutes) -> Result<(Minutes, Usage)> {
    let target = target_name(target_code).ok_or_else(|| anyhow!("unsupported language {target_code}"))?;
    let texts = minutes_texts(m);
    let keys: Vec<i64> = (1..=texts.len() as i64).collect();
    let mut user = String::from("<lines>\n");
    for (k, t) in keys.iter().zip(&texts) {
        user.push_str(&format!("{} {}\n", fmt_line_no(*k), t.replace('\n', " ")));
    }
    user.push_str("</lines>");
    let req = ChatRequest {
        model: model.to_string(),
        system: system_prompt(target) + "\nThese lines are items of meeting minutes. An empty line stays empty.",
        user,
        temperature: 0.2,
        disable_thinking: true,
    };
    let (lines, usage) = chat_validated(client, &req, |raw| parse_lines(raw, &keys)).await?;
    let out: Vec<String> = keys
        .iter()
        .zip(&texts)
        .map(|(k, orig)| if orig.trim().is_empty() { String::new() } else { lines.get(k).cloned().unwrap_or_default() })
        .collect();
    Ok((rebuild(m, &out), usage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::mock::MockLlm;
    use crate::model::TrackKind;

    fn seg(n: i64, t: &str) -> Segment {
        Segment {
            id: n,
            meeting_id: "m".into(),
            line_no: n,
            track_kind: TrackKind::Mic,
            speaker_id: Some("A".into()),
            start_ms: n * 1000,
            end_ms: n * 1000 + 900,
            lang: "zh".into(),
            text_raw: t.into(),
            text_final: t.into(),
            asr_engine: "t".into(),
        }
    }

    #[test]
    fn batching_and_parsing() {
        let s: Vec<Segment> = (1..=5).map(|i| seg(i, "一二三四五六七八九十")).collect();
        assert_eq!(batches(&s, 25), vec![0..2, 2..4, 4..5]);
        assert_eq!(batches(&s, 1), vec![0..1, 1..2, 2..3, 3..4, 4..5]);
        let p = parse_lines(r#"```json
{"L0001":"one","L0002":" two ","L0009":"extra"}```"#, &[1, 2]).unwrap();
        assert_eq!(p.into_iter().collect::<Vec<_>>(), vec![(1, "one".into()), (2, "two".into())]);
        assert!(parse_lines(r#"{"L0001":"one"}"#, &[1, 2]).is_err());
        let p = parse_lines(r#"[{"line":"L0001","text":"a"}]"#, &[1]).unwrap();
        assert_eq!(p[&1], "a");
    }

    #[tokio::test]
    async fn translates_with_retry_and_keeps_structure() {
        let all: Vec<Segment> = vec![seg(1, "你好"), seg(2, "开始开会")];
        // First answer misses a line, so it is sent back once.
        let llm = MockLlm::new(vec![r#"{"L0001":"Hello"}"#, r#"{"L0001":"Hello","L0002":"Let's start"}"#]);
        let mut got = BTreeMap::new();
        let mut cb = |b: &BTreeMap<i64, String>, done: usize, total: usize| {
            got.extend(b.clone());
            assert_eq!((done, total), (2, 2));
            Ok(())
        };
        translate_segments(&llm, "m", "en", &all, &all, &mut cb).await.unwrap();
        assert_eq!(got[&2], "Let's start");
        assert!(llm.requests.lock().unwrap()[1].user.contains("missing lines L0002"));

        let m = Minutes {
            summary: "讨论方案".into(),
            decisions: vec![EvidenceItem { text: "采用B".into(), evidence: vec![2] }],
            action_items: vec![ActionItem { task: "写文档".into(), owner: "张伟".into(), due: "".into(), evidence: vec![1], done: false }],
            risks: vec![],
            open_questions: vec![],
            source: "cloud".into(),
        };
        let llm = MockLlm::new(vec![r#"{"L0001":"Discussed the plan","L0002":"Use B","L0003":"Write docs","L0004":""}"#]);
        let (t, _) = translate_minutes(&llm, "m", "en", &m).await.unwrap();
        assert_eq!(t.summary, "Discussed the plan");
        assert_eq!(t.decisions[0].evidence, vec![2]);
        assert_eq!(t.action_items[0].owner, "张伟");
        assert_eq!(t.action_items[0].task, "Write docs");
        assert_eq!(t.action_items[0].due, "");
    }
}
