//! AI processing module (product PRD 5.9, architecture PRD 4.11).
//!
//! Meeting-type templates, topic-structured minutes, action items, decisions,
//! open questions and a follow-up email draft, plus the usage side: token and
//! cost estimates before a run, a ledger of every LLM call after it, and
//! per-model prices. Every item cites transcript lines; items whose evidence
//! does not exist are dropped, and owners must be speakers or names that
//! appear in the transcript.

use crate::chunk::{make_chunks, Chunk};
use crate::db::Db;
use crate::llm::{chat_validated, ChatRequest, LlmClient, Usage};
use crate::model::{ActionItem, CloudPolicy, EvidenceItem, MeetingStatus, Minutes, Segment, UiLang, OWNER_TBD};
use anyhow::{anyhow, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Sections a template can produce. All but `email` come from one pass over
/// the transcript; `email` is written from the validated result.
pub const SECTIONS: &[&str] =
    &["topics", "decisions", "actions", "open_questions", "chapters", "speakers", "keywords", "signals", "email"];
/// Transcript sections (everything that reads the transcript).
pub const TRANSCRIPT_SECTIONS: &[&str] =
    &["topics", "decisions", "actions", "open_questions", "chapters", "speakers", "keywords", "signals"];
/// Chunk budget for the AI pass: large, so a one-hour meeting is one call
/// and topics can span the whole meeting.
pub const AI_CHUNK_TOKENS: usize = 24_000;
/// Feature names in the usage ledger.
pub const FEATURE_GENERATE: &str = "ai:generate";
pub const FEATURE_EMAIL: &str = "ai:email";
/// Max length of a custom template's extra instructions (characters).
pub const MAX_INSTRUCTIONS: usize = 2000;

// ---------------------------------------------------------------- templates

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Template {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub builtin: bool,
    /// Subset of [`SECTIONS`], in display order.
    pub sections: Vec<String>,
    /// Extra guidance for the model (meeting type focus or the user's own).
    #[serde(default)]
    pub instructions: String,
    /// "formal" or "brief".
    #[serde(default = "default_tone")]
    pub email_tone: String,
}

fn default_tone() -> String {
    "formal".into()
}

fn all_sections() -> Vec<String> {
    SECTIONS.iter().map(|s| s.to_string()).collect()
}

fn sections_of(v: &[&str]) -> Vec<String> {
    SECTIONS.iter().filter(|s| v.contains(s)).map(|s| s.to_string()).collect()
}

pub const DEFAULT_TEMPLATE: &str = "general";

/// The seven built-in meeting types.
pub fn builtin_templates() -> Vec<Template> {
    let t = |id: &str, name: &str, sections: Vec<String>, instructions: &str, tone: &str| Template {
        id: id.into(),
        name: name.into(),
        builtin: true,
        sections,
        instructions: instructions.into(),
        email_tone: tone.into(),
    };
    vec![
        t("general", "通用", all_sections(), "General meeting.", "formal"),
        t(
            "weekly",
            "周会",
            all_sections(),
            "Weekly team meeting. Make topics follow workstreams or people. For each, capture progress since last week, blockers and next week's plan.",
            "brief",
        ),
        t(
            "review",
            "项目评审",
            all_sections(),
            "Project or design review. For each topic record what was reviewed, the issues found and the verdict (approved, approved with changes, rejected, or pending). Decisions should carry the stated reasons.",
            "formal",
        ),
        t(
            "client",
            "客户拜访",
            all_sections(),
            "Customer visit or sales call. Capture the customer's needs, pain points, objections and any commitments made by either side. In action items make clear whether the owner is on the customer side or ours.",
            "formal",
        ),
        t(
            "interview",
            "面试",
            sections_of(&["topics", "decisions", "open_questions", "actions", "chapters", "speakers", "keywords"]),
            "Job interview. Topics are the areas or questions covered; conclusions note the candidate's strengths and concerns as stated by the interviewers. A decision is a hiring recommendation only if one was stated. Never infer age, gender, ethnicity, health or other personal characteristics.",
            "formal",
        ),
        t(
            "training",
            "培训",
            sections_of(&["topics", "actions", "open_questions", "chapters", "keywords", "email"]),
            "Training session. Topics are the knowledge points taught, points are the key takeaways, open questions are attendee questions left unanswered, actions are homework or follow-ups.",
            "brief",
        ),
        t(
            "one_on_one",
            "一对一",
            sections_of(&["topics", "actions", "open_questions", "decisions", "chapters", "speakers"]),
            "One-on-one meeting. Focus on feedback given, concerns raised, growth goals and agreed follow-ups.",
            "brief",
        ),
    ]
}

/// Checks a user template; returns it cleaned (known sections, in order).
pub fn clean_template(mut t: Template) -> Result<Template> {
    t.name = t.name.trim().to_string();
    if t.name.is_empty() {
        return Err(anyhow!("template name is empty"));
    }
    if t.instructions.chars().count() > MAX_INSTRUCTIONS {
        return Err(anyhow!("instructions are longer than {MAX_INSTRUCTIONS} characters"));
    }
    let want: HashSet<String> = t.sections.iter().cloned().collect();
    t.sections = SECTIONS.iter().filter(|s| want.contains(**s)).map(|s| s.to_string()).collect();
    if t.sections.is_empty() {
        return Err(anyhow!("pick at least one section"));
    }
    if t.email_tone != "brief" {
        t.email_tone = "formal".into();
    }
    t.builtin = false;
    Ok(t)
}

// ---------------------------------------------------------------- result types

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Topic {
    pub title: String,
    #[serde(default)]
    pub start_line: i64,
    #[serde(default)]
    pub end_line: i64,
    #[serde(default)]
    pub conclusions: Vec<EvidenceItem>,
    #[serde(default)]
    pub points: Vec<EvidenceItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Decision {
    pub text: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub evidence: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct OpenQuestion {
    pub text: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub evidence: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Chapter {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub start_line: i64,
    #[serde(default)]
    pub end_line: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SpeakerPoints {
    pub speaker: String,
    #[serde(default)]
    pub points: Vec<EvidenceItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Keyword {
    pub term: String,
    /// term, person, org, product or other.
    #[serde(default)]
    pub kind: String,
    /// Lines where the keyword occurs (computed locally).
    #[serde(default)]
    pub lines: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Signal {
    /// disagreement, risk, concern or tension.
    #[serde(default)]
    pub kind: String,
    /// high, medium or low.
    #[serde(default)]
    pub level: String,
    pub text: String,
    #[serde(default)]
    pub evidence: Vec<i64>,
}

/// Output of one AI pass. Only the requested sections are filled.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct AiResult {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub topics: Vec<Topic>,
    #[serde(default)]
    pub risks: Vec<EvidenceItem>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub action_items: Vec<ActionItem>,
    #[serde(default)]
    pub open_questions: Vec<OpenQuestion>,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub speakers: Vec<SpeakerPoints>,
    #[serde(default)]
    pub keywords: Vec<Keyword>,
    #[serde(default)]
    pub signals: Vec<Signal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Email {
    pub subject: String,
    pub body: String,
}

impl AiResult {
    /// Minutes in the existing schema (summary tab, translation, exports).
    pub fn to_minutes(&self) -> Minutes {
        Minutes {
            summary: self.summary.clone(),
            decisions: self
                .decisions
                .iter()
                .map(|d| EvidenceItem {
                    text: if d.reason.is_empty() { d.text.clone() } else { format!("{}（{}）", d.text, d.reason) },
                    evidence: d.evidence.clone(),
                })
                .collect(),
            action_items: self.action_items.clone(),
            risks: self.risks.clone(),
            open_questions: self
                .open_questions
                .iter()
                .map(|q| EvidenceItem { text: q.text.clone(), evidence: q.evidence.clone() })
                .collect(),
            source: "cloud".into(),
        }
    }
}

// ---------------------------------------------------------------- validation

struct Check {
    lines: HashSet<i64>,
    transcript: String,
    speakers: HashSet<String>,
    texts: Vec<(i64, String)>,
}

impl Check {
    fn new(segments: &[Segment]) -> Self {
        Self {
            lines: segments.iter().map(|s| s.line_no).collect(),
            transcript: segments.iter().map(|s| s.text_final.as_str()).collect::<Vec<_>>().join("\n"),
            speakers: segments.iter().filter_map(|s| s.speaker_id.clone()).collect(),
            texts: segments.iter().map(|s| (s.line_no, s.text_final.to_lowercase())).collect(),
        }
    }
    fn lines_with(&self, term: &str, allow: Option<&HashSet<i64>>) -> Vec<i64> {
        let t = term.to_lowercase();
        self.texts
            .iter()
            .filter(|(n, x)| x.contains(&t) && allow.is_none_or(|a| a.contains(n)))
            .map(|(n, _)| *n)
            .collect()
    }
    fn ev(&self, ev: &[i64], allow: Option<&HashSet<i64>>) -> Vec<i64> {
        let mut v: Vec<i64> =
            ev.iter().copied().filter(|n| self.lines.contains(n) && allow.is_none_or(|a| a.contains(n))).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    fn name_ok(&self, n: &str) -> bool {
        let n = n.trim();
        !n.is_empty() && (self.speakers.contains(n) || self.transcript.contains(n))
    }
    fn items(&self, v: Vec<EvidenceItem>, allow: Option<&HashSet<i64>>) -> Vec<EvidenceItem> {
        v.into_iter()
            .filter_map(|mut i| {
                i.evidence = self.ev(&i.evidence, allow);
                (!i.evidence.is_empty() && !i.text.trim().is_empty()).then_some(i)
            })
            .collect()
    }
}

/// Drops items without valid evidence, fixes owners and topic ranges.
/// `allow` limits citations to the lines of one chunk.
fn validate(r: AiResult, segments: &[Segment], allow: Option<&HashSet<i64>>) -> AiResult {
    let c = Check::new(segments);
    let topics = r
        .topics
        .into_iter()
        .filter_map(|mut t| {
            t.conclusions = c.items(t.conclusions, allow);
            t.points = c.items(t.points, allow);
            let cited: Vec<i64> = t.conclusions.iter().chain(&t.points).flat_map(|i| i.evidence.iter().copied()).collect();
            if t.title.trim().is_empty() || cited.is_empty() {
                return None;
            }
            let (lo, hi) = (*cited.iter().min().unwrap(), *cited.iter().max().unwrap());
            if !c.lines.contains(&t.start_line) || t.start_line > lo {
                t.start_line = lo;
            }
            if !c.lines.contains(&t.end_line) || t.end_line < hi || t.end_line < t.start_line {
                t.end_line = hi;
            }
            Some(t)
        })
        .collect();
    let decisions = r
        .decisions
        .into_iter()
        .filter_map(|mut d| {
            d.evidence = c.ev(&d.evidence, allow);
            (!d.evidence.is_empty() && !d.text.trim().is_empty()).then_some(d)
        })
        .collect();
    let action_items = r
        .action_items
        .into_iter()
        .filter_map(|mut a| {
            a.evidence = c.ev(&a.evidence, allow);
            if a.evidence.is_empty() || a.task.trim().is_empty() {
                return None;
            }
            if !c.name_ok(&a.owner) {
                a.owner = OWNER_TBD.into();
            }
            a.due = a.due.trim().to_string();
            Some(a)
        })
        .collect();
    let open_questions = r
        .open_questions
        .into_iter()
        .filter_map(|mut q| {
            q.evidence = c.ev(&q.evidence, allow);
            if q.evidence.is_empty() || q.text.trim().is_empty() {
                return None;
            }
            if !c.name_ok(&q.owner) {
                q.owner = String::new();
            }
            Some(q)
        })
        .collect();
    // Chapters: sorted, contiguous, covering the cited range.
    let order: Vec<i64> = {
        let mut v: Vec<i64> = c.lines.iter().copied().filter(|n| allow.is_none_or(|a| a.contains(n))).collect();
        v.sort_unstable();
        v
    };
    let mut chapters: Vec<Chapter> = r
        .chapters
        .into_iter()
        .filter(|ch| !ch.title.trim().is_empty())
        .map(|mut ch| {
            // Snap to the nearest existing line at or after the given start.
            ch.start_line = order.iter().copied().find(|n| *n >= ch.start_line).unwrap_or(*order.last().unwrap_or(&0));
            ch
        })
        .collect();
    chapters.sort_by_key(|c| c.start_line);
    chapters.dedup_by_key(|c| c.start_line);
    if let (Some(first), Some(last)) = (order.first(), order.last()) {
        if let Some(ch) = chapters.first_mut() {
            ch.start_line = *first;
        }
        let n = chapters.len();
        for i in 0..n {
            chapters[i].end_line = if i + 1 < n {
                let next = chapters[i + 1].start_line;
                order.iter().copied().rev().find(|x| *x < next).unwrap_or(chapters[i].start_line)
            } else {
                *last
            };
        }
    }
    let speakers = r
        .speakers
        .into_iter()
        .filter_map(|mut sp| {
            let name = sp.speaker.trim().to_string();
            let known = if c.speakers.is_empty() { c.name_ok(&name) } else { c.speakers.contains(&name) };
            if !known {
                return None;
            }
            sp.speaker = name;
            sp.points = c.items(sp.points, allow);
            (!sp.points.is_empty()).then_some(sp)
        })
        .collect();
    let mut seen = HashSet::new();
    let keywords = r
        .keywords
        .into_iter()
        .filter_map(|mut k| {
            k.term = k.term.trim().to_string();
            if k.term.chars().count() < 2 || !seen.insert(k.term.to_lowercase()) {
                return None;
            }
            k.lines = c.lines_with(&k.term, allow);
            if !["term", "person", "org", "product", "other"].contains(&k.kind.as_str()) {
                k.kind = "other".into();
            }
            (!k.lines.is_empty()).then_some(k)
        })
        .collect();
    let signals = r
        .signals
        .into_iter()
        .filter_map(|mut x| {
            x.evidence = c.ev(&x.evidence, allow);
            if x.evidence.is_empty() || x.text.trim().is_empty() {
                return None;
            }
            if !["disagreement", "risk", "concern", "tension"].contains(&x.kind.as_str()) {
                x.kind = "risk".into();
            }
            if !["high", "medium", "low"].contains(&x.level.as_str()) {
                x.level = "medium".into();
            }
            Some(x)
        })
        .collect();
    AiResult {
        summary: r.summary,
        topics,
        risks: c.items(r.risks, allow),
        decisions,
        action_items,
        open_questions,
        chapters,
        speakers,
        keywords,
        signals,
    }
}

/// Keeps only the given transcript sections.
fn keep_sections(mut r: AiResult, sections: &[String]) -> AiResult {
    let has = |s: &str| sections.iter().any(|x| x == s);
    if !has("topics") {
        r.summary.clear();
        r.topics.clear();
        r.risks.clear();
    }
    if !has("decisions") {
        r.decisions.clear();
    }
    if !has("actions") {
        r.action_items.clear();
    }
    if !has("open_questions") {
        r.open_questions.clear();
    }
    if !has("chapters") {
        r.chapters.clear();
    }
    if !has("speakers") {
        r.speakers.clear();
    }
    if !has("keywords") {
        r.keywords.clear();
    }
    if !has("signals") {
        r.signals.clear();
    }
    r
}

// ---------------------------------------------------------------- prompts

fn schema(sections: &[String]) -> String {
    let has = |s: &str| sections.iter().any(|x| x == s);
    let mut parts = Vec::new();
    if has("topics") {
        parts.push(r#""summary":"","topics":[{"title":"","start_line":1,"end_line":9,"conclusions":[{"text":"","evidence":[1]}],"points":[{"text":"","evidence":[1]}]}],"risks":[{"text":"","evidence":[1]}]"#);
    }
    if has("decisions") {
        parts.push(r#""decisions":[{"text":"","reason":"","evidence":[1]}]"#);
    }
    if has("actions") {
        parts.push(r#""action_items":[{"task":"","owner":"","due":"","evidence":[1]}]"#);
    }
    if has("open_questions") {
        parts.push(r#""open_questions":[{"text":"","owner":"","evidence":[1]}]"#);
    }
    if has("chapters") {
        parts.push(r#""chapters":[{"title":"","summary":"","start_line":1}]"#);
    }
    if has("speakers") {
        parts.push(r#""speakers":[{"speaker":"","points":[{"text":"","evidence":[1]}]}]"#);
    }
    if has("keywords") {
        parts.push(r#""keywords":[{"term":"","kind":"term"}]"#);
    }
    if has("signals") {
        parts.push(r#""signals":[{"kind":"disagreement","level":"medium","text":"","evidence":[1]}]"#);
    }
    format!("{{{}}}", parts.join(","))
}

fn guidance(sections: &[String]) -> String {
    let has = |s: &str| sections.iter().any(|x| x == s);
    let mut g = Vec::new();
    if has("topics") {
        g.push("- summary: the whole meeting in at most 300 characters.\n- topics: the agenda topics in the order discussed; start_line and end_line are the first and last line of the topic; conclusions are what was concluded, points the key discussion points.\n- risks: risks or concerns raised.");
    }
    if has("decisions") {
        g.push("- decisions: what was decided; reason only if a reason was stated.");
    }
    if has("actions") {
        g.push("- action_items: task, owner and due date as stated; leave owner or due empty when not stated.");
    }
    if has("open_questions") {
        g.push("- open_questions: questions left unresolved or needing follow-up; owner only if someone was named to follow up.");
    }
    if has("chapters") {
        g.push("- chapters: split the meeting in time order into chapters of roughly 3-10 minutes each; start_line is the chapter's first line; summary is one sentence.");
    }
    if has("speakers") {
        g.push("- speakers: for each speaker label, 2-5 main points or positions they expressed.");
    }
    if has("keywords") {
        g.push("- keywords: 10-30 key terms and proper nouns exactly as written in the transcript; kind is term, person, org, product or other.");
    }
    if has("signals") {
        g.push("- signals: passages with clear disagreement, risk, concern or tension; level high, medium or low; text says what and why. Describe the passage, never label a person's character or emotions.");
    }
    g.join("\n")
}

pub fn system_prompt(t: &Template, sections: &[String], part: Option<(usize, usize)>) -> String {
    let part = part
        .map(|(i, n)| format!("\nThis is part {} of {} of a long meeting; extract only from this part.", i + 1, n))
        .unwrap_or_default();
    format!(
        r#"You turn a meeting transcript into structured minutes. Lines look like `L0123 [hh:mm:ss] [speaker] text`.
Lines inside <context readonly> are context only; do not cite them.
Meeting type: {name}. {instr}
Rules:
- Every item MUST cite the supporting line numbers in "evidence" as integers (L0123 -> 123). Items without evidence are discarded.
- Never invent facts, owners, dates or reasons that are not in the transcript.
- An owner must be a speaker label or a person named in the transcript.
- Write in the transcript's main language.
{guide}{part}
Return JSON only, with these keys:
{schema}"#,
        name = t.name,
        instr = t.instructions.trim(),
        guide = guidance(sections),
        schema = schema(sections),
    )
}

pub fn reduce_prompt(t: &Template, sections: &[String]) -> String {
    format!(
        r#"You merge partial structured minutes extracted from consecutive parts of one meeting (type: {name}).
- Merge duplicate items, and topics that continue across parts: union their evidence; a merged topic's start_line is the smallest and end_line the largest.
- Keep chapters in time order (merge a chapter split across parts); merge speakers by name; merge keywords.
- If items contradict, keep the later one.
- Keep every evidence array; never invent new line numbers.
- Write one summary of the whole meeting in at most 300 characters.
Return JSON only, with these keys:
{schema}"#,
        name = t.name,
        schema = schema(sections),
    )
}

pub fn email_prompt(t: &Template, tone: &str, lang: &str) -> String {
    let tone = if tone == "brief" { "brief and friendly" } else { "formal and polite" };
    let lang = if lang.is_empty() { "the same language as the minutes".to_string() } else { lang.to_string() };
    format!(
        r#"You write a follow-up email to the participants of a meeting (type: {name}), based only on the minutes JSON given.
Tone: {tone}. Language: {lang}.
Include a short opening, the summary, decisions, action items with owner and due date, and open questions, as far as the minutes have them.
Do not add facts that are not in the minutes. Do not mention line numbers. Do not invent recipient names; open with a generic greeting.
Return JSON only: {{"subject":"","body":""}} where body is plain text with line breaks."#,
        name = t.name,
    )
}

fn parse_result(s: &str) -> Result<AiResult> {
    Ok(serde_json::from_str::<AiResult>(s)?)
}

fn parse_email(s: &str) -> Result<Email> {
    let e: Email = serde_json::from_str(s)?;
    if e.body.trim().is_empty() {
        return Err(anyhow!("body is empty"));
    }
    Ok(e)
}

// ---------------------------------------------------------------- generation

#[derive(Debug, Clone)]
pub struct GenOptions {
    pub model: String,
    pub template: Template,
    /// Transcript sections to produce (subset of [`TRANSCRIPT_SECTIONS`]).
    pub sections: Vec<String>,
    pub ui_lang: UiLang,
    pub chunk_tokens: usize,
}

impl GenOptions {
    pub fn new(model: &str, template: Template, sections: Vec<String>, ui_lang: UiLang) -> Self {
        Self { model: model.into(), template, sections, ui_lang, chunk_tokens: AI_CHUNK_TOKENS }
    }
}

/// Reads the transcript and produces the requested sections.
/// `progress(done, total)` is called after each call.
pub async fn generate(
    client: &dyn LlmClient,
    segments: &[Segment],
    opt: &GenOptions,
    progress: &mut (dyn FnMut(usize, usize) + Send),
) -> Result<(AiResult, Usage)> {
    let sections: Vec<String> =
        opt.sections.iter().filter(|s| TRANSCRIPT_SECTIONS.contains(&s.as_str())).cloned().collect();
    if sections.is_empty() || segments.is_empty() {
        return Ok((AiResult::default(), Usage::default()));
    }
    let chunks = make_chunks(segments, opt.chunk_tokens, opt.ui_lang);
    let n = chunks.len();
    let total = n + usize::from(n > 1);
    let mut usage = Usage::default();
    let mut parts = Vec::with_capacity(n);
    for (i, ch) in chunks.iter().enumerate() {
        let req = ChatRequest {
            model: opt.model.clone(),
            system: system_prompt(&opt.template, &sections, (n > 1).then_some((i, n))),
            user: ch.text.clone(),
            temperature: 0.2,
            disable_thinking: false,
        };
        let (r, u) = chat_validated(client, &req, parse_result).await?;
        usage += u;
        let allow: HashSet<i64> = ch.editable.iter().copied().collect();
        parts.push(validate(r, segments, Some(&allow)));
        progress(i + 1, total);
    }
    let merged = if n == 1 {
        parts.pop().unwrap()
    } else {
        let req = ChatRequest {
            model: opt.model.clone(),
            system: reduce_prompt(&opt.template, &sections),
            user: serde_json::to_string(&parts)?,
            temperature: 0.2,
            disable_thinking: false,
        };
        let (r, u) = chat_validated(client, &req, parse_result).await?;
        usage += u;
        progress(total, total);
        r
    };
    Ok((keep_sections(validate(merged, segments, None), &sections), usage))
}

/// What the email is written from: the result without evidence numbers.
fn email_input(title: &str, date: &str, r: &AiResult) -> String {
    let strip = |v: &[EvidenceItem]| v.iter().map(|i| i.text.clone()).collect::<Vec<_>>();
    serde_json::json!({
        "meeting": title,
        "date": date,
        "summary": r.summary,
        "topics": r.topics.iter().map(|t| serde_json::json!({"title": t.title, "conclusions": strip(&t.conclusions)})).collect::<Vec<_>>(),
        "decisions": r.decisions.iter().map(|d| serde_json::json!({"text": d.text, "reason": d.reason})).collect::<Vec<_>>(),
        "action_items": r.action_items.iter().map(|a| serde_json::json!({"task": a.task, "owner": a.owner, "due": a.due})).collect::<Vec<_>>(),
        "open_questions": r.open_questions.iter().map(|q| q.text.clone()).collect::<Vec<_>>(),
    })
    .to_string()
}

/// Writes the follow-up email from a validated result. `lang` is a language
/// name for the prompt ("" = same as the minutes).
#[allow(clippy::too_many_arguments)]
pub async fn draft_email(
    client: &dyn LlmClient,
    model: &str,
    t: &Template,
    tone: &str,
    lang: &str,
    title: &str,
    date: &str,
    r: &AiResult,
) -> Result<(Email, Usage)> {
    let req = ChatRequest {
        model: model.into(),
        system: email_prompt(t, tone, lang),
        user: email_input(title, date, r),
        temperature: 0.4,
        disable_thinking: true,
    };
    chat_validated(client, &req, parse_email).await
}

// ---------------------------------------------------------------- estimates

/// Token range of a text: CJK and kana 0.6-1 token per character, other
/// text about one token per 3.5-4.5 characters.
pub fn token_range(s: &str) -> (f64, f64) {
    let (mut wide, mut other) = (0usize, 0usize);
    for c in s.chars() {
        if c.is_ascii() {
            other += 1;
        } else {
            wide += 1;
        }
    }
    (wide as f64 * 0.6 + other as f64 / 4.5, wide as f64 * 1.0 + other as f64 / 3.5)
}

pub fn token_mid(s: &str) -> u64 {
    let (lo, hi) = token_range(s);
    ((lo + hi) / 2.0).round() as u64
}

/// Correction factors learned from the ledger.
#[derive(Debug, Clone, Copy, Serialize, Default, PartialEq)]
pub struct Calibration {
    /// Median of actual / estimated input tokens (None: not enough data).
    pub input_ratio: Option<f64>,
    /// Median of output / input tokens of `ai:generate` calls.
    pub output_ratio: Option<f64>,
    pub samples: usize,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Estimate {
    pub calls: usize,
    pub input: (u64, u64),
    pub output: (u64, u64),
    pub calibrated: bool,
    /// True when the run re-reads the transcript.
    pub reads_transcript: bool,
}

fn section_weight(sections: &[String]) -> f64 {
    sections
        .iter()
        .map(|s| match s.as_str() {
            "topics" => 0.10,
            "decisions" => 0.02,
            "actions" => 0.03,
            "open_questions" => 0.02,
            "chapters" => 0.04,
            "speakers" => 0.04,
            "keywords" => 0.02,
            "signals" => 0.03,
            _ => 0.0,
        })
        .sum()
}

/// Estimates one run. `sections` may include `email`; `existing` is the stored
/// result the email is written from when the transcript is not re-read.
pub fn estimate(
    segments: &[Segment],
    t: &Template,
    sections: &[String],
    ui_lang: UiLang,
    existing: Option<&AiResult>,
    cal: Calibration,
) -> Estimate {
    let tsec: Vec<String> = sections.iter().filter(|s| TRANSCRIPT_SECTIONS.contains(&s.as_str())).cloned().collect();
    let mut calls = 0usize;
    let (mut in_lo, mut in_hi, mut out_lo, mut out_hi) = (0.0, 0.0, 0.0, 0.0);
    let mut gen_out_mid = 0.0;
    let out_for = |input_mid: f64, secs: &[String]| -> (f64, f64) {
        match cal.output_ratio {
            Some(r) => (input_mid * r * 0.7, input_mid * r * 1.3),
            None => {
                let m = (input_mid * section_weight(secs)).max(80.0 * secs.len() as f64) + 30.0;
                (m * 0.6, m * 1.5)
            }
        }
    };
    if !tsec.is_empty() && !segments.is_empty() {
        let chunks: Vec<Chunk> = make_chunks(segments, AI_CHUNK_TOKENS, ui_lang);
        let n = chunks.len();
        let mut part_out = 0.0;
        for (i, ch) in chunks.iter().enumerate() {
            let sys = system_prompt(t, &tsec, (n > 1).then_some((i, n)));
            let (a, b) = token_range(&sys);
            let (c, d) = token_range(&ch.text);
            in_lo += a + c;
            in_hi += b + d;
            let (ol, oh) = out_for((c + d) / 2.0, &tsec);
            out_lo += ol;
            out_hi += oh;
            part_out += (ol + oh) / 2.0;
        }
        calls += n;
        if n > 1 {
            let (a, b) = token_range(&reduce_prompt(t, &tsec));
            in_lo += a + part_out * 0.9;
            in_hi += b + part_out * 1.1;
            out_lo += part_out * 0.5;
            out_hi += part_out * 0.9;
            calls += 1;
        }
        gen_out_mid = (out_lo + out_hi) / 2.0;
    }
    if sections.iter().any(|s| s == "email") {
        let src = if tsec.is_empty() {
            existing.map(|r| token_mid(&email_input("", "", r)) as f64).unwrap_or(500.0)
        } else {
            gen_out_mid * 0.8
        };
        let (a, b) = token_range(&email_prompt(t, &t.email_tone, ""));
        in_lo += a + src * 0.8;
        in_hi += b + src * 1.2;
        out_lo += 300.0;
        out_hi += 900.0;
        calls += 1;
    }
    if let Some(r) = cal.input_ratio {
        let mid = (in_lo + in_hi) / 2.0 * r;
        in_lo = mid * 0.85;
        in_hi = mid * 1.15;
    }
    Estimate {
        calls,
        input: (in_lo.round() as u64, in_hi.round() as u64),
        output: (out_lo.round() as u64, out_hi.round() as u64),
        calibrated: cal.input_ratio.is_some(),
        reads_transcript: !tsec.is_empty(),
    }
}

// ---------------------------------------------------------------- prices

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Price {
    /// Per 1M input tokens.
    pub input: f64,
    /// Per 1M output tokens.
    pub output: f64,
    /// "CNY", "USD" or "JPY".
    pub currency: String,
}

pub const CURRENCIES: &[&str] = &["CNY", "USD", "JPY"];

impl Price {
    pub fn cost(&self, tokens_in: u64, tokens_out: u64) -> f64 {
        (tokens_in as f64 * self.input + tokens_out as f64 * self.output) / 1_000_000.0
    }
}

/// Default amount above which a manual run asks for confirmation.
pub fn default_confirm_over(currency: &str) -> f64 {
    match currency {
        "USD" => 0.15,
        "JPY" => 20.0,
        _ => 1.0,
    }
}

pub fn prices(db: &Db) -> Result<BTreeMap<String, Price>> {
    let mut st = db.conn.prepare("SELECT model,input,output,currency FROM model_prices ORDER BY model")?;
    let v = st
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, Price { input: r.get(1)?, output: r.get(2)?, currency: r.get(3)? }))
        })?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok(v)
}

/// Replaces the user's prices.
pub fn set_prices(db: &Db, p: &BTreeMap<String, Price>) -> Result<()> {
    db.conn.execute("DELETE FROM model_prices", [])?;
    for (m, x) in p {
        if m.trim().is_empty() || x.input < 0.0 || x.output < 0.0 || !CURRENCIES.contains(&x.currency.as_str()) {
            return Err(anyhow!("invalid price for {m}"));
        }
        db.conn.execute(
            "INSERT INTO model_prices(model,input,output,currency) VALUES(?1,?2,?3,?4)",
            params![m.trim(), x.input, x.output, x.currency],
        )?;
    }
    Ok(())
}

/// The user's price for a model, else the preset (USD) price.
pub fn price_for(db: &Db, model: &str, presets: &HashMap<String, (f64, f64)>) -> Result<Option<Price>> {
    let user = db
        .conn
        .query_row("SELECT input,output,currency FROM model_prices WHERE model=?1", [model], |r| {
            Ok(Price { input: r.get(0)?, output: r.get(1)?, currency: r.get(2)? })
        })
        .optional()?;
    Ok(user.or_else(|| presets.get(model).map(|(i, o)| Price { input: *i, output: *o, currency: "USD".into() })))
}

// ---------------------------------------------------------------- usage ledger

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct UsageRecord {
    pub ts: i64,
    pub meeting_id: Option<String>,
    pub feature: String,
    pub provider: String,
    pub model: String,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: f64,
    pub currency: String,
    pub est_in: u64,
    pub ms: u64,
}

pub fn record_usage(db: &Db, r: &UsageRecord) -> Result<()> {
    db.conn.execute(
        "INSERT INTO llm_usage(ts,meeting_id,feature,provider,model,tokens_in,tokens_out,cost,currency,est_in,ms)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            r.ts,
            r.meeting_id,
            r.feature,
            r.provider,
            r.model,
            r.tokens_in as i64,
            r.tokens_out as i64,
            r.cost,
            r.currency,
            r.est_in as i64,
            r.ms as i64
        ],
    )?;
    Ok(())
}

/// One group of the usage summary. `cost` is per currency.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct UsageGroup {
    pub key: String,
    pub label: String,
    pub calls: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost: BTreeMap<String, f64>,
}

/// Totals between `from` and `to` (unix ms, inclusive-exclusive), grouped by
/// "day" (shifted by `tz_min` minutes east of UTC), "feature", "model",
/// "meeting" or "all".
pub fn usage_summary(db: &Db, from: i64, to: i64, group: &str, tz_min: i64) -> Result<Vec<UsageGroup>> {
    let key = match group {
        "day" => format!("strftime('%Y-%m-%d', (u.ts/1000) + {}, 'unixepoch')", tz_min * 60),
        "feature" => "u.feature".to_string(),
        "model" => "u.model".to_string(),
        "meeting" => "COALESCE(u.meeting_id,'')".to_string(),
        _ => "'all'".to_string(),
    };
    let sql = format!(
        "SELECT {key} AS k, MAX(COALESCE(m.title,'')), MAX(u.meeting_deleted), COUNT(*), SUM(u.tokens_in), SUM(u.tokens_out), u.currency, SUM(u.cost)
         FROM llm_usage u LEFT JOIN meetings m ON m.id=u.meeting_id
         WHERE u.ts>=?1 AND u.ts<?2 GROUP BY k, u.currency ORDER BY k"
    );
    let mut st = db.conn.prepare(&sql)?;
    let rows = st
        .query_map(params![from, to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, f64>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out: Vec<UsageGroup> = Vec::new();
    for (k, title, deleted, calls, tin, tout, cur, cost) in rows {
        if out.last().is_none_or(|g| g.key != k) {
            let label = if group == "meeting" {
                if k.is_empty() {
                    "—".into()
                } else if deleted > 0 && title.is_empty() {
                    "(已删除)".into()
                } else {
                    title
                }
            } else {
                k.clone()
            };
            out.push(UsageGroup { key: k.clone(), label, ..Default::default() });
        }
        let g = out.last_mut().unwrap();
        g.calls += calls as u64;
        g.tokens_in += tin as u64;
        g.tokens_out += tout as u64;
        *g.cost.entry(cur).or_default() += cost;
    }
    Ok(out)
}

/// Every ledger row in a time range, oldest first (CSV export).
pub fn usage_rows(db: &Db, from: i64, to: i64) -> Result<Vec<UsageRecord>> {
    let mut st = db.conn.prepare(
        "SELECT ts,meeting_id,feature,provider,model,tokens_in,tokens_out,cost,currency,est_in,ms
         FROM llm_usage WHERE ts>=?1 AND ts<?2 ORDER BY ts,id",
    )?;
    let v = st
        .query_map(params![from, to], |r| {
            Ok(UsageRecord {
                ts: r.get(0)?,
                meeting_id: r.get(1)?,
                feature: r.get(2)?,
                provider: r.get(3)?,
                model: r.get(4)?,
                tokens_in: r.get::<_, i64>(5)? as u64,
                tokens_out: r.get::<_, i64>(6)? as u64,
                cost: r.get(7)?,
                currency: r.get(8)?,
                est_in: r.get::<_, i64>(9)? as u64,
                ms: r.get::<_, i64>(10)? as u64,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(v)
}

/// Usage of one meeting, by feature.
pub fn meeting_usage(db: &Db, meeting_id: &str) -> Result<Vec<UsageGroup>> {
    let mut st = db.conn.prepare(
        "SELECT feature, COUNT(*), SUM(tokens_in), SUM(tokens_out), currency, SUM(cost)
         FROM llm_usage WHERE meeting_id=?1 GROUP BY feature, currency ORDER BY feature",
    )?;
    let rows = st
        .query_map([meeting_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out: Vec<UsageGroup> = Vec::new();
    for (k, calls, tin, tout, cur, cost) in rows {
        if out.last().is_none_or(|g| g.key != k) {
            out.push(UsageGroup { key: k.clone(), label: k, ..Default::default() });
        }
        let g = out.last_mut().unwrap();
        g.calls += calls as u64;
        g.tokens_in += tin as u64;
        g.tokens_out += tout as u64;
        *g.cost.entry(cur).or_default() += cost;
    }
    Ok(out)
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(v[v.len() / 2])
}

/// Calibration from the last 20 calls of a model.
pub fn calibration(db: &Db, model: &str) -> Result<Calibration> {
    let mut st = db.conn.prepare(
        "SELECT tokens_in, est_in FROM llm_usage WHERE model=?1 AND est_in>0 AND tokens_in>0 ORDER BY id DESC LIMIT 20",
    )?;
    let ins: Vec<f64> = st
        .query_map([model], |r| Ok(r.get::<_, i64>(0)? as f64 / r.get::<_, i64>(1)? as f64))?
        .collect::<rusqlite::Result<_>>()?;
    let mut st = db.conn.prepare(
        "SELECT tokens_out, tokens_in FROM llm_usage WHERE model=?1 AND feature=?2 AND tokens_in>0 ORDER BY id DESC LIMIT 20",
    )?;
    let outs: Vec<f64> = st
        .query_map(params![model, FEATURE_GENERATE], |r| Ok(r.get::<_, i64>(0)? as f64 / r.get::<_, i64>(1)? as f64))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Calibration {
        samples: ins.len(),
        input_ratio: if ins.len() >= 2 { median(ins) } else { None },
        output_ratio: if outs.len() >= 2 { median(outs) } else { None },
    })
}

/// Called after each successful LLM call: (request, usage, milliseconds).
pub type UsageSink = Arc<dyn Fn(&ChatRequest, &Usage, u64) + Send + Sync>;

/// Wraps a client so that every call lands in the usage ledger.
pub struct Recording<C> {
    pub inner: C,
    pub sink: UsageSink,
}

#[async_trait::async_trait]
impl<C: LlmClient> LlmClient for Recording<C> {
    async fn chat_json(&self, req: &ChatRequest) -> Result<(String, Usage)> {
        let t = Instant::now();
        let r = self.inner.chat_json(req).await?;
        (self.sink)(req, &r.1, t.elapsed().as_millis() as u64);
        Ok(r)
    }
    fn provider_name(&self) -> String {
        self.inner.provider_name()
    }
}

/// Builds the ledger row for one call (cost from `price`, else the client's USD figure).
pub fn usage_record(
    meeting_id: Option<&str>,
    feature: &str,
    provider: &str,
    req: &ChatRequest,
    u: &Usage,
    ms: u64,
    price: Option<&Price>,
) -> UsageRecord {
    let (cost, currency) = match price {
        Some(p) => (p.cost(u.tokens_in, u.tokens_out), p.currency.clone()),
        None => (u.cost_usd, "USD".into()),
    };
    UsageRecord {
        ts: chrono::Utc::now().timestamp_millis(),
        meeting_id: meeting_id.map(str::to_string),
        feature: feature.into(),
        provider: provider.into(),
        model: req.model.clone(),
        tokens_in: u.tokens_in,
        tokens_out: u.tokens_out,
        cost,
        currency,
        est_in: token_mid(&req.system) + token_mid(&req.user),
        ms,
    }
}

// ---------------------------------------------------------------- storage

/// Stable 64-bit FNV-1a hash of the transcript (lines, speakers, text), hex.
pub fn transcript_hash(segments: &[Segment]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for s in segments {
        let line = format!("{}\u{1f}{}\u{1f}{}\u{1e}", s.line_no, s.speaker_id.as_deref().unwrap_or(""), s.text_final);
        for b in line.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

/// One stored section of a meeting.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StoredSection {
    pub section: String,
    pub template_id: String,
    pub data: serde_json::Value,
    pub model: String,
    pub src_hash: String,
    pub edited: bool,
    pub created_at: i64,
}

#[allow(clippy::too_many_arguments)]
pub fn save_section(
    db: &Db,
    meeting_id: &str,
    section: &str,
    template_id: &str,
    data: &serde_json::Value,
    model: &str,
    src_hash: &str,
    edited: bool,
) -> Result<()> {
    db.conn.execute(
        "INSERT INTO ai_outputs(meeting_id,section,template_id,json,model,src_hash,edited,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(meeting_id,section) DO UPDATE SET template_id=excluded.template_id, json=excluded.json, model=excluded.model,
         src_hash=excluded.src_hash, edited=excluded.edited, created_at=excluded.created_at",
        params![
            meeting_id,
            section,
            template_id,
            data.to_string(),
            model,
            src_hash,
            edited,
            chrono::Utc::now().timestamp_millis()
        ],
    )?;
    Ok(())
}

pub fn sections(db: &Db, meeting_id: &str) -> Result<Vec<StoredSection>> {
    let mut st = db.conn.prepare(
        "SELECT section,template_id,json,model,src_hash,edited,created_at FROM ai_outputs WHERE meeting_id=?1",
    )?;
    let v = st
        .query_map([meeting_id], |r| {
            Ok(StoredSection {
                section: r.get(0)?,
                template_id: r.get(1)?,
                data: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
                model: r.get(3)?,
                src_hash: r.get(4)?,
                edited: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(v)
}

/// Section names and JSON of a result.
pub fn split_result(r: &AiResult, sections: &[String]) -> Vec<(String, serde_json::Value)> {
    let mut v = Vec::new();
    for s in sections {
        let d = match s.as_str() {
            "topics" => serde_json::json!({"summary": r.summary, "topics": r.topics, "risks": r.risks}),
            "decisions" => serde_json::json!(r.decisions),
            "actions" => serde_json::json!(r.action_items),
            "open_questions" => serde_json::json!(r.open_questions),
            "chapters" => serde_json::json!(r.chapters),
            "speakers" => serde_json::json!(r.speakers),
            "keywords" => serde_json::json!(r.keywords),
            "signals" => serde_json::json!(r.signals),
            _ => continue,
        };
        v.push((s.clone(), d));
    }
    v
}

/// Rebuilds a result from the stored sections.
pub fn stored_result(db: &Db, meeting_id: &str) -> Result<AiResult> {
    let mut r = AiResult::default();
    for s in sections(db, meeting_id)? {
        match s.section.as_str() {
            "topics" => {
                r.summary = s.data["summary"].as_str().unwrap_or_default().to_string();
                r.topics = serde_json::from_value(s.data["topics"].clone()).unwrap_or_default();
                r.risks = serde_json::from_value(s.data["risks"].clone()).unwrap_or_default();
            }
            "decisions" => r.decisions = serde_json::from_value(s.data).unwrap_or_default(),
            "actions" => r.action_items = serde_json::from_value(s.data).unwrap_or_default(),
            "open_questions" => r.open_questions = serde_json::from_value(s.data).unwrap_or_default(),
            "chapters" => r.chapters = serde_json::from_value(s.data).unwrap_or_default(),
            "speakers" => r.speakers = serde_json::from_value(s.data).unwrap_or_default(),
            "keywords" => r.keywords = serde_json::from_value(s.data).unwrap_or_default(),
            "signals" => r.signals = serde_json::from_value(s.data).unwrap_or_default(),
            _ => {}
        }
    }
    Ok(r)
}

/// User templates (built-ins come from [`builtin_templates`]).
pub fn custom_templates(db: &Db) -> Result<Vec<Template>> {
    let mut st = db.conn.prepare("SELECT json FROM ai_templates ORDER BY updated_at")?;
    let v = st
        .query_map([], |r| r.get::<_, String>(0))?
        .filter_map(|j| j.ok().and_then(|j| serde_json::from_str(&j).ok()))
        .collect();
    Ok(v)
}

pub fn all_templates(db: &Db) -> Result<Vec<Template>> {
    let mut v = builtin_templates();
    v.extend(custom_templates(db)?);
    Ok(v)
}

pub fn template(db: &Db, id: &str) -> Result<Template> {
    Ok(all_templates(db)?
        .into_iter()
        .find(|t| t.id == id)
        .unwrap_or_else(|| builtin_templates().remove(0)))
}

pub fn save_template(db: &Db, t: &Template) -> Result<()> {
    if builtin_templates().iter().any(|b| b.id == t.id) {
        return Err(anyhow!("built-in templates cannot be changed"));
    }
    db.conn.execute(
        "INSERT INTO ai_templates(id,json,updated_at) VALUES(?1,?2,?3)
         ON CONFLICT(id) DO UPDATE SET json=excluded.json, updated_at=excluded.updated_at",
        params![t.id, serde_json::to_string(t)?, chrono::Utc::now().timestamp_millis()],
    )?;
    Ok(())
}

pub fn delete_template(db: &Db, id: &str) -> Result<()> {
    db.conn.execute("DELETE FROM ai_templates WHERE id=?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------- pipeline

/// Saves hand edits to the action items, in the AI result and in the minutes
/// that exports and pushes read.
pub fn save_edited_actions(db: &Db, meeting_id: &str, items: Vec<ActionItem>) -> Result<()> {
    let items: Vec<ActionItem> = items.into_iter().filter(|a| !a.task.trim().is_empty()).collect();
    let (tid, model, hash) = match sections(db, meeting_id)?.into_iter().find(|s| s.section == "actions") {
        Some(s) => (s.template_id, s.model, s.src_hash),
        None => (DEFAULT_TEMPLATE.into(), String::new(), transcript_hash(&db.segments(meeting_id)?)),
    };
    save_section(db, meeting_id, "actions", &tid, &serde_json::to_value(&items)?, &model, &hash, true)?;
    if let Some((_, provider, model, mut m)) = db.latest_summary(meeting_id)? {
        if m.action_items != items {
            m.action_items = items;
            db.insert_summary(meeting_id, &provider, &model, &m)?;
        }
    }
    Ok(())
}

/// Ticks an action item of the minutes, and the same item of the AI result.
pub fn set_action_done(db: &Db, meeting_id: &str, index: usize, done: bool) -> Result<()> {
    let (_, provider, model, mut m) = db.latest_summary(meeting_id)?.context("no minutes")?;
    let Some(a) = m.action_items.get_mut(index) else { return Ok(()) };
    a.done = done;
    let task = a.task.clone();
    db.insert_summary(meeting_id, &provider, &model, &m)?;
    if let Some(s) = sections(db, meeting_id)?.into_iter().find(|s| s.section == "actions") {
        let mut items = stored_result(db, meeting_id)?.action_items;
        if let Some(a) = items.get_mut(index).filter(|a| a.task == task) {
            a.done = done;
            save_section(db, meeting_id, "actions", &s.template_id, &serde_json::to_value(&items)?, &s.model, &s.src_hash, true)?;
        }
    }
    Ok(())
}

/// Runs the AI pass and stores it: sections, and the minutes in the existing
/// schema when the run covers the full transcript sections.
pub async fn run_and_store(
    db: &Mutex<Db>,
    client: &dyn LlmClient,
    meeting_id: &str,
    opt: &GenOptions,
    progress: &mut (dyn FnMut(usize, usize) + Send),
) -> Result<(AiResult, Usage)> {
    let segments = db.lock().unwrap().segments(meeting_id)?;
    let hash = transcript_hash(&segments);
    let (r, u) = generate(client, &segments, opt, progress).await?;
    let db = db.lock().unwrap();
    for (s, d) in split_result(&r, &opt.sections) {
        save_section(&db, meeting_id, &s, &opt.template.id, &d, &opt.model, &hash, false)?;
    }
    let full = stored_result(&db, meeting_id)?;
    if !full.summary.is_empty() || !full.decisions.is_empty() || !full.action_items.is_empty() {
        db.insert_summary(meeting_id, client.provider_name().as_str(), &opt.model, &full.to_minutes())?;
    }
    Ok((r, u))
}

/// Same flow as [`crate::pipeline::process_meeting`], with the AI pass in place
/// of the plain summary: dictionary, rule-based analysis, refine, then the
/// template's transcript sections.
pub async fn process_meeting(
    db: &Mutex<Db>,
    client: Option<&dyn LlmClient>,
    meeting_id: &str,
    glossary: Option<&crate::dict::Glossary>,
    opt: &crate::pipeline::PipelineOptions,
    template: Template,
    progress: crate::pipeline::Progress,
) -> Result<MeetingStatus> {
    use crate::pipeline::{apply_dictionary, run_local, run_refine, StageOutcome, STAGE_REFINE};
    let meeting = db.lock().unwrap().get_meeting(meeting_id)?.ok_or_else(|| anyhow!("meeting not found"))?;
    if db.lock().unwrap().job_status(meeting_id, "dict")?.as_deref() != Some("done") {
        if let Some(g) = glossary {
            apply_dictionary(db, meeting_id, g)?;
        }
        db.lock().unwrap().set_job(meeting_id, "dict", "done", None)?;
    }
    if db.lock().unwrap().latest_summary(meeting_id)?.is_none() {
        run_local(db, meeting_id, glossary, opt.ui_lang)?;
    }
    let client = match (meeting.cloud_policy, client) {
        (CloudPolicy::AllowCloud, Some(c)) => c,
        _ => {
            let db = db.lock().unwrap();
            db.update_meeting_status(meeting_id, MeetingStatus::Done)?;
            db.reindex_meeting(meeting_id)?;
            return Ok(MeetingStatus::Done);
        }
    };
    if db.lock().unwrap().job_status(meeting_id, STAGE_REFINE)?.as_deref() != Some("done") {
        db.lock().unwrap().update_meeting_status(meeting_id, MeetingStatus::Refining)?;
        let (o, _) = run_refine(db, client, meeting_id, glossary, opt, progress.clone()).await?;
        match o {
            StageOutcome::Done => db.lock().unwrap().set_job(meeting_id, STAGE_REFINE, "done", None)?,
            StageOutcome::Offline => {
                db.lock().unwrap().update_meeting_status(meeting_id, MeetingStatus::Queued)?;
                return Ok(MeetingStatus::Queued);
            }
            StageOutcome::Partial { failed } => {
                db.lock().unwrap().set_job(meeting_id, STAGE_REFINE, "partial", Some(&format!("{failed} chunks failed")))?
            }
        }
    }
    db.lock().unwrap().update_meeting_status(meeting_id, MeetingStatus::Summarizing)?;
    let sections: Vec<String> =
        template.sections.iter().filter(|s| TRANSCRIPT_SECTIONS.contains(&s.as_str())).cloned().collect();
    let gopt = GenOptions::new(&opt.summary_model, template, sections, opt.ui_lang);
    let p = progress.clone();
    let mut cb = move |d: usize, t: usize| p("summarize_map", d, t);
    let status = match run_and_store(db, client, meeting_id, &gopt, &mut cb).await {
        Ok(_) => {
            db.lock().unwrap().set_job(meeting_id, "summarize", "done", None)?;
            MeetingStatus::Done
        }
        Err(e) if crate::pipeline::is_network_error(&e) => MeetingStatus::Queued,
        Err(e) => {
            db.lock().unwrap().set_job(meeting_id, "summarize", "failed", Some(&format!("{e:#}")))?;
            MeetingStatus::Failed
        }
    };
    let db = db.lock().unwrap();
    db.update_meeting_status(meeting_id, status)?;
    db.reindex_meeting(meeting_id)?;
    Ok(status)
}

// ---------------------------------------------------------------- exports

/// Action items as CSV (UTF-8 with BOM so Excel opens it).
pub fn actions_csv(items: &[ActionItem]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\u{feff}task,owner,due,done,lines\r\n");
    for a in items {
        let lines = a.evidence.iter().map(|n| crate::model::fmt_line_no(*n)).collect::<Vec<_>>().join(" ");
        out.push_str(&format!("{},{},{},{},{}\r\n", q(&a.task), q(&a.owner), q(&a.due), a.done, q(&lines)));
    }
    out
}

/// Action items as a Markdown checklist.
pub fn actions_markdown(items: &[ActionItem]) -> String {
    items
        .iter()
        .map(|a| {
            let mut s = format!("- [{}] {}", if a.done { "x" } else { " " }, a.task);
            if !a.owner.is_empty() {
                s.push_str(&format!(" @{}", a.owner));
            }
            if !a.due.is_empty() {
                s.push_str(&format!(" ({})", a.due));
            }
            s
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The whole AI result as Markdown (exports).
pub fn result_markdown(r: &AiResult, email: Option<&Email>) -> String {
    let ln = |ev: &[i64]| {
        if ev.is_empty() {
            String::new()
        } else {
            format!(" [{}]", ev.iter().map(|n| crate::model::fmt_line_no(*n)).collect::<Vec<_>>().join(", "))
        }
    };
    let mut s = String::new();
    if !r.summary.is_empty() {
        s.push_str(&format!("## 摘要\n\n{}\n\n", r.summary));
    }
    if !r.topics.is_empty() {
        s.push_str("## 议题\n\n");
        for (i, t) in r.topics.iter().enumerate() {
            s.push_str(&format!(
                "### {}. {} ({}–{})\n\n",
                i + 1,
                t.title,
                crate::model::fmt_line_no(t.start_line),
                crate::model::fmt_line_no(t.end_line)
            ));
            for c in &t.conclusions {
                s.push_str(&format!("- 结论：{}{}\n", c.text, ln(&c.evidence)));
            }
            for p in &t.points {
                s.push_str(&format!("- {}{}\n", p.text, ln(&p.evidence)));
            }
            s.push('\n');
        }
    }
    if !r.decisions.is_empty() {
        s.push_str("## 决策\n\n");
        for d in &r.decisions {
            let why = if d.reason.is_empty() { String::new() } else { format!("（理由：{}）", d.reason) };
            s.push_str(&format!("- {}{}{}\n", d.text, why, ln(&d.evidence)));
        }
        s.push('\n');
    }
    if !r.action_items.is_empty() {
        s.push_str(&format!("## 待办\n\n{}\n\n", actions_markdown(&r.action_items)));
    }
    if !r.open_questions.is_empty() {
        s.push_str("## 未决问题\n\n");
        for q in &r.open_questions {
            let who = if q.owner.is_empty() { String::new() } else { format!("（跟进：{}）", q.owner) };
            s.push_str(&format!("- {}{}{}\n", q.text, who, ln(&q.evidence)));
        }
        s.push('\n');
    }
    if !r.risks.is_empty() {
        s.push_str("## 风险\n\n");
        for x in &r.risks {
            s.push_str(&format!("- {}{}\n", x.text, ln(&x.evidence)));
        }
        s.push('\n');
    }
    if !r.chapters.is_empty() {
        s.push_str("## 章节\n\n");
        for (i, c) in r.chapters.iter().enumerate() {
            s.push_str(&format!(
                "{}. {} ({}–{}){}\n",
                i + 1,
                c.title,
                crate::model::fmt_line_no(c.start_line),
                crate::model::fmt_line_no(c.end_line),
                if c.summary.is_empty() { String::new() } else { format!("：{}", c.summary) }
            ));
        }
        s.push('\n');
    }
    if !r.speakers.is_empty() {
        s.push_str("## 发言人观点\n\n");
        for sp in &r.speakers {
            s.push_str(&format!("**{}**\n\n", sp.speaker));
            for p in &sp.points {
                s.push_str(&format!("- {}{}\n", p.text, ln(&p.evidence)));
            }
            s.push('\n');
        }
    }
    if !r.keywords.is_empty() {
        s.push_str(&format!("## 关键词\n\n{}\n\n", r.keywords.iter().map(|k| k.term.as_str()).collect::<Vec<_>>().join("、")));
    }
    if !r.signals.is_empty() {
        s.push_str("## 分歧与风险提示\n\n");
        for x in &r.signals {
            let lv = match x.level.as_str() {
                "high" => "高",
                "low" => "低",
                _ => "中",
            };
            s.push_str(&format!("- [{lv}] {}{}\n", x.text, ln(&x.evidence)));
        }
        s.push('\n');
    }
    if let Some(e) = email {
        s.push_str(&format!("## 会后邮件草稿\n\n主题：{}\n\n{}\n", e.subject, e.body));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::mock::MockLlm;
    use crate::model::{Meeting, TrackKind};

    fn seg(n: i64, who: &str, t: &str) -> Segment {
        Segment {
            id: 0,
            meeting_id: "m".into(),
            line_no: n,
            track_kind: TrackKind::Mic,
            speaker_id: Some(who.into()),
            start_ms: n * 1000,
            end_ms: n * 1000 + 900,
            lang: "zh".into(),
            text_raw: t.into(),
            text_final: t.into(),
            asr_engine: "t".into(),
        }
    }

    fn segs() -> Vec<Segment> {
        vec![
            seg(1, "说话人1", "今天先看上线计划"),
            seg(2, "说话人2", "张伟负责下周三前整理接口文档"),
            seg(3, "说话人1", "决定采用方案B，因为成本更低"),
            seg(4, "说话人2", "预算还没定，下次再议"),
        ]
    }

    #[test]
    fn templates_are_sane() {
        let b = builtin_templates();
        assert_eq!(b.len(), 7);
        for t in &b {
            assert!(t.sections.iter().all(|s| SECTIONS.contains(&s.as_str())), "{}", t.id);
        }
        let t = clean_template(Template {
            id: "x".into(),
            name: " 我的 ".into(),
            builtin: true,
            sections: vec!["email".into(), "bogus".into(), "topics".into()],
            instructions: String::new(),
            email_tone: "weird".into(),
        })
        .unwrap();
        assert_eq!(t.sections, vec!["topics", "email"]);
        assert_eq!(t.name, "我的");
        assert_eq!(t.email_tone, "formal");
        assert!(!t.builtin);
    }

    #[test]
    fn validation_drops_and_fixes() {
        let r = AiResult {
            summary: "s".into(),
            topics: vec![
                Topic {
                    title: "上线".into(),
                    start_line: 99,
                    end_line: 1,
                    conclusions: vec![EvidenceItem { text: "采用B".into(), evidence: vec![3, 77] }],
                    points: vec![EvidenceItem { text: "看计划".into(), evidence: vec![1] }],
                },
                Topic { title: "无出处".into(), ..Default::default() },
            ],
            decisions: vec![
                Decision { text: "采用方案B".into(), reason: "成本更低".into(), evidence: vec![3] },
                Decision { text: "瞎编".into(), reason: String::new(), evidence: vec![42] },
            ],
            action_items: vec![
                ActionItem { task: "整理接口文档".into(), owner: "张伟".into(), due: "下周三".into(), evidence: vec![2], done: false },
                ActionItem { task: "x".into(), owner: "李四".into(), due: String::new(), evidence: vec![2], done: false },
            ],
            open_questions: vec![OpenQuestion { text: "预算".into(), owner: "王五".into(), evidence: vec![4] }],
            risks: vec![],
            chapters: vec![
                Chapter { title: "后段".into(), summary: String::new(), start_line: 3, end_line: 0 },
                Chapter { title: "开场".into(), summary: "s".into(), start_line: 2, end_line: 99 },
            ],
            speakers: vec![
                SpeakerPoints { speaker: "说话人2".into(), points: vec![EvidenceItem { text: "预算未定".into(), evidence: vec![4] }] },
                SpeakerPoints { speaker: "路人".into(), points: vec![EvidenceItem { text: "x".into(), evidence: vec![1] }] },
            ],
            keywords: vec![
                Keyword { term: "方案B".into(), kind: "weird".into(), lines: vec![] },
                Keyword { term: "方案b".into(), kind: "term".into(), lines: vec![] },
                Keyword { term: "不存在的词".into(), kind: "term".into(), lines: vec![] },
            ],
            signals: vec![Signal { kind: "x".into(), level: "y".into(), text: "预算有分歧".into(), evidence: vec![4] }],
        };
        let v = validate(r, &segs(), None);
        assert_eq!(v.topics.len(), 1);
        assert_eq!((v.topics[0].start_line, v.topics[0].end_line), (1, 3));
        assert_eq!(v.topics[0].conclusions[0].evidence, vec![3]);
        assert_eq!(v.decisions.len(), 1);
        assert_eq!(v.action_items[0].owner, "张伟");
        assert_eq!(v.action_items[1].owner, OWNER_TBD);
        assert_eq!(v.open_questions[0].owner, "");
        // Chapters sorted and contiguous over lines 1..=4.
        assert_eq!(v.chapters.iter().map(|c| (c.start_line, c.end_line)).collect::<Vec<_>>(), vec![(1, 2), (3, 4)]);
        assert_eq!(v.chapters[0].title, "开场");
        assert_eq!(v.speakers.len(), 1);
        assert_eq!(v.keywords.len(), 1);
        assert_eq!((v.keywords[0].kind.as_str(), v.keywords[0].lines.clone()), ("other", vec![3]));
        assert_eq!((v.signals[0].kind.as_str(), v.signals[0].level.as_str()), ("risk", "medium"));
    }

    #[test]
    fn estimates_are_ranges() {
        let t = builtin_templates().remove(0);
        let all = all_sections();
        let e = estimate(&segs(), &t, &all, UiLang::Zh, None, Calibration::default());
        assert_eq!(e.calls, 2);
        assert!(e.input.0 < e.input.1 && e.output.0 < e.output.1);
        assert!(e.reads_transcript);
        let only_mail = estimate(&segs(), &t, &["email".to_string()], UiLang::Zh, Some(&AiResult::default()), Calibration::default());
        assert_eq!(only_mail.calls, 1);
        assert!(!only_mail.reads_transcript);
        let cal = Calibration { input_ratio: Some(2.0), output_ratio: Some(0.1), samples: 5 };
        let c = estimate(&segs(), &t, &all, UiLang::Zh, None, cal);
        assert!(c.calibrated && c.input.0 > e.input.0);
        // Long meeting: several chunks plus one merge call.
        let long: Vec<Segment> = (1..=4000).map(|n| seg(n, "说话人1", "这是一段比较长的会议发言内容用于测试分块")).collect();
        let l = estimate(&long, &t, &["topics".to_string()], UiLang::Zh, None, Calibration::default());
        assert!(l.calls >= 3, "{}", l.calls);
    }

    #[test]
    fn hash_changes_with_text() {
        let a = segs();
        let mut b = segs();
        assert_eq!(transcript_hash(&a), transcript_hash(&b));
        b[1].text_final.push('!');
        assert_ne!(transcript_hash(&a), transcript_hash(&b));
    }

    fn db_with_meeting() -> Mutex<Db> {
        let db = Db::open_in_memory().unwrap();
        db.insert_meeting(&Meeting {
            id: "m".into(),
            title: "周会".into(),
            started_at: 0,
            duration_ms: 0,
            domain_id: None,
            template_id: None,
            cloud_policy: CloudPolicy::AllowCloud,
            status: MeetingStatus::Done,
            folder: String::new(),
        })
        .unwrap();
        for s in segs() {
            db.insert_segment(&s).unwrap();
        }
        Mutex::new(db)
    }

    #[test]
    fn edited_actions_reach_the_minutes_and_back() {
        let db = db_with_meeting().into_inner().unwrap();
        let item = |t: &str| ActionItem { task: t.into(), owner: "张伟".into(), due: String::new(), evidence: vec![2], done: false };
        // Without minutes only the section is stored.
        save_edited_actions(&db, "m", vec![item("a")]).unwrap();
        assert!(db.latest_summary("m").unwrap().is_none());
        db.insert_summary("m", "p", "x", &Minutes { summary: "s".into(), action_items: vec![item("a"), item("b")], ..Default::default() }).unwrap();
        save_edited_actions(&db, "m", vec![item("a2"), item(" "), item("c")]).unwrap();
        let (v, _, _, m) = db.latest_summary("m").unwrap().unwrap();
        assert_eq!((v, m.summary.as_str()), (2, "s"));
        assert_eq!(m.action_items, vec![item("a2"), item("c")]);
        // Ticking in the minutes shows in the AI result too.
        set_action_done(&db, "m", 1, true).unwrap();
        assert!(db.latest_summary("m").unwrap().unwrap().3.action_items[1].done);
        assert!(stored_result(&db, "m").unwrap().action_items[1].done);
    }

    #[tokio::test]
    async fn generate_store_and_email() {
        let db = db_with_meeting();
        let resp = r#"{"summary":"讨论上线","topics":[{"title":"上线","start_line":1,"end_line":3,"conclusions":[{"text":"采用B","evidence":[3]}],"points":[]}],"risks":[],
          "decisions":[{"text":"采用方案B","reason":"成本更低","evidence":[3]}],
          "action_items":[{"task":"整理接口文档","owner":"张伟","due":"下周三","evidence":[2]}],
          "open_questions":[{"text":"预算","owner":"","evidence":[4]}]}"#;
        let m = MockLlm::new(vec![resp, r#"{"subject":"会议跟进","body":"各位好"}"#]);
        let t = builtin_templates().remove(0);
        let opt = GenOptions::new("x", t.clone(), TRANSCRIPT_SECTIONS.iter().map(|s| s.to_string()).collect(), UiLang::Zh);
        let mut calls = 0;
        let (r, u) = run_and_store(&db, &m, "m", &opt, &mut |_, _| calls += 1).await.unwrap();
        assert_eq!(calls, 1);
        assert_eq!(u.tokens_in, 100);
        assert_eq!(r.action_items[0].owner, "张伟");
        {
            let db = db.lock().unwrap();
            assert_eq!(sections(&db, "m").unwrap().len(), TRANSCRIPT_SECTIONS.len());
            assert_eq!(stored_result(&db, "m").unwrap(), r);
            let mins = db.latest_summary("m").unwrap().unwrap().3;
            assert_eq!(mins.decisions[0].text, "采用方案B（成本更低）");
        }
        let (e, _) = draft_email(&m, "x", &t, "formal", "", "周会", "2026-12-13", &r).await.unwrap();
        assert_eq!(e.subject, "会议跟进");
        let req = m.requests.lock().unwrap();
        assert!(!req[1].user.contains("evidence"));
        let md = result_markdown(&r, Some(&e));
        assert!(md.contains("## 待办") && md.contains("- [ ] 整理接口文档 @张伟 (下周三)"));
        assert!(actions_csv(&r.action_items).contains("\"整理接口文档\",\"张伟\""));
    }

    #[tokio::test]
    async fn ledger_prices_and_calibration() {
        let db = db_with_meeting();
        let sink_db = Arc::new(Mutex::new(Db::open_in_memory().unwrap()));
        let d2 = sink_db.clone();
        let sink: UsageSink = Arc::new(move |req, u, ms| {
            let db = d2.lock().unwrap();
            let p = Price { input: 2.0, output: 8.0, currency: "CNY".into() };
            record_usage(&db, &usage_record(Some("m"), FEATURE_GENERATE, "mock", req, u, ms, Some(&p))).unwrap();
        });
        let rec = Recording { inner: MockLlm::new(vec!["{}", "{}", "{}"]), sink };
        let t = builtin_templates().remove(0);
        let opt = GenOptions::new("x", t, vec!["topics".into()], UiLang::Zh);
        for _ in 0..3 {
            run_and_store(&db, &rec, "m", &opt, &mut |_, _| {}).await.unwrap();
        }
        let ldb = sink_db.lock().unwrap();
        let all = usage_summary(&ldb, 0, i64::MAX, "all", 0).unwrap();
        assert_eq!(all[0].calls, 3);
        assert_eq!(all[0].tokens_in, 300);
        let c = all[0].cost["CNY"];
        assert!((c - 3.0 * (100.0 * 2.0 + 10.0 * 8.0) / 1e6).abs() < 1e-12);
        let cal = calibration(&ldb, "x").unwrap();
        assert_eq!(cal.samples, 3);
        assert!(cal.input_ratio.is_some());
        assert!((cal.output_ratio.unwrap() - 0.1).abs() < 1e-9);
        assert_eq!(usage_rows(&ldb, 0, i64::MAX).unwrap().len(), 3);
        assert_eq!(usage_summary(&ldb, 0, i64::MAX, "day", 480).unwrap().len(), 1);

        let mut p = BTreeMap::new();
        p.insert("x".to_string(), Price { input: 1.0, output: 2.0, currency: "JPY".into() });
        set_prices(&ldb, &p).unwrap();
        assert_eq!(price_for(&ldb, "x", &HashMap::new()).unwrap().unwrap().currency, "JPY");
        let preset: HashMap<String, (f64, f64)> = [("y".to_string(), (0.3, 1.2))].into_iter().collect();
        assert_eq!(price_for(&ldb, "y", &preset).unwrap().unwrap().currency, "USD");
        p.insert("z".to_string(), Price { input: 1.0, output: 2.0, currency: "EUR".into() });
        assert!(set_prices(&ldb, &p).is_err());
    }

    #[test]
    fn migration_backfills_legacy_usage() {
        let dir = std::env::temp_dir().join(format!("mra-ai-mig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("meetings.db");
        let _ = std::fs::remove_file(&path);
        {
            let db = Db::open(&path).unwrap();
            db.insert_meeting(&Meeting {
                id: "m".into(),
                title: "t".into(),
                started_at: 5,
                duration_ms: 0,
                domain_id: None,
                template_id: None,
                cloud_policy: CloudPolicy::AllowCloud,
                status: MeetingStatus::Done,
                folder: String::new(),
            })
            .unwrap();
            db.set_chunk("m", "refine", 0, "done", None, None, 1000, 50, 0.01).unwrap();
            db.conn
                .execute_batch("DROP TABLE llm_usage; DROP TABLE ai_outputs; DROP TABLE ai_templates; DROP TABLE model_prices; PRAGMA user_version=1;")
                .unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
        let all = usage_summary(&db, 0, i64::MAX, "feature", 0).unwrap();
        assert_eq!(all[0].key, "legacy");
        assert_eq!(all[0].tokens_in, 1000);
        db.delete_meeting("m").unwrap();
        assert_eq!(usage_summary(&db, 0, i64::MAX, "meeting", 0).unwrap()[0].label, "(已删除)");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_templates_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        let mut t = builtin_templates().remove(1);
        assert!(save_template(&db, &t).is_err());
        t.id = "c1".into();
        t.builtin = false;
        save_template(&db, &t).unwrap();
        assert_eq!(all_templates(&db).unwrap().len(), 8);
        assert_eq!(template(&db, "c1").unwrap().name, "周会");
        assert_eq!(template(&db, "missing").unwrap().id, "general");
        delete_template(&db, "c1").unwrap();
        assert_eq!(custom_templates(&db).unwrap().len(), 0);
    }
}
