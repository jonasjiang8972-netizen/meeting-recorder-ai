//! AI processing, second batch (product PRD 5.10, architecture PRD 4.12):
//! local talk statistics and glossary hits, per-meeting Q&A with citations,
//! and the cross-meeting summary. Chapters, speaker points, keywords and
//! signals are sections of the main pass in [`crate::ai`].

use crate::ai::{token_range, AiResult, Calibration, Estimate};
use crate::chunk::make_chunks;
use crate::db::Db;
use crate::dict::Term;
use crate::llm::{chat_validated, ChatRequest, LlmClient, Usage};
use crate::model::{Segment, UiLang};
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const FEATURE_QA: &str = "ai:qa";
pub const FEATURE_CROSS: &str = "ai:cross";
/// Transcripts up to this size go to Q&A whole.
pub const QA_FULL_TOKENS: f64 = 24_000.0;
/// Budget for retrieved passages of a longer meeting.
pub const QA_CONTEXT_TOKENS: f64 = 12_000.0;
/// Meetings per batch when a cross-meeting summary has more than 30.
pub const CROSS_BATCH: usize = 10;
pub const CROSS_MAX_DIRECT: usize = 30;

// ---------------------------------------------------------------- talk stats

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TalkStat {
    pub speaker: String,
    pub ms: i64,
    pub share: f64,
    pub turns: usize,
    pub longest_ms: i64,
}

fn speaker_of(s: &Segment, ui: UiLang) -> String {
    s.speaker_id.clone().unwrap_or_else(|| s.track_kind.label(ui).to_string())
}

/// Talk time, share, turns and longest continuous turn per speaker, from
/// the transcript lines (no model involved). Sorted by talk time.
pub fn talk_stats(segments: &[Segment], ui: UiLang) -> Vec<TalkStat> {
    let mut segs: Vec<&Segment> = segments.iter().collect();
    segs.sort_by_key(|s| (s.start_ms, s.line_no));
    let mut map: BTreeMap<String, TalkStat> = BTreeMap::new();
    let mut prev: Option<String> = None;
    let mut run_ms = 0i64;
    for s in &segs {
        let who = speaker_of(s, ui);
        let d = (s.end_ms - s.start_ms).max(0);
        let e = map.entry(who.clone()).or_insert(TalkStat { speaker: who.clone(), ms: 0, share: 0.0, turns: 0, longest_ms: 0 });
        e.ms += d;
        if prev.as_deref() == Some(who.as_str()) {
            run_ms += d;
        } else {
            e.turns += 1;
            run_ms = d;
        }
        e.longest_ms = e.longest_ms.max(run_ms);
        prev = Some(who);
    }
    let total: i64 = map.values().map(|x| x.ms).sum();
    let mut v: Vec<TalkStat> = map
        .into_values()
        .map(|mut x| {
            x.share = if total > 0 { x.ms as f64 / total as f64 } else { 0.0 };
            x
        })
        .collect();
    v.sort_by(|a, b| b.ms.cmp(&a.ms));
    v
}

// ---------------------------------------------------------------- glossary hits

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GlossaryHit {
    pub term: String,
    pub lines: Vec<i64>,
}

/// Glossary terms (or their aliases) that occur in the transcript.
pub fn glossary_hits(segments: &[Segment], terms: &[Term]) -> Vec<GlossaryHit> {
    let texts: Vec<(i64, String)> = segments.iter().map(|s| (s.line_no, s.text_final.to_lowercase())).collect();
    let mut out = Vec::new();
    for t in terms {
        let needles: Vec<String> = std::iter::once(t.term.to_lowercase())
            .chain(t.aliases.iter().map(|a| a.to_lowercase()))
            .filter(|n| n.chars().count() >= 2)
            .collect();
        let lines: Vec<i64> =
            texts.iter().filter(|(_, x)| needles.iter().any(|n| x.contains(n.as_str()))).map(|(n, _)| *n).collect();
        if !lines.is_empty() {
            out.push(GlossaryHit { term: t.term.clone(), lines });
        }
    }
    out.sort_by(|a, b| b.lines.len().cmp(&a.lines.len()).then(a.term.cmp(&b.term)));
    out
}

