//! Post-recording job engine (architecture PRD 4.6 / 5).
//!
//! Stages: dictionary → refine (cloud, patches) → summarize (cloud, map/reduce)
//! or local rule-based analysis. Every chunk result is persisted in
//! `chunk_jobs`, so a restart or network recovery resumes from the first
//! unfinished chunk and never pays twice for a finished one.

use crate::analyzer;
use crate::chunk::{make_chunks, Chunk, DEFAULT_CHUNK_TOKENS};
use crate::db::Db;
use crate::dict::Glossary;
use crate::llm::{chat_validated, ChatRequest, LlmClient, Usage};
use crate::model::*;
use crate::redact::{RedactOptions, Redactor};
use crate::refine;
use crate::summarize::{self, Partial, Validator};
use anyhow::{anyhow, Result};
use futures::stream::{self, StreamExt};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const STAGE_REFINE: &str = "refine";
pub const STAGE_MAP: &str = "summarize_map";
pub const STAGE_REDUCE: &str = "summarize_reduce";

#[derive(Clone)]
pub struct PipelineOptions {
    pub ui_lang: UiLang,
    pub chunk_tokens: usize,
    pub concurrency: usize,
    pub redact: Option<RedactOptions>,
    pub template_hint: String,
    pub refine_model: String,
    pub summary_model: String,
}

impl Default for PipelineOptions {
    fn default() -> Self {
        Self {
            ui_lang: UiLang::Zh,
            chunk_tokens: DEFAULT_CHUNK_TOKENS,
            concurrency: 4,
            redact: None,
            template_hint: String::new(),
            refine_model: String::new(),
            summary_model: String::new(),
        }
    }
}

/// Progress callback: (stage, done, total).
pub type Progress = Arc<dyn Fn(&str, usize, usize) + Send + Sync>;

pub fn noop_progress() -> Progress {
    Arc::new(|_, _, _| {})
}

/// Deterministic glossary replacement on every segment (zero cost, offline).
pub fn apply_dictionary(db: &Mutex<Db>, meeting_id: &str, g: &Glossary) -> Result<usize> {
    let db = db.lock().unwrap();
    let mut n = 0;
    for s in db.segments(meeting_id)? {
        let (out, hits) = g.apply(&s.text_final);
        if hits.is_empty() {
            continue;
        }
        for h in hits {
            db.insert_correction(&Correction {
                id: 0,
                segment_id: s.id,
                from_text: h.from,
                to_text: h.to,
                source: CorrectionSource::Dict,
                term_id: Some(h.term_id),
                status: "applied".into(),
            })?;
            n += 1;
        }
        db.set_segment_final(s.id, &out)?;
    }
    Ok(n)
}

pub fn is_network_error(e: &anyhow::Error) -> bool {
    let s = e.to_string();
    s.starts_with("network") || s.contains("timeout") || s.contains("dns")
}

/// Outcome of a cloud stage.
#[derive(Debug, PartialEq)]
pub enum StageOutcome {
    Done,
    /// Some chunks failed; the rest are kept. Re-running retries only those.
    Partial { failed: usize },
    /// Network unavailable: queue and resume later.
    Offline,
}

