//! Shared data types. Segments (sentences) are the smallest unit referenced
//! anywhere in the system; `line_no` is the stable id sent to the LLM (L0001…).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    /// Local microphone: "我" (me).
    Mic,
    /// System audio (the other side of an online meeting): "对方" (them).
    System,
}

impl TrackKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TrackKind::Mic => "mic",
            TrackKind::System => "system",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "mic" => Some(TrackKind::Mic),
            "system" => Some(TrackKind::System),
            _ => None,
        }
    }
    /// Label shown in transcript lines and prompts.
    pub fn label(&self, ui_lang: UiLang) -> &'static str {
        match (self, ui_lang) {
            (TrackKind::Mic, UiLang::Zh) => "我",
            (TrackKind::System, UiLang::Zh) => "对方",
            (TrackKind::Mic, UiLang::Ja) => "自分",
            (TrackKind::System, UiLang::Ja) => "相手",
            (TrackKind::Mic, UiLang::En) => "Me",
            (TrackKind::System, UiLang::En) => "Them",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiLang {
    #[default]
    Zh,
    Ja,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloudPolicy {
    /// Nothing about this meeting ever leaves the machine.
    #[default]
    LocalOnly,
    AllowCloud,
}

impl CloudPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            CloudPolicy::LocalOnly => "local_only",
            CloudPolicy::AllowCloud => "allow_cloud",
        }
    }
    pub fn parse(s: &str) -> Self {
        if s == "allow_cloud" {
            CloudPolicy::AllowCloud
        } else {
            CloudPolicy::LocalOnly
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeetingStatus {
    Recording,
    Transcribing,
    Refining,
    Summarizing,
    /// Cloud stages are waiting for the network.
    Queued,
    Done,
    Failed,
}

impl MeetingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            MeetingStatus::Recording => "recording",
            MeetingStatus::Transcribing => "transcribing",
            MeetingStatus::Refining => "refining",
            MeetingStatus::Summarizing => "summarizing",
            MeetingStatus::Queued => "queued",
            MeetingStatus::Done => "done",
            MeetingStatus::Failed => "failed",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "recording" => Self::Recording,
            "transcribing" => Self::Transcribing,
            "refining" => Self::Refining,
            "summarizing" => Self::Summarizing,
            "queued" => Self::Queued,
            "done" => Self::Done,
            _ => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    /// Unix millis.
    pub started_at: i64,
    pub duration_ms: i64,
    pub domain_id: Option<String>,
    pub template_id: Option<String>,
    pub cloud_policy: CloudPolicy,
    pub status: MeetingStatus,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub id: i64,
    pub meeting_id: String,
    /// 1-based, stable once assigned. Rendered as L0001.
    pub line_no: i64,
    pub track_kind: TrackKind,
    pub speaker_id: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub lang: String,
    pub text_raw: String,
    /// Text after dictionary + accepted LLM corrections.
    pub text_final: String,
    pub asr_engine: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionSource {
    Dict,
    Llm,
    User,
}

impl CorrectionSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dict => "dict",
            Self::Llm => "llm",
            Self::User => "user",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "dict" => Self::Dict,
            "llm" => Self::Llm,
            _ => Self::User,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Correction {
    pub id: i64,
    pub segment_id: i64,
    pub from_text: String,
    pub to_text: String,
    pub source: CorrectionSource,
    pub term_id: Option<String>,
    /// "applied" | "rejected"
    pub status: String,
}

/// Final minutes schema (architecture PRD 7.3). Every conclusion carries the
/// transcript line numbers that support it.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Minutes {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub decisions: Vec<EvidenceItem>,
    #[serde(default)]
    pub action_items: Vec<ActionItem>,
    #[serde(default)]
    pub risks: Vec<EvidenceItem>,
    #[serde(default)]
    pub open_questions: Vec<EvidenceItem>,
    /// "cloud" or "local" (rule-based / local model).
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EvidenceItem {
    pub text: String,
    #[serde(default)]
    pub evidence: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActionItem {
    pub task: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub due: String,
    #[serde(default)]
    pub evidence: Vec<i64>,
    #[serde(default)]
    pub done: bool,
}

pub const OWNER_TBD: &str = "待确认";

pub fn fmt_line_no(n: i64) -> String {
    format!("L{:04}", n)
}

pub fn fmt_ts(ms: i64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        assert_eq!(fmt_line_no(123), "L0123");
        assert_eq!(fmt_ts(725_000), "00:12:05");
    }
}