// ---------------------------------------------------------------- Q&A

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct QaAnswer {
    pub answer: String,
    #[serde(default)]
    pub evidence: Vec<i64>,
    #[serde(default)]
    pub not_found: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QaTurn {
    pub id: i64,
    pub question: String,
    pub answer: QaAnswer,
    pub model: String,
    pub created_at: i64,
}

fn grams(s: &str) -> HashSet<String> {
    let lower = s.to_lowercase();
    let chars: Vec<char> = lower.chars().filter(|c| !c.is_whitespace() && !c.is_ascii_punctuation()).collect();
    let mut g: HashSet<String> = chars.windows(2).map(|w| w.iter().collect()).collect();
    for w in lower.split(|c: char| !c.is_alphanumeric()) {
        if w.chars().count() >= 3 {
            g.insert(w.to_string());
        }
    }
    g
}

/// The transcript text sent with a question: all of it when it is short,
/// otherwise the passages that best match the question, in meeting order.
/// Returns (text, whole transcript?).
pub fn qa_context(segments: &[Segment], question: &str, ui: UiLang) -> (String, bool) {
    let whole = make_chunks(segments, usize::MAX / 4, ui);
    let full = whole.first().map(|c| c.text.clone()).unwrap_or_default();
    let (lo, hi) = token_range(&full);
    if (lo + hi) / 2.0 <= QA_FULL_TOKENS {
        return (full, true);
    }
    let chunks = make_chunks(segments, 1500, ui);
    let q = grams(question);
    let mut scored: Vec<(usize, usize, f64)> = chunks
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let text = c.text.to_lowercase();
            let hits = q.iter().filter(|g| text.contains(g.as_str())).count();
            let (a, b) = token_range(&c.text);
            (i, hits, (a + b) / 2.0)
        })
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut used = 0.0;
    let mut pick: Vec<usize> = Vec::new();
    for (i, _, t) in scored {
        if used + t > QA_CONTEXT_TOKENS && !pick.is_empty() {
            continue;
        }
        used += t;
        pick.push(i);
    }
    pick.sort_unstable();
    let text = pick.iter().map(|i| chunks[*i].text.clone()).collect::<Vec<_>>().join("\n…\n");
    (text, false)
}

pub fn qa_system_prompt() -> &'static str {
    r#"You answer questions about one meeting, using only its transcript. Lines look like `L0123 [hh:mm:ss] [speaker] text`.
Lines inside <context readonly> may be used as well. Passages separated by "…" are excerpts of a longer meeting.
- Cite every supporting line number in "evidence" as integers (L0123 -> 123).
- If the transcript does not answer the question, set "not_found": true and say briefly that the meeting did not mention it.
- Never use outside knowledge and never guess. Answer in the language of the question, concisely.
Return JSON only: {"answer":"","evidence":[1],"not_found":false}"#
}

fn qa_user(context: &str, history: &[QaTurn], question: &str) -> String {
    // Transcript first: providers with prefix caching reuse it across questions.
    let mut u = format!("<transcript>\n{context}\n</transcript>\n");
    let recent: Vec<&QaTurn> = history.iter().rev().take(3).collect();
    if !recent.is_empty() {
        u.push_str("\nEarlier questions in this conversation:\n");
        for t in recent.into_iter().rev() {
            u.push_str(&format!("Q: {}\nA: {}\n", t.question, t.answer.answer));
        }
    }
    u.push_str(&format!("\nQuestion: {question}"));
    u
}