pub async fn run_refine(
    db: &Mutex<Db>,
    client: &dyn LlmClient,
    meeting_id: &str,
    glossary: Option<&Glossary>,
    opt: &PipelineOptions,
    progress: Progress,
) -> Result<(StageOutcome, Usage)> {
    let segments = db.lock().unwrap().segments(meeting_id)?;
    let chunks = make_chunks(&segments, opt.chunk_tokens, opt.ui_lang);
    let by_line: HashMap<i64, &Segment> = segments.iter().map(|s| (s.line_no, s)).collect();
    let total = chunks.len();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let redactor = Mutex::new(Redactor::new());

    let results = stream::iter(0..chunks.len())
        .map(|i| {
            let chunk = &chunks[i];
            let by_line = &by_line;
            let redactor = &redactor;
            let done = &done;
            let progress = progress.clone();
            async move {
                let r = refine_chunk(db, client, meeting_id, chunk, by_line, glossary, opt, redactor).await;
                let d = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                progress(STAGE_REFINE, d, total);
                r
            }
        })
        .buffer_unordered(opt.concurrency.max(1))
        .collect::<Vec<_>>()
        .await;

    let mut usage = Usage::default();
    let mut failed = 0;
    let mut offline = false;
    for r in results {
        match r {
            Ok(u) => usage += u,
            Err(e) => {
                failed += 1;
                offline |= is_network_error(&e);
            }
        }
    }
    let outcome = if failed == 0 {
        StageOutcome::Done
    } else if offline {
        StageOutcome::Offline
    } else {
        StageOutcome::Partial { failed }
    };
    Ok((outcome, usage))
}

#[allow(clippy::too_many_arguments)]
async fn refine_chunk(
    db: &Mutex<Db>,
    client: &dyn LlmClient,
    meeting_id: &str,
    chunk: &Chunk,
    by_line: &HashMap<i64, &Segment>,
    glossary: Option<&Glossary>,
    opt: &PipelineOptions,
    redactor: &Mutex<Redactor>,
) -> Result<Usage> {
    if db.lock().unwrap().chunk_result(meeting_id, STAGE_REFINE, chunk.index)?.is_some() {
        return Ok(Usage::default());
    }
    let terms = glossary.map(|g| g.select_for_chunk(&chunk.text, 60)).unwrap_or_default();
    let mut user = refine::user_prompt(chunk, &terms);
    if let Some(ro) = &opt.redact {
        user = redactor.lock().unwrap().redact(&user, ro);
    }
    let req = ChatRequest {
        model: opt.refine_model.clone(),
        system: refine::system_prompt().into(),
        user,
        temperature: 0.0,
        disable_thinking: true,
    };
    let res = chat_validated(client, &req, refine::parse_patches).await;
    let (mut patches, usage) = match res {
        Ok(v) => v,
        Err(e) => {
            db.lock()
                .unwrap()
                .set_chunk(meeting_id, STAGE_REFINE, chunk.index, "failed", Some(&e.to_string()), None, 0, 0, 0.0)?;
            return Err(e);
        }
    };
    if opt.redact.is_some() {
        let r = redactor.lock().unwrap();
        for p in &mut patches {
            p.from = r.restore(&p.from);
            p.to = r.restore(&p.to);
        }
    }
    let (valid, _rejected) = refine::validate(&patches, chunk, by_line);
    let db = db.lock().unwrap();
    // Re-read current text: dictionary or earlier patches may have changed it.
    let current: HashMap<i64, Segment> =
        db.segments(meeting_id)?.into_iter().filter(|s| chunk.editable.contains(&s.line_no)).map(|s| (s.line_no, s)).collect();
    let mut texts: HashMap<i64, String> = current.iter().map(|(k, s)| (*k, s.text_final.clone())).collect();
    for p in &valid {
        let Some(seg) = current.get(&p.line_no) else { continue };
        let t = texts.get_mut(&p.line_no).unwrap();
        if !t.contains(&p.from) {
            continue;
        }
        *t = refine::apply_to(t, &p.from, &p.to);
        db.insert_correction(&Correction {
            id: 0,
            segment_id: seg.id,
            from_text: p.from.clone(),
            to_text: p.to.clone(),
            source: CorrectionSource::Llm,
            term_id: None,
            status: "applied".into(),
        })?;
    }
    for (line, t) in &texts {
        if let Some(seg) = current.get(line) {
            if &seg.text_final != t {
                db.set_segment_final(seg.id, t)?;
            }
        }
    }
    db.set_chunk(
        meeting_id,
        STAGE_REFINE,
        chunk.index,
        "done",
        None,
        Some(&serde_json::to_string(&patches)?),
        usage.tokens_in,
        usage.tokens_out,
        usage.cost_usd,
    )?;
    Ok(usage)
}

