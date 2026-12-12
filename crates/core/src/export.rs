//! Rendering and export (product PRD F-40/F-41, architecture PRD 4.7):
//! minutes JSON → Markdown template → Docx. Archive folder named `日期_主题`.

use crate::chunk::render_line;
use crate::model::{fmt_line_no, Meeting, Minutes, Segment, UiLang};
use anyhow::Result;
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
    let md = minutes_markdown(meeting, m, ui)?;
    let mut doc = Docx::new();
    for line in md.lines() {
        let p = if let Some(h) = line.strip_prefix("# ") {
            Paragraph::new().add_run(Run::new().add_text(h).size(36).bold())
        } else if let Some(h) = line.strip_prefix("## ") {
            Paragraph::new().add_run(Run::new().add_text(h).size(28).bold())
        } else if let Some(b) = line.strip_prefix("- ") {
            Paragraph::new().add_run(Run::new().add_text(format!("• {b}")))
        } else {
            Paragraph::new().add_run(Run::new().add_text(line))
        };
        doc = doc.add_paragraph(p);
    }
    doc = doc.add_paragraph(Paragraph::new().add_run(Run::new().add_text(labels(ui).transcript).size(28).bold()));
    for s in segments {
        doc = doc.add_paragraph(Paragraph::new().add_run(Run::new().add_text(render_line(s, ui)).size(18)));
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    doc.build().pack(&mut buf)?;
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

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