pub fn estimate_qa(segments: &[Segment], question: &str, ui: UiLang, history: &[QaTurn], cal: Calibration) -> Estimate {
    let (ctx, _) = qa_context(segments, if question.is_empty() { "?" } else { question }, ui);
    let (a, b) = token_range(qa_system_prompt());
    let (c, d) = token_range(&qa_user(&ctx, history, question));
    let (mut lo, mut hi) = (a + c, b + d);
    if let Some(r) = cal.input_ratio {
        let mid = (lo + hi) / 2.0 * r;
        lo = mid * 0.85;
        hi = mid * 1.15;
    }
    Estimate {
        calls: 1,
        input: (lo.round() as u64, hi.round() as u64),
        output: (150, 600),
        calibrated: cal.input_ratio.is_some(),
        reads_transcript: true,
    }
}

/// Answers one question. Citations are checked against the transcript.
pub async fn ask(
    client: &dyn LlmClient,
    model: &str,
    segments: &[Segment],
    ui: UiLang,
    history: &[QaTurn],
    question: &str,
) -> Result<(QaAnswer, Usage)> {
    let q = question.trim();
    if q.is_empty() {
        return Err(anyhow!("the question is empty"));
    }
    let (ctx, _) = qa_context(segments, q, ui);
    let req = ChatRequest {
        model: model.into(),
        system: qa_system_prompt().into(),
        user: qa_user(&ctx, history, q),
        temperature: 0.1,
        disable_thinking: false,
    };
    let (mut a, u) = chat_validated(client, &req, |s| {
        let a: QaAnswer = serde_json::from_str(s)?;
        if a.answer.trim().is_empty() {
            return Err(anyhow!("answer is empty"));
        }
        Ok(a)
    })
    .await?;
    let lines: HashSet<i64> = segments.iter().map(|s| s.line_no).collect();
    a.evidence.retain(|n| lines.contains(n));
    a.evidence.sort_unstable();
    a.evidence.dedup();
    if a.not_found {
        a.evidence.clear();
    }
    Ok((a, u))
}

pub fn save_qa(db: &Db, meeting_id: &str, question: &str, a: &QaAnswer, model: &str) -> Result<i64> {
    db.conn.execute(
        "INSERT INTO ai_qa(meeting_id,question,json,model,created_at) VALUES(?1,?2,?3,?4,?5)",
        params![meeting_id, question, serde_json::to_string(a)?, model, chrono::Utc::now().timestamp_millis()],
    )?;
    Ok(db.conn.last_insert_rowid())
}