pub async fn run_summarize(
    db: &Mutex<Db>,
    client: &dyn LlmClient,
    meeting_id: &str,
    opt: &PipelineOptions,
    progress: Progress,
) -> Result<(StageOutcome, Option<Minutes>, Usage)> {
    let segments = db.lock().unwrap().segments(meeting_id)?;
    let validator = Validator::new(&segments);
    let chunks = make_chunks(&segments, opt.chunk_tokens, opt.ui_lang);
    let total = chunks.len() + usize::from(chunks.len() > 1);
    let redactor = Mutex::new(Redactor::new());
    let done = std::sync::atomic::AtomicUsize::new(0);

    let results = stream::iter(0..chunks.len())
        .map(|i| {
            let chunk = &chunks[i];
            let redactor = &redactor;
            let validator = &validator;
            let done = &done;
            let progress = progress.clone();
            async move {
                let r = map_chunk(db, client, meeting_id, chunk, opt, redactor, validator).await;
                let d = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                progress(STAGE_MAP, d, total);
                r
            }
        })
        .buffer_unordered(opt.concurrency.max(1))
        .collect::<Vec<_>>()
        .await;

    let mut usage = Usage::default();
    let mut partials: Vec<(usize, Partial)> = Vec::new();
    let mut failed = 0;
    let mut offline = false;
    for r in results {
        match r {
            Ok((idx, p, u)) => {
                usage += u;
                partials.push((idx, p));
            }
            Err(e) => {
                failed += 1;
                offline |= is_network_error(&e);
            }
        }
    }
    if failed > 0 {
        let o = if offline { StageOutcome::Offline } else { StageOutcome::Partial { failed } };
        return Ok((o, None, usage));
    }
    partials.sort_by_key(|p| p.0);

    let minutes = if partials.len() == 1 {
        partials.pop().map(|p| summarize::partial_to_minutes(p.1)).unwrap_or_default()
    } else {
        let merged_input = serde_json::to_string(&partials.iter().map(|p| &p.1).collect::<Vec<_>>())?;
        let mut user = merged_input;
        if let Some(ro) = &opt.redact {
            user = redactor.lock().unwrap().redact(&user, ro);
        }
        let req = ChatRequest {
            model: opt.summary_model.clone(),
            system: summarize::reduce_system_prompt(200),
            user,
            temperature: 0.2,
            disable_thinking: false,
        };
        match chat_validated(client, &req, |s| Ok(serde_json::from_str::<Minutes>(s)?)).await {
            Ok((m, u)) => {
                usage += u;
                progress(STAGE_REDUCE, total, total);
                m
            }
            Err(e) => {
                let o = if is_network_error(&e) { StageOutcome::Offline } else { StageOutcome::Partial { failed: 1 } };
                return Ok((o, None, usage));
            }
        }
    };
    let minutes = if opt.redact.is_some() {
        let r = redactor.lock().unwrap();
        let s = r.restore(&serde_json::to_string(&minutes)?);
        serde_json::from_str(&s)?
    } else {
        minutes
    };
    let mut minutes = validator.validate_minutes(minutes);
    minutes.source = "cloud".into();
    Ok((StageOutcome::Done, Some(minutes), usage))
}

