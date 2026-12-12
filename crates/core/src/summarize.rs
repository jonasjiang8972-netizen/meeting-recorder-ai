//! Summarize stage: map per chunk, then reduce (architecture PRD 7.3).
//!
//! Local validation: items whose `evidence` is empty or points at a line that
//! does not exist are dropped; an owner must be a speaker name or a name that
//! appears in the transcript, otherwise it becomes "待确认".

use crate::model::{ActionItem, EvidenceItem, Minutes, Segment, OWNER_TBD};
use std::collections::HashSet;

pub fn map_system_prompt(template_hint: &str) -> String {
    format!(
        r#"You extract meeting minutes from a transcript chunk. Lines look like `L0123 [hh:mm:ss] [speaker] text`.
Lines inside <context readonly> are context only; do not cite them.
{template_hint}
Every item MUST cite the supporting line numbers in "evidence" as integers (L0123 → 123). Items without evidence are discarded.
Never invent facts, owners or dates that are not in the transcript. Write in the transcript's main language.
Return JSON only:
{{"points":[{{"text":"","evidence":[1]}}],"decisions":[{{"text":"","evidence":[1]}}],"action_items":[{{"task":"","owner":"","due":"","evidence":[1]}}],"risks":[{{"text":"","evidence":[1]}}],"open_questions":[{{"text":"","evidence":[1]}}]}}"#
    )
}

pub fn reduce_system_prompt(max_summary_chars: usize) -> String {
    format!(
        r#"You merge partial meeting minutes extracted from consecutive chunks of one meeting.
- Merge duplicates and items about the same matter; union their evidence line numbers.
- If items contradict, keep the later one and append "(更正 / 訂正 / revised)" to it.
- Write a summary of at most {max_summary_chars} characters.
- Keep every evidence array; never invent new line numbers.
Return JSON only:
{{"summary":"","decisions":[{{"text":"","evidence":[1]}}],"action_items":[{{"task":"","owner":"","due":"","evidence":[1]}}],"risks":[{{"text":"","evidence":[1]}}],"open_questions":[{{"text":"","evidence":[1]}}]}}"#
    )
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Partial {
    #[serde(default)]
    pub points: Vec<EvidenceItem>,
    #[serde(default)]
    pub decisions: Vec<EvidenceItem>,
    #[serde(default)]
    pub action_items: Vec<ActionItem>,
    #[serde(default)]
    pub risks: Vec<EvidenceItem>,
    #[serde(default)]
    pub open_questions: Vec<EvidenceItem>,
}

/// Builds Minutes directly from one partial (short meeting = one chunk).
pub fn partial_to_minutes(p: Partial) -> Minutes {
    let summary = p.points.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join("；");
    Minutes {
        summary,
        decisions: p.decisions,
        action_items: p.action_items,
        risks: p.risks,
        open_questions: p.open_questions,
        source: "cloud".into(),
    }
}

pub struct Validator {
    lines: HashSet<i64>,
    transcript: String,
    speakers: HashSet<String>,
}

impl Validator {
    pub fn new(segments: &[Segment]) -> Self {
        Self {
            lines: segments.iter().map(|s| s.line_no).collect(),
            transcript: segments.iter().map(|s| s.text_final.as_str()).collect::<Vec<_>>().join("\n"),
            speakers: segments.iter().filter_map(|s| s.speaker_id.clone()).collect(),
        }
    }

    fn clean_evidence(&self, ev: &[i64]) -> Vec<i64> {
        let mut v: Vec<i64> = ev.iter().copied().filter(|n| self.lines.contains(n)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    fn items(&self, items: Vec<EvidenceItem>) -> Vec<EvidenceItem> {
        items
            .into_iter()
            .filter_map(|mut i| {
                i.evidence = self.clean_evidence(&i.evidence);
                (!i.evidence.is_empty() && !i.text.trim().is_empty()).then_some(i)
            })
            .collect()
    }

    pub fn validate_partial(&self, p: Partial) -> Partial {
        Partial {
            points: self.items(p.points),
            decisions: self.items(p.decisions),
            action_items: self.actions(p.action_items),
            risks: self.items(p.risks),
            open_questions: self.items(p.open_questions),
        }
    }

    fn actions(&self, items: Vec<ActionItem>) -> Vec<ActionItem> {
        items
            .into_iter()
            .filter_map(|mut a| {
                a.evidence = self.clean_evidence(&a.evidence);
                if a.evidence.is_empty() || a.task.trim().is_empty() {
                    return None;
                }
                let owner = a.owner.trim();
                if owner.is_empty() || !(self.speakers.contains(owner) || self.transcript.contains(owner)) {
                    a.owner = OWNER_TBD.into();
                }
                Some(a)
            })
            .collect()
    }

    pub fn validate_minutes(&self, mut m: Minutes) -> Minutes {
        m.decisions = self.items(m.decisions);
        m.action_items = self.actions(m.action_items);
        m.risks = self.items(m.risks);
        m.open_questions = self.items(m.open_questions);
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TrackKind;

    fn seg(n: i64, text: &str) -> Segment {
        Segment {
            id: n,
            meeting_id: "m".into(),
            line_no: n,
            track_kind: TrackKind::System,
            speaker_id: None,
            start_ms: 0,
            end_ms: 0,
            lang: "zh".into(),
            text_raw: text.into(),
            text_final: text.into(),
            asr_engine: "t".into(),
        }
    }

    #[test]
    fn drops_items_without_valid_evidence_and_fixes_owner() {
        let segs = vec![seg(1, "张伟负责周五前提交方案"), seg(2, "决定采用方案B")];
        let v = Validator::new(&segs);
        let m = Minutes {
            decisions: vec![
                EvidenceItem { text: "采用方案B".into(), evidence: vec![2] },
                EvidenceItem { text: "编造的结论".into(), evidence: vec![99] },
                EvidenceItem { text: "无出处".into(), evidence: vec![] },
            ],
            action_items: vec![
                ActionItem { task: "提交方案".into(), owner: "张伟".into(), due: "周五".into(), evidence: vec![1], done: false },
                ActionItem { task: "写文档".into(), owner: "李雷".into(), due: "".into(), evidence: vec![1, 1], done: false },
            ],
            ..Default::default()
        };
        let out = v.validate_minutes(m);
        assert_eq!(out.decisions.len(), 1);
        assert_eq!(out.action_items[0].owner, "张伟");
        assert_eq!(out.action_items[1].owner, OWNER_TBD);
        assert_eq!(out.action_items[1].evidence, vec![1]);
    }
}