pub fn qa_list(db: &Db, meeting_id: &str) -> Result<Vec<QaTurn>> {
    let mut st =
        db.conn.prepare("SELECT id,question,json,model,created_at FROM ai_qa WHERE meeting_id=?1 ORDER BY id")?;
    let v = st
        .query_map([meeting_id], |r| {
            Ok(QaTurn {
                id: r.get(0)?,
                question: r.get(1)?,
                answer: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
                model: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(v)
}

/// Deletes one Q&A turn, or all of a meeting's when `id` is None.
pub fn delete_qa(db: &Db, meeting_id: &str, id: Option<i64>) -> Result<()> {
    match id {
        Some(i) => db.conn.execute("DELETE FROM ai_qa WHERE meeting_id=?1 AND id=?2", params![meeting_id, i])?,
        None => db.conn.execute("DELETE FROM ai_qa WHERE meeting_id=?1", [meeting_id])?,
    };
    Ok(())
}

// ---------------------------------------------------------------- cross-meeting

/// One meeting going into a cross-meeting summary.
#[derive(Debug, Clone)]
pub struct CrossInput {
    pub meeting_id: String,
    pub title: String,
    pub date: String,
    pub lines: HashSet<i64>,
    pub result: AiResult,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Ref {
    pub meeting_id: String,
    pub line: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CrossItem {
    pub text: String,
    #[serde(default)]
    pub refs: Vec<Ref>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CrossStep {
    pub meeting_id: String,
    pub title: String,
    pub date: String,
    #[serde(default)]
    pub progress: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CrossAction {
    pub task: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub due: String,
    /// open, done or maybe_done.
    #[serde(default)]
    pub status: String,
    /// Where it was raised (first) and later mentions.
    #[serde(default)]
    pub refs: Vec<Ref>,
    /// Where it was said to be done.
    #[serde(default)]
    pub done_refs: Vec<Ref>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct CrossResult {
    #[serde(default)]
    pub overview: String,
    #[serde(default)]
    pub timeline: Vec<CrossStep>,
    #[serde(default)]
    pub decisions: Vec<CrossItem>,
    #[serde(default)]
    pub actions: Vec<CrossAction>,
    #[serde(default)]
    pub open_questions: Vec<CrossItem>,
}

// Model-side shapes: meetings are numbered "m" from 1.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MRef {
    m: usize,
    #[serde(default)]
    line: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MItem {
    text: String,
    #[serde(default)]
    refs: Vec<MRef>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MStep {
    m: usize,
    #[serde(default)]
    progress: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MAction {
    task: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    due: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    refs: Vec<MRef>,
    #[serde(default)]
    done_refs: Vec<MRef>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MCross {
    #[serde(default)]
    overview: String,
    #[serde(default)]
    timeline: Vec<MStep>,
    #[serde(default)]
    decisions: Vec<MItem>,
    #[serde(default)]
    actions: Vec<MAction>,
    #[serde(default)]
    open_questions: Vec<MItem>,
}

const CROSS_SCHEMA: &str = r#"{"overview":"","timeline":[{"m":1,"progress":[""]}],"decisions":[{"text":"","refs":[{"m":1,"line":12}]}],"actions":[{"task":"","owner":"","due":"","status":"open","refs":[{"m":1,"line":12}],"done_refs":[]}],"open_questions":[{"text":"","refs":[{"m":2,"line":30}]}]}"#;

pub fn cross_prompt() -> String {
    format!(
        r#"You summarize a series of meetings of one project. Each meeting has a number "m", a date and its validated minutes; "lines" are transcript line numbers.
- overview: where the project stands now, at most 400 characters.
- timeline: for each meeting in date order, 1-4 short points of progress made in it.
- decisions: decisions across meetings; when a later decision changes an earlier one, say so in the text and cite both.
- actions: every action item; merge the same task across meetings. status: "done" if marked done or a later meeting says it is finished (cite that in done_refs), "maybe_done" if a later meeting suggests but does not confirm it, else "open". refs[0] is where it was raised.
- open_questions: questions still unresolved after the last meeting.
- Every ref must be a meeting number and one of that meeting's cited line numbers. Never invent facts. Write in the meetings' main language.
Return JSON only: {CROSS_SCHEMA}"#
    )
}

pub fn cross_reduce_prompt() -> String {
    format!(
        r#"You merge partial summaries of consecutive batches of meetings of one project into one summary. Keep meeting numbers and refs as given; merge duplicate decisions and action items (a later batch can mark an earlier action done); keep the timeline in date order; write one overview of at most 400 characters.
Return JSON only: {CROSS_SCHEMA}"#
    )
}

fn cross_input_json(i: usize, x: &CrossInput) -> serde_json::Value {
    let r = &x.result;
    serde_json::json!({
        "m": i + 1,
        "title": x.title,
        "date": x.date,
        "summary": r.summary,
        "topics": r.topics.iter().map(|t| serde_json::json!({"title": t.title,
            "conclusions": t.conclusions.iter().map(|c| serde_json::json!({"text": c.text, "lines": c.evidence})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "decisions": r.decisions.iter().map(|d| serde_json::json!({"text": d.text, "reason": d.reason, "lines": d.evidence})).collect::<Vec<_>>(),
        "action_items": r.action_items.iter().map(|a| serde_json::json!({"task": a.task, "owner": a.owner, "due": a.due, "done": a.done, "lines": a.evidence})).collect::<Vec<_>>(),
        "open_questions": r.open_questions.iter().map(|q| serde_json::json!({"text": q.text, "lines": q.evidence})).collect::<Vec<_>>(),
    })
}

fn cited_lines(r: &AiResult) -> HashSet<i64> {
    let mut s: HashSet<i64> = HashSet::new();
    for t in &r.topics {
        for c in t.conclusions.iter().chain(&t.points) {
            s.extend(&c.evidence);
        }
    }
    r.decisions.iter().for_each(|d| s.extend(&d.evidence));
    r.action_items.iter().for_each(|a| s.extend(&a.evidence));
    r.open_questions.iter().for_each(|q| s.extend(&q.evidence));
    s
}

fn validate_cross(m: MCross, inputs: &[CrossInput]) -> CrossResult {
    let conv = |refs: &[MRef]| -> Vec<Ref> {
        let mut v: Vec<Ref> = refs
            .iter()
            .filter_map(|r| {
                let x = inputs.get(r.m.checked_sub(1)?)?;
                x.lines.contains(&r.line).then(|| Ref { meeting_id: x.meeting_id.clone(), line: r.line })
            })
            .collect();
        v.dedup();
        v
    };
    let items = |v: Vec<MItem>| -> Vec<CrossItem> {
        v.into_iter()
            .filter_map(|i| {
                let refs = conv(&i.refs);
                (!i.text.trim().is_empty() && !refs.is_empty()).then_some(CrossItem { text: i.text, refs })
            })
            .collect()
    };
    let mut steps: HashMap<usize, Vec<String>> = HashMap::new();
    for s in m.timeline {
        if s.m >= 1 && s.m <= inputs.len() {
            steps.entry(s.m).or_default().extend(s.progress.into_iter().filter(|p| !p.trim().is_empty()));
        }
    }
    let timeline = inputs
        .iter()
        .enumerate()
        .map(|(i, x)| CrossStep {
            meeting_id: x.meeting_id.clone(),
            title: x.title.clone(),
            date: x.date.clone(),
            progress: steps.remove(&(i + 1)).unwrap_or_default(),
        })
        .collect();
    let actions = m
        .actions
        .into_iter()
        .filter_map(|a| {
            let refs = conv(&a.refs);
            if a.task.trim().is_empty() || refs.is_empty() {
                return None;
            }
            let done_refs = conv(&a.done_refs);
            // A tick by the user wins over the model.
            let ticked = inputs.iter().any(|x| {
                x.result.action_items.iter().any(|o| {
                    o.done
                        && refs.iter().any(|r| r.meeting_id == x.meeting_id && o.evidence.contains(&r.line))
                })
            });
            let status = if ticked {
                "done".to_string()
            } else {
                match a.status.as_str() {
                    "done" if !done_refs.is_empty() => "done".into(),
                    "done" | "maybe_done" => "maybe_done".into(),
                    _ => "open".into(),
                }
            };
            Some(CrossAction { task: a.task, owner: a.owner, due: a.due, status, refs, done_refs })
        })
        .collect();
    CrossResult {
        overview: m.overview,
        timeline,
        decisions: items(m.decisions),
        actions,
        open_questions: items(m.open_questions),
    }
}

/// Summarizes meetings (in date order) from their stored AI results.
pub async fn cross_summary(
    client: &dyn LlmClient,
    model: &str,
    inputs: &[CrossInput],
    progress: &mut (dyn FnMut(usize, usize) + Send),
) -> Result<(CrossResult, Usage)> {
    if inputs.len() < 2 {
        return Err(anyhow!("pick at least two meetings with AI results"));
    }
    let mut inputs = inputs.to_vec();
    for x in &mut inputs {
        x.lines = x.lines.intersection(&cited_lines(&x.result)).copied().collect();
    }
    let parse = |s: &str| -> Result<MCross> { Ok(serde_json::from_str(s)?) };
    let mut usage = Usage::default();
    let all: Vec<serde_json::Value> = inputs.iter().enumerate().map(|(i, x)| cross_input_json(i, x)).collect();
    let merged = if inputs.len() <= CROSS_MAX_DIRECT {
        let req = ChatRequest {
            model: model.into(),
            system: cross_prompt(),
            user: serde_json::to_string(&all)?,
            temperature: 0.2,
            disable_thinking: false,
        };
        let (m, u) = chat_validated(client, &req, parse).await?;
        usage += u;
        progress(1, 1);
        m
    } else {
        let batches: Vec<&[serde_json::Value]> = all.chunks(CROSS_BATCH).collect();
        let total = batches.len() + 1;
        let mut parts = Vec::new();
        for (i, b) in batches.iter().enumerate() {
            let req = ChatRequest {
                model: model.into(),
                system: cross_prompt(),
                user: serde_json::to_string(b)?,
                temperature: 0.2,
                disable_thinking: false,
            };
            let (m, u) = chat_validated(client, &req, parse).await?;
            usage += u;
            parts.push(m);
            progress(i + 1, total);
        }
        let req = ChatRequest {
            model: model.into(),
            system: cross_reduce_prompt(),
            user: serde_json::to_string(&parts)?,
            temperature: 0.2,
            disable_thinking: false,
        };
        let (m, u) = chat_validated(client, &req, parse).await?;
        usage += u;
        progress(total, total);
        m
    };
    Ok((validate_cross(merged, &inputs), usage))
}

pub fn estimate_cross(inputs: &[CrossInput], cal: Calibration) -> Estimate {
    let all: Vec<String> = inputs.iter().enumerate().map(|(i, x)| cross_input_json(i, x).to_string()).collect();
    let (pa, pb) = token_range(&cross_prompt());
    let (mut lo, mut hi, mut calls) = (0.0, 0.0, 0usize);
    let mut out_mid = 0.0;
    let batches: Vec<Vec<String>> = if inputs.len() <= CROSS_MAX_DIRECT {
        vec![all]
    } else {
        all.chunks(CROSS_BATCH).map(|c| c.to_vec()).collect()
    };
    for b in &batches {
        let (a, c) = token_range(&b.join(","));
        lo += pa + a;
        hi += pb + c;
        out_mid += ((a + c) / 2.0 * 0.35).max(400.0);
        calls += 1;
    }
    if batches.len() > 1 {
        let (a, b) = token_range(&cross_reduce_prompt());
        lo += a + out_mid * 0.9;
        hi += b + out_mid * 1.1;
        out_mid *= 1.5;
        calls += 1;
    }
    if let Some(r) = cal.input_ratio {
        let mid = (lo + hi) / 2.0 * r;
        lo = mid * 0.85;
        hi = mid * 1.15;
    }
    Estimate {
        calls,
        input: (lo.round() as u64, hi.round() as u64),
        output: ((out_mid * 0.6).round() as u64, (out_mid * 1.5).round() as u64),
        calibrated: cal.input_ratio.is_some(),
        reads_transcript: false,
    }
}

/// Hash of the members' stored AI results, to tell when a summary is stale.
pub fn members_hash(db: &Db, ids: &[String]) -> Result<String> {
    let mut h: u64 = 0xcbf29ce484222325;
    for id in ids {
        let mut st = db.conn.prepare("SELECT section,json FROM ai_outputs WHERE meeting_id=?1 ORDER BY section")?;
        let rows = st.query_map([id], |r| Ok(format!("{}\u{1f}{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut buf = format!("{id}\u{1e}");
        for r in rows {
            buf.push_str(&r?);
        }
        for b in buf.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    Ok(format!("{h:016x}"))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StoredCross {
    pub key: String,
    pub members: Vec<String>,
    pub member_hash: String,
    pub result: CrossResult,
    pub model: String,
    pub created_at: i64,
}

pub fn save_cross(db: &Db, key: &str, members: &[String], member_hash: &str, r: &CrossResult, model: &str) -> Result<()> {
    db.conn.execute(
        "INSERT INTO ai_cross(key,members,member_hash,json,model,created_at) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(key) DO UPDATE SET members=excluded.members, member_hash=excluded.member_hash, json=excluded.json,
         model=excluded.model, created_at=excluded.created_at",
        params![
            key,
            serde_json::to_string(members)?,
            member_hash,
            serde_json::to_string(r)?,
            model,
            chrono::Utc::now().timestamp_millis()
        ],
    )?;
    Ok(())
}

pub fn load_cross(db: &Db, key: &str) -> Result<Option<StoredCross>> {
    Ok(db
        .conn
        .query_row("SELECT key,members,member_hash,json,model,created_at FROM ai_cross WHERE key=?1", [key], |r| {
            Ok(StoredCross {
                key: r.get(0)?,
                members: serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default(),
                member_hash: r.get(2)?,
                result: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                model: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .optional()?)
}

/// Key of a manual selection of meetings.
pub fn ids_key(ids: &[String]) -> String {
    let mut v = ids.to_vec();
    v.sort();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in v.join(",").as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("ids:{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Decision, Topic};
    use crate::llm::mock::MockLlm;
    use crate::model::{ActionItem, EvidenceItem, TrackKind};

    fn seg(n: i64, who: &str, s: i64, e: i64, t: &str) -> Segment {
        Segment {
            id: 0,
            meeting_id: "m".into(),
            line_no: n,
            track_kind: TrackKind::Mic,
            speaker_id: Some(who.into()),
            start_ms: s,
            end_ms: e,
            lang: "zh".into(),
            text_raw: t.into(),
            text_final: t.into(),
            asr_engine: "t".into(),
        }
    }

    #[test]
    fn talk_and_glossary() {
        let s = vec![
            seg(1, "A", 0, 4000, "我们用 Kubernetes 部署"),
            seg(2, "A", 4000, 6000, "然后上线"),
            seg(3, "B", 6000, 7000, "好的"),
            seg(4, "A", 7000, 8000, "酷伯内踢斯 要升级"),
        ];
        let t = talk_stats(&s, UiLang::Zh);
        assert_eq!(t[0].speaker, "A");
        assert_eq!((t[0].ms, t[0].turns, t[0].longest_ms), (7000, 2, 6000));
        assert!((t[0].share - 0.875).abs() < 1e-9);
        let terms = vec![Term {
            id: "k".into(),
            domain_id: "web".into(),
            term: "Kubernetes".into(),
            aliases: vec!["酷伯内踢斯".into()],
            lang: String::new(),
            weight: 1.0,
            note: String::new(),
            source: "user".into(),
            source_url: String::new(),
        }];
        assert_eq!(glossary_hits(&s, &terms)[0].lines, vec![1, 4]);
    }

    #[test]
    fn qa_context_retrieves_for_long_meetings() {
        let short = vec![seg(1, "A", 0, 1000, "预算是十万")];
        assert!(qa_context(&short, "预算", UiLang::Zh).1);
        let mut long: Vec<Segment> =
            (1..=3000).map(|n| seg(n, "A", n * 1000, n * 1000 + 900, "这是一段和问题无关的普通讨论内容")).collect();
        long[2500].text_final = "老王说预算控制在十万以内".into();
        let (ctx, full) = qa_context(&long, "老王对预算怎么看", UiLang::Zh);
        assert!(!full);
        assert!(ctx.contains("老王说预算"));
        let (a, b) = token_range(&ctx);
        assert!((a + b) / 2.0 <= QA_CONTEXT_TOKENS + 1500.0);
    }

    #[tokio::test]
    async fn ask_checks_citations() {
        let s = vec![seg(1, "A", 0, 1000, "预算是十万"), seg(2, "B", 1000, 2000, "同意")];
        let m = MockLlm::new(vec![r#"{"answer":"十万","evidence":[1,99],"not_found":false}"#]);
        let (a, _) = ask(&m, "x", &s, UiLang::Zh, &[], "预算多少").await.unwrap();
        assert_eq!(a.evidence, vec![1]);
        let req = m.requests.lock().unwrap();
        assert!(req[0].user.starts_with("<transcript>"));
        assert!(estimate_qa(&s, "预算多少", UiLang::Zh, &[], Calibration::default()).input.0 > 0);
    }

    fn input(id: &str, done: bool) -> CrossInput {
        CrossInput {
            meeting_id: id.into(),
            title: id.into(),
            date: "2026-12-01".into(),
            lines: [1, 2, 3].into_iter().collect(),
            result: AiResult {
                summary: "s".into(),
                topics: vec![Topic { title: "t".into(), conclusions: vec![EvidenceItem { text: "c".into(), evidence: vec![1] }], ..Default::default() }],
                decisions: vec![Decision { text: "采用B".into(), reason: String::new(), evidence: vec![2] }],
                action_items: vec![ActionItem { task: "写文档".into(), owner: "A".into(), due: String::new(), evidence: vec![3], done }],
                ..Default::default()
            },
        }
    }

    #[tokio::test]
    async fn cross_summary_validates_refs_and_status() {
        let inputs = vec![input("m1", true), input("m2", false)];
        let resp = r#"{"overview":"进展顺利","timeline":[{"m":2,"progress":["定了方案"]},{"m":9,"progress":["x"]}],
          "decisions":[{"text":"采用B","refs":[{"m":1,"line":2},{"m":2,"line":77}]},{"text":"瞎编","refs":[{"m":5,"line":1}]}],
          "actions":[{"task":"写文档","owner":"A","status":"open","refs":[{"m":1,"line":3}]},
                     {"task":"测试","owner":"B","status":"done","refs":[{"m":2,"line":3}],"done_refs":[]}],
          "open_questions":[]}"#;
        let m = MockLlm::new(vec![resp]);
        let (r, _) = cross_summary(&m, "x", &inputs, &mut |_, _| {}).await.unwrap();
        assert_eq!(r.timeline.len(), 2);
        assert_eq!(r.timeline[1].progress, vec!["定了方案"]);
        assert_eq!(r.decisions.len(), 1);
        assert_eq!(r.decisions[0].refs, vec![Ref { meeting_id: "m1".into(), line: 2 }]);
        assert_eq!(r.actions[0].status, "done"); // ticked by the user in m1
        assert_eq!(r.actions[1].status, "maybe_done"); // "done" without a citation
        assert!(!m.requests.lock().unwrap()[0].user.contains("text_final"));
        let e = estimate_cross(&inputs, Calibration::default());
        assert_eq!(e.calls, 1);
        let many: Vec<CrossInput> = (0..35).map(|i| input(&format!("m{i}"), false)).collect();
        assert_eq!(estimate_cross(&many, Calibration::default()).calls, 5);
    }

    #[test]
    fn storage_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        let id = save_qa(&db, "m", "q", &QaAnswer { answer: "a".into(), evidence: vec![1], not_found: false }, "x").unwrap();
        assert_eq!(qa_list(&db, "m").unwrap()[0].id, id);
        delete_qa(&db, "m", Some(id)).unwrap();
        assert!(qa_list(&db, "m").unwrap().is_empty());
        let ids = vec!["b".to_string(), "a".to_string()];
        assert_eq!(ids_key(&ids), ids_key(&["a".to_string(), "b".to_string()]));
        save_cross(&db, "tag:x", &ids, "h", &CrossResult::default(), "x").unwrap();
        assert_eq!(load_cross(&db, "tag:x").unwrap().unwrap().members, ids);
        assert_eq!(members_hash(&db, &ids).unwrap().len(), 16);
    }
}
