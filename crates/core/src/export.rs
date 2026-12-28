//! Rendering and export (product PRD F-40/F-41, architecture PRD 4.7):
//! minutes JSON → Markdown template → Docx. Archive folder named `日期_主题`.

use crate::chunk::render_line;
use crate::model::{fmt_line_no, Meeting, Minutes, Segment, UiLang};
use anyhow::Result;
use std::collections::BTreeMap;
use docx_rs::{Docx, Paragraph, Run};
use minijinja::{context, Environment};

const MINUTES_MD: &str = r#"# {{ title }}

{{ labels.date }}：{{ date }}　{{ labels.duration }}：{{ duration }}{% if source == "local" %}　（{{ labels.local }}）{% endif %}

## {{ labels.summary }}

{{ m.summary }}
{% if m.decisions %}
## {{ labels.decisions }}
{% for d in m.decisions %}
- {{ d.text }} {{ refs(d.evidence) }}
{%- endfor %}
{% endif %}{% if m.action_items %}
## {{ labels.actions }}
{% for a in m.action_items %}
- [{% if a.done %}x{% else %} {% endif %}] {{ a.task }}（{{ labels.owner }}：{{ a.owner }}{% if a.due %}，{{ labels.due }}：{{ a.due }}{% endif %}） {{ refs(a.evidence) }}
{%- endfor %}
{% endif %}{% if m.risks %}
## {{ labels.risks }}
{% for r in m.risks %}
- {{ r.text }} {{ refs(r.evidence) }}
{%- endfor %}
{% endif %}{% if m.open_questions %}
## {{ labels.questions }}
{% for q in m.open_questions %}
- {{ q.text }} {{ refs(q.evidence) }}
{%- endfor %}
{% endif %}"#;

struct Labels {
    date: &'static str,
    duration: &'static str,
    summary: &'static str,
    decisions: &'static str,
    actions: &'static str,
    risks: &'static str,
    questions: &'static str,
    owner: &'static str,
    due: &'static str,
    local: &'static str,
    transcript: &'static str,
}

fn labels(ui: UiLang) -> Labels {
    match ui {
        UiLang::Zh => Labels {
            date: "日期",
            duration: "时长",
            summary: "摘要",
            decisions: "决策",
            actions: "待办",
            risks: "风险",
            questions: "未决问题",
            owner: "负责人",
            due: "截止",
            local: "本地分析",
            transcript: "逐字稿",
        },
        UiLang::Ja => Labels {
            date: "日付",
            duration: "時間",
            summary: "要約",
            decisions: "決定事項",
            actions: "ToDo",
            risks: "リスク",
            questions: "未解決事項",
            owner: "担当",
            due: "期限",
            local: "ローカル分析",
            transcript: "文字起こし",
        },
        UiLang::En => Labels {
            date: "Date",
            duration: "Duration",
            summary: "Summary",
            decisions: "Decisions",
            actions: "Action items",
            risks: "Risks",
            questions: "Open questions",
            owner: "Owner",
            due: "Due",
            local: "local analysis",
            transcript: "Transcript",
        },
    }
}

fn fmt_duration(ms: i64) -> String {
    let m = ms / 60_000;
    format!("{}:{:02}", m / 60, m % 60)
}

fn date_of(m: &Meeting) -> String {
    chrono::DateTime::from_timestamp_millis(m.started_at)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// `2026-12-07_技术评审会` — characters illegal in file names are replaced.
pub fn archive_name(m: &Meeting) -> String {
    let date = chrono::DateTime::from_timestamp_millis(m.started_at)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let title: String = m
        .title
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    format!("{date}_{}", title.trim())
}

pub fn minutes_markdown(meeting: &Meeting, m: &Minutes, ui: UiLang) -> Result<String> {
    let mut env = Environment::new();
    env.add_function("refs", |ev: Vec<i64>| -> String {
        if ev.is_empty() {
            String::new()
        } else {
            format!("[{}]", ev.iter().map(|n| fmt_line_no(*n)).collect::<Vec<_>>().join(", "))
        }
    });
    env.add_template("minutes", MINUTES_MD)?;
    let l = labels(ui);
    let out = env.get_template("minutes")?.render(context! {
        title => meeting.title,
        date => date_of(meeting),
        duration => fmt_duration(meeting.duration_ms),
        source => m.source,
        m => m,
        labels => context! {
            date => l.date, duration => l.duration, summary => l.summary, decisions => l.decisions,
            actions => l.actions, risks => l.risks, questions => l.questions, owner => l.owner,
            due => l.due, local => l.local,
        },
    })?;
    Ok(out.trim().to_string() + "\n")
}

pub fn transcript_text(segments: &[Segment], ui: UiLang) -> String {
    segments.iter().map(|s| render_line(s, ui)).collect::<Vec<_>>().join("\n") + "\n"
}

/// Docx with the same structure as the Markdown (headings, bullets, transcript appendix).
pub fn minutes_docx(meeting: &Meeting, m: &Minutes, segments: &[Segment], ui: UiLang) -> Result<Vec<u8>> {
    docx_from(minutes_layout(meeting, m, segments, ui)?)
}

/// How a translation is exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationMode {
    /// Translated minutes and transcript only.
    Only,
    /// Original minutes, then translated minutes; each transcript line
    /// followed by its translation.
    Bilingual,
}