async fn map_chunk(
    db: &Mutex<Db>,
    client: &dyn LlmClient,
    meeting_id: &str,
    chunk: &Chunk,
    opt: &PipelineOptions,
    redactor: &Mutex<Redactor>,
    validator: &Validator,
) -> Result<(usize, Partial, Usage)> {
    if let Some(cached) = db.lock().unwrap().chunk_result(meeting_id, STAGE_MAP, chunk.index)? {
        return Ok((chunk.index, serde_json::from_str(&cached)?, Usage::default()));
    }
    let mut user = chunk.text.clone();
    if let Some(ro) = &opt.redact {
        user = redactor.lock().unwrap().redact(&user, ro);
    }
    let req = ChatRequest {
        model: opt.summary_model.clone(),
        system: summarize::map_system_prompt(&opt.template_hint),
        user,
        temperature: 0.2,
        disable_thinking: false,
    };
    let (p, usage) = match chat_validated(client, &req, |s| Ok(serde_json::from_str::<Partial>(s)?)).await {
        Ok(v) => v,
        Err(e) => {
            db.lock()
                .unwrap()
                .set_chunk(meeting_id, STAGE_MAP, chunk.index, "failed", Some(&e.to_string()), None, 0, 0, 0.0)?;
            return Err(e);
        }
    };
    let p = if opt.redact.is_some() {
        let s = redactor.lock().unwrap().restore(&serde_json::to_string(&p)?);
        serde_json::from_str(&s)?
    } else {
        p
    };
    // Only lines this chunk may cite.
    let mut p = validator.validate_partial(p);
    let allowed = |ev: &mut Vec<i64>| ev.retain(|n| chunk.editable.contains(n));
    p.points.iter_mut().for_each(|i| allowed(&mut i.evidence));
    p.decisions.iter_mut().for_each(|i| allowed(&mut i.evidence));
    p.risks.iter_mut().for_each(|i| allowed(&mut i.evidence));
    p.open_questions.iter_mut().for_each(|i| allowed(&mut i.evidence));
    p.action_items.iter_mut().for_each(|i| allowed(&mut i.evidence));
    let p = validator.validate_partial(p);
    db.lock().unwrap().set_chunk(
        meeting_id,
        STAGE_MAP,
        chunk.index,
        "done",
        None,
        Some(&serde_json::to_string(&p)?),
        usage.tokens_in,
        usage.tokens_out,
        usage.cost_usd,
    )?;
    Ok((chunk.index, p, usage))
}

/// Offline analysis; always available.
pub fn run_local(db: &Mutex<Db>, meeting_id: &str, glossary: Option<&Glossary>, ui: UiLang) -> Result<analyzer::Analysis> {
    let db = db.lock().unwrap();
    let segs = db.segments(meeting_id)?;
    let a = analyzer::analyze(&segs, glossary, ui);
    db.insert_summary(meeting_id, "local", "rules", &a.minutes)?;
    db.set_setting(&format!("analysis:{meeting_id}"), &serde_json::to_string(&a)?)?;
    Ok(a)
}

/// Full post-recording processing for one meeting.
pub async fn process_meeting(
    db: &Mutex<Db>,
    client: Option<&dyn LlmClient>,
    meeting_id: &str,
    glossary: Option<&Glossary>,
    opt: &PipelineOptions,
    progress: Progress,
) -> Result<MeetingStatus> {
    let meeting = db.lock().unwrap().get_meeting(meeting_id)?.ok_or_else(|| anyhow!("meeting not found"))?;

    if db.lock().unwrap().job_status(meeting_id, "dict")?.as_deref() != Some("done") {
        if let Some(g) = glossary {
            apply_dictionary(db, meeting_id, g)?;
        }
        db.lock().unwrap().set_job(meeting_id, "dict", "done", None)?;
    }

    // Rule-based analysis first: the user always has a result within seconds.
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
            // Failed chunks keep their raw text; continue with what we have.
            StageOutcome::Partial { failed } => {
                db.lock().unwrap().set_job(meeting_id, STAGE_REFINE, "partial", Some(&format!("{failed} chunks failed")))?
            }
        }
    }

    db.lock().unwrap().update_meeting_status(meeting_id, MeetingStatus::Summarizing)?;
    let (o, minutes, _) = run_summarize(db, client, meeting_id, opt, progress).await?;
    let status = match (o, minutes) {
        (StageOutcome::Done, Some(m)) => {
            let db = db.lock().unwrap();
            db.insert_summary(meeting_id, client.provider_name().as_str(), &opt.summary_model, &m)?;
            db.set_job(meeting_id, "summarize", "done", None)?;
            MeetingStatus::Done
        }
        (StageOutcome::Offline, _) => MeetingStatus::Queued,
        _ => {
            db.lock().unwrap().set_job(meeting_id, "summarize", "failed", None)?;
            MeetingStatus::Failed
        }
    };
    let db = db.lock().unwrap();
    db.update_meeting_status(meeting_id, status)?;
    db.reindex_meeting(meeting_id)?;
    Ok(status)
}

/// Undo one correction (F-31): mark rejected and rebuild the line from raw
/// text + remaining applied corrections.
pub fn reject_correction(db: &Mutex<Db>, meeting_id: &str, correction_id: i64) -> Result<()> {
    let db = db.lock().unwrap();
    db.set_correction_status(correction_id, "rejected")?;
    rebuild_segments(&db, meeting_id, None)
}

/// Undo all AI corrections of a meeting at once (F-31).
pub fn reject_all_llm(db: &Mutex<Db>, meeting_id: &str) -> Result<()> {
    let db = db.lock().unwrap();
    for c in db.corrections(meeting_id)? {
        if c.source == CorrectionSource::Llm && c.status == "applied" {
            db.set_correction_status(c.id, "rejected")?;
        }
    }
    rebuild_segments(&db, meeting_id, None)
}

pub fn accept_correction(db: &Mutex<Db>, meeting_id: &str, correction_id: i64) -> Result<()> {
    let db = db.lock().unwrap();
    db.set_correction_status(correction_id, "applied")?;
    rebuild_segments(&db, meeting_id, None)
}

fn rebuild_segments(db: &Db, meeting_id: &str, only: Option<i64>) -> Result<()> {
    let cs = db.corrections(meeting_id)?;
    for s in db.segments(meeting_id)? {
        if only.is_some_and(|o| o != s.id) {
            continue;
        }
        let applied: Vec<(String, String)> = cs
            .iter()
            .filter(|c| c.segment_id == s.id && c.status == "applied")
            .map(|c| (c.from_text.clone(), c.to_text.clone()))
            .collect();
        let t = refine::rebuild_final(&s.text_raw, &applied);
        if t != s.text_final {
            db.set_segment_final(s.id, &t)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dict::Term;
    use crate::llm::mock::MockLlm;

    fn setup(policy: CloudPolicy) -> Mutex<Db> {
        let db = Db::open_in_memory().unwrap();
        db.insert_meeting(&Meeting {
            id: "m".into(),
            title: "t".into(),
            started_at: 0,
            duration_ms: 0,
            domain_id: None,
            template_id: None,
            cloud_policy: policy,
            status: MeetingStatus::Transcribing,
            folder: String::new(),
        })
        .unwrap();
        for (i, t) in ["我们用酷伯内踢斯部署", "张伟负责下周三前整理接口文当", "决定采用方案B"].iter().enumerate() {
            db.insert_segment(&Segment {
                id: 0,
                meeting_id: "m".into(),
                line_no: 0,
                track_kind: TrackKind::System,
                speaker_id: None,
                start_ms: i as i64 * 3000,
                end_ms: i as i64 * 3000 + 2500,
                lang: "zh".into(),
                text_raw: t.to_string(),
                text_final: t.to_string(),
                asr_engine: "t".into(),
            })
            .unwrap();
        }
        Mutex::new(db)
    }

    fn glossary() -> Glossary {
        Glossary::new(vec![Term {
            id: "k8s".into(),
            domain_id: "it".into(),
            term: "Kubernetes".into(),
            aliases: vec!["酷伯内踢斯".into()],
            lang: "zh".into(),
            weight: 1.0,
            note: String::new(),
            source: "builtin".into(),
            source_url: String::new(),
        }])
    }

    #[tokio::test]
    async fn local_only_never_calls_cloud() {
        let db = setup(CloudPolicy::LocalOnly);
        let m = MockLlm::new(vec![]);
        let st = process_meeting(&db, Some(&m), "m", Some(&glossary()), &PipelineOptions::default(), noop_progress())
            .await
            .unwrap();
        assert_eq!(st, MeetingStatus::Done);
        assert!(m.requests.lock().unwrap().is_empty());
        let db = db.lock().unwrap();
        assert_eq!(db.segments("m").unwrap()[0].text_final, "我们用Kubernetes部署");
        assert_eq!(db.latest_summary("m").unwrap().unwrap().3.source, "local");
    }

    #[tokio::test]
    async fn cloud_flow_patches_and_summarizes() {
        let db = setup(CloudPolicy::AllowCloud);
        let m = MockLlm::new(vec![
            r#"{"patches":[{"line":"L0002","from":"文当","to":"文档"},{"line":"L0003","from":"不存在","to":"x"}]}"#,
            r#"{"points":[{"text":"讨论部署","evidence":[1]}],"decisions":[{"text":"采用方案B","evidence":[3]}],"action_items":[{"task":"整理接口文档","owner":"张伟","due":"下周三","evidence":[2]}],"risks":[],"open_questions":[{"text":"编造","evidence":[42]}]}"#,
        ]);
        let st = process_meeting(&db, Some(&m), "m", Some(&glossary()), &PipelineOptions::default(), noop_progress())
            .await
            .unwrap();
        assert_eq!(st, MeetingStatus::Done);
        {
            let d = db.lock().unwrap();
            assert_eq!(d.segments("m").unwrap()[1].text_final, "张伟负责下周三前整理接口文档");
            let (v, _, _, mins) = d.latest_summary("m").unwrap().unwrap();
            assert_eq!(v, 2);
            assert_eq!(mins.source, "cloud");
            assert_eq!(mins.decisions.len(), 1);
            assert!(mins.open_questions.is_empty());
            assert_eq!(mins.action_items[0].owner, "张伟");
        }
        // Undo all AI edits keeps dictionary edits.
        reject_all_llm(&db, "m").unwrap();
        let d = db.lock().unwrap();
        let s = d.segments("m").unwrap();
        assert_eq!(s[1].text_final, "张伟负责下周三前整理接口文当");
        assert_eq!(s[0].text_final, "我们用Kubernetes部署");
    }

    #[tokio::test]
    async fn resume_does_not_repay() {
        let db = setup(CloudPolicy::AllowCloud);
        // Refine ok, summarize fails twice (invalid json, then retry invalid) → failed.
        let m = MockLlm::new(vec![r#"{"patches":[]}"#, "bad", "bad"]);
        let st = process_meeting(&db, Some(&m), "m", None, &PipelineOptions::default(), noop_progress()).await.unwrap();
        assert_eq!(st, MeetingStatus::Failed);
        // Second run: refine must not be called again.
        let m2 = MockLlm::new(vec![r#"{"points":[],"decisions":[],"action_items":[],"risks":[],"open_questions":[]}"#]);
        let st = process_meeting(&db, Some(&m2), "m", None, &PipelineOptions::default(), noop_progress()).await.unwrap();
        assert_eq!(st, MeetingStatus::Done);
        assert_eq!(m2.requests.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn redaction_hides_names_from_provider() {
        let db = setup(CloudPolicy::AllowCloud);
        let m = MockLlm::new(vec![r#"{"patches":[]}"#, r#"{"points":[],"decisions":[],"action_items":[],"risks":[],"open_questions":[]}"#]);
        let opt = PipelineOptions { redact: Some(RedactOptions::all(vec!["张伟".into()])), ..Default::default() };
        process_meeting(&db, Some(&m), "m", None, &opt, noop_progress()).await.unwrap();
        for r in m.requests.lock().unwrap().iter() {
            assert!(!r.user.contains("张伟"), "leaked: {}", r.user);
        }
    }
}