/// Segments with `text_final` replaced by the translation where there is one.
pub fn translated_segments(segments: &[Segment], tl: &BTreeMap<i64, String>) -> Vec<Segment> {
    segments
        .iter()
        .map(|s| {
            let mut s = s.clone();
            if let Some(t) = tl.get(&s.line_no) {
                s.text_final = t.clone();
            }
            s
        })
        .collect()
}

/// Transcript lines for a translated export (render_line format; in
/// bilingual mode a translation line indented under each original).
pub fn translated_lines(segments: &[Segment], tl: &BTreeMap<i64, String>, mode: TranslationMode, ui: UiLang) -> Vec<String> {
    let mut out = Vec::new();
    for s in segments {
        match (mode, tl.get(&s.line_no)) {
            (TranslationMode::Only, _) => out.extend(translated_segments(std::slice::from_ref(s), tl).iter().map(|x| render_line(x, ui))),
            (TranslationMode::Bilingual, t) => {
                out.push(render_line(s, ui));
                if let Some(t) = t {
                    out.push(format!("      ↳ {t}"));
                }
            }
        }
    }
    out
}

/// Markdown of minutes + transcript with a translation. `tl_minutes` are the
/// translated minutes (None: not translated); `tl_ui` labels the translated part.
#[allow(clippy::too_many_arguments)]
pub fn translated_markdown(
    meeting: &Meeting,
    m: &Minutes,
    tl_minutes: Option<&Minutes>,
    segments: &[Segment],
    tl: &BTreeMap<i64, String>,
    mode: TranslationMode,
    ui: UiLang,
    tl_ui: UiLang,
) -> Result<String> {
    let mut s = String::new();
    if mode == TranslationMode::Bilingual || tl_minutes.is_none() {
        s.push_str(&minutes_markdown(meeting, m, ui)?);
        s.push_str("\n---\n\n");
    }
    if let Some(t) = tl_minutes {
        s.push_str(&minutes_markdown(meeting, t, tl_ui)?);
        s.push_str("\n---\n\n");
    }
    s.push_str(&translated_lines(segments, tl, mode, tl_ui).join("\n"));
    s.push('\n');
    Ok(s)
}

#[allow(clippy::too_many_arguments)]
pub fn translated_docx(
    meeting: &Meeting,
    m: &Minutes,
    tl_minutes: Option<&Minutes>,
    segments: &[Segment],
    tl: &BTreeMap<i64, String>,
    mode: TranslationMode,
    ui: UiLang,
    tl_ui: UiLang,
) -> Result<Vec<u8>> {
    docx_from(translated_layout(meeting, m, tl_minutes, segments, tl, mode, ui, tl_ui)?)
}

/// `minutes_layout` with a translation, for the Docx and PDF exports.
#[allow(clippy::too_many_arguments)]
pub fn translated_layout(
    meeting: &Meeting,
    m: &Minutes,
    tl_minutes: Option<&Minutes>,
    segments: &[Segment],
    tl: &BTreeMap<i64, String>,
    mode: TranslationMode,
    ui: UiLang,
    tl_ui: UiLang,
) -> Result<Vec<(Style, String)>> {
    let mut md = String::new();
    if mode == TranslationMode::Bilingual || tl_minutes.is_none() {
        md.push_str(&minutes_markdown(meeting, m, ui)?);
    }
    if let Some(t) = tl_minutes {
        md.push_str(&minutes_markdown(meeting, t, tl_ui)?);
    }
    Ok(layout(&md, &translated_lines(segments, tl, mode, tl_ui), tl_ui))
}

/// One paragraph of an exported document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Title,
    Heading,
    Bullet,
    Body,
    /// A transcript line.
    Small,
}

impl Style {
    /// Font size in half points, shared by Docx and PDF.
    pub fn half_points(&self) -> usize {
        match self {
            Style::Title => 36,
            Style::Heading => 28,
            Style::Bullet | Style::Body => 21,
            Style::Small => 18,
        }
    }
}

/// Minutes and transcript as styled paragraphs: the layout of the Docx and
/// PDF exports.
pub fn minutes_layout(meeting: &Meeting, m: &Minutes, segments: &[Segment], ui: UiLang) -> Result<Vec<(Style, String)>> {
    let md = minutes_markdown(meeting, m, ui)?;
    let lines: Vec<String> = segments.iter().map(|s| render_line(s, ui)).collect();
    Ok(layout(&md, &lines, ui))
}

fn layout(md: &str, transcript: &[String], ui: UiLang) -> Vec<(Style, String)> {
    let mut out: Vec<(Style, String)> = md
        .lines()
        .map(|line| {
            if let Some(h) = line.strip_prefix("# ") {
                (Style::Title, h.to_string())
            } else if let Some(h) = line.strip_prefix("## ") {
                (Style::Heading, h.to_string())
            } else if let Some(b) = line.strip_prefix("- ") {
                (Style::Bullet, format!("• {b}"))
            } else {
                (Style::Body, line.to_string())
            }
        })
        .collect();
    out.push((Style::Heading, labels(ui).transcript.to_string()));
    out.extend(transcript.iter().map(|l| (Style::Small, l.clone())));
    out
}

fn docx_from(blocks: Vec<(Style, String)>) -> Result<Vec<u8>> {
    let mut doc = Docx::new();
    for (style, text) in blocks {
        let run = Run::new().add_text(text);
        let run = match style {
            Style::Title | Style::Heading => run.size(style.half_points()).bold(),
            Style::Small => run.size(style.half_points()),
            // Word's own default size.
            Style::Bullet | Style::Body => run,
        };
        doc = doc.add_paragraph(Paragraph::new().add_run(run));
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    doc.build().pack(&mut buf)?;
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn translated_exports() {
        let segs = vec![Segment {
            id: 1, meeting_id: "m".into(), line_no: 1, track_kind: TrackKind::Mic, speaker_id: Some("A".into()),
            start_ms: 0, end_ms: 900, lang: "zh".into(), text_raw: "你好".into(), text_final: "你好".into(), asr_engine: "t".into(),
        }];
        let tl: BTreeMap<i64, String> = [(1, "Hello".to_string())].into();
        let only = translated_lines(&segs, &tl, TranslationMode::Only, UiLang::En);
        assert!(only[0].ends_with("Hello") && only.len() == 1);
        let bi = translated_lines(&segs, &tl, TranslationMode::Bilingual, UiLang::En);
        assert_eq!(bi.len(), 2);
        assert!(bi[0].ends_with("你好") && bi[1].ends_with("↳ Hello"));
        let md = translated_markdown(&meeting(), &minutes(), Some(&minutes()), &segs, &tl, TranslationMode::Bilingual, UiLang::Zh, UiLang::En).unwrap();
        assert!(md.contains("## 摘要") && md.contains("## Summary") && md.contains("↳ Hello"));
        assert!(!translated_docx(&meeting(), &minutes(), None, &segs, &tl, TranslationMode::Only, UiLang::Zh, UiLang::En).unwrap().is_empty());
    }

    fn meeting() -> Meeting {
        Meeting {
            id: "m".into(),
            title: "技术评审会/第2次".into(),
            started_at: 1_765_000_000_000,
            duration_ms: 3_600_000,
            domain_id: None,
            template_id: None,
            cloud_policy: CloudPolicy::LocalOnly,
            status: MeetingStatus::Done,
            folder: String::new(),
        }
    }

    fn minutes() -> Minutes {
        Minutes {
            summary: "讨论了接口方案。".into(),
            decisions: vec![EvidenceItem { text: "采用方案B".into(), evidence: vec![3] }],
            action_items: vec![ActionItem { task: "整理接口文档".into(), owner: "张伟".into(), due: "下周三".into(), evidence: vec![2], done: false }],
            risks: vec![],
            open_questions: vec![],
            source: "cloud".into(),
        }
    }

    #[test]
    fn markdown() {
        let md = minutes_markdown(&meeting(), &minutes(), UiLang::Zh).unwrap();
        assert!(md.starts_with("# 技术评审会/第2次"));
        assert!(md.contains("- 采用方案B [L0003]"));
        assert!(md.contains("- [ ] 整理接口文档（负责人：张伟，截止：下周三） [L0002]"));
        assert!(!md.contains("## 风险"));
    }

    #[test]
    fn docx_builds() {
        let bytes = minutes_docx(&meeting(), &minutes(), &[], UiLang::Ja).unwrap();
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn archive_naming() {
        assert!(archive_name(&meeting()).ends_with("_技术评审会_第2次"));
    }
}
