//! Offline, rule-based analysis (product PRD 5.7, architecture PRD 4.9).
//! Works with no network and no API key, needs no extra model, and finishes
//! in well under 10 s for a long meeting.

use crate::dict::Glossary;
use crate::model::{ActionItem, EvidenceItem, Minutes, Segment, UiLang, OWNER_TBD};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Analysis {
    pub keywords: Vec<Keyword>,
    pub talk_time: Vec<TalkTime>,
    pub chapters: Vec<Chapter>,
    pub minutes: Minutes,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keyword {
    pub text: String,
    pub count: usize,
    pub in_glossary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TalkTime {
    pub speaker: String,
    pub ms: i64,
    pub share: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub start_line: i64,
    pub end_line: i64,
    pub start_ms: i64,
    pub title: String,
}

/// Commitment / deadline patterns: zh, ja, en.
static ACTION_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    [
        r"我来|我去|我负责|我会|由我|交给我|你来|你负责|麻烦你|请你|需要(你|我们)|跟进|落实",
        r"(之前|以前|前)(完成|提交|给到|发出|确认|交付)|截止|deadline|下周[一二三四五六日天]?(前|之前)?|月底|本周内|明天(之前)?",
        r"私が(やります|対応します|担当します)|お願いします|対応(します|お願い)|までに|締め切り|来週(まで)?|宿題",
        r"(?i)\b(i'll|i will|we'll|let me|can you|could you|please|action item|follow up|by (monday|tuesday|wednesday|thursday|friday|eod|end of)|due)\b",
    ]
    .iter()
    .map(|p| Regex::new(p).unwrap())
    .collect()
});

static DUE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(今天|明天|后天|本周[一二三四五六日天]?|下周[一二三四五六日天]?|月底|\d{1,2}月\d{1,2}[日号]|周[一二三四五六日天]|今日|明日|来週|今週|\d{1,2}/\d{1,2}|by \w+day|eod|end of (the )?(week|month))").unwrap()
});

static QUESTION: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"([？?]\s*$)|((吗|呢|么|嘛)[。．.!！]?\s*$)|((ですか|ますか|でしょうか|か)[。．]?\s*$)|(?i)^(what|why|how|when|who|where|is|are|can|could|should|do|does)\b").unwrap()
});

static DECISION: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)决定|确定(了|采用|用)|就这么定|定下来|同意|批准|采用|決定|決まり|合意|承認|we('ve| have)? decided|agreed|let's go with|approved").unwrap()
});

static RISK: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)风险|问题是|担心|可能(会)?(延期|来不及|不够)|卡住|阻塞|リスク|懸念|遅れ|risk|blocker|concern|delay").unwrap()
});

const CHAPTER_GAP_MS: i64 = 20_000;
const CHAPTER_MAX_MS: i64 = 15 * 60_000;

pub fn analyze(segments: &[Segment], glossary: Option<&Glossary>, ui: UiLang) -> Analysis {
    let minutes = Minutes {
        summary: build_summary(segments, ui),
        decisions: grep_items(segments, &DECISION),
        action_items: action_candidates(segments),
        risks: grep_items(segments, &RISK),
        open_questions: questions(segments),
        source: "local".into(),
    };
    Analysis {
        keywords: keywords(segments, glossary, 20),
        talk_time: talk_time(segments, ui),
        chapters: chapters(segments),
        minutes,
    }
}

fn speaker_of(s: &Segment, ui: UiLang) -> String {
    s.speaker_id.clone().unwrap_or_else(|| s.track_kind.label(ui).to_string())
}

pub fn talk_time(segments: &[Segment], ui: UiLang) -> Vec<TalkTime> {
    let mut m: HashMap<String, i64> = HashMap::new();
    for s in segments {
        *m.entry(speaker_of(s, ui)).or_default() += (s.end_ms - s.start_ms).max(0);
    }
    let total: i64 = m.values().sum::<i64>().max(1);
    let mut v: Vec<TalkTime> = m
        .into_iter()
        .map(|(speaker, ms)| TalkTime { speaker, ms, share: ms as f64 / total as f64 })
        .collect();
    v.sort_by(|a, b| b.ms.cmp(&a.ms));
    v
}

pub fn chapters(segments: &[Segment]) -> Vec<Chapter> {
    let mut out: Vec<Chapter> = Vec::new();
    if segments.is_empty() {
        return out;
    }
    let mut start = 0usize;
    for i in 1..=segments.len() {
        let boundary = i == segments.len()
            || segments[i].start_ms - segments[i - 1].end_ms >= CHAPTER_GAP_MS
            || segments[i].start_ms - segments[start].start_ms >= CHAPTER_MAX_MS;
        if boundary {
            let slice = &segments[start..i];
            out.push(Chapter {
                start_line: slice[0].line_no,
                end_line: slice[slice.len() - 1].line_no,
                start_ms: slice[0].start_ms,
                title: chapter_title(slice),
            });
            start = i;
        }
    }
    out
}

fn chapter_title(slice: &[Segment]) -> String {
    let kw = keywords(slice, None, 3);
    if kw.is_empty() {
        let first: String = slice[0].text_final.chars().take(20).collect();
        first
    } else {
        kw.iter().map(|k| k.text.as_str()).collect::<Vec<_>>().join(" · ")
    }
}

const STOP_ZH: &[&str] = &[
    "我们", "你们", "他们", "这个", "那个", "就是", "然后", "一个", "没有", "可以", "什么", "因为", "所以", "但是",
    "还是", "已经", "现在", "如果", "的话", "这样", "那么", "其实", "觉得", "知道", "大家", "一下", "时候", "问题",
    "です", "ます", "して", "これ", "それ", "あの", "その", "ので", "から", "という", "ですね", "ている",
];
const STOP_EN: &[&str] = &[
    "the", "and", "that", "this", "with", "have", "will", "from", "they", "what", "there", "about", "which", "would",
    "could", "should", "their", "been", "were", "just", "like", "yeah", "okay", "really", "think", "going", "know",
];

/// Frequency-based keywords: CJK 2–4-grams and Latin words, glossary terms
/// boosted. (A TextRank pass can replace the scoring later without API change.)
pub fn keywords(segments: &[Segment], glossary: Option<&Glossary>, top: usize) -> Vec<Keyword> {
    let text: String = segments.iter().map(|s| s.text_final.as_str()).collect::<Vec<_>>().join("\n");
    let mut counts: HashMap<String, usize> = HashMap::new();

    for w in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let lw = w.to_lowercase();
        if lw.len() >= 3 && !lw.chars().all(|c| c.is_ascii_digit()) && !STOP_EN.contains(&lw.as_str()) {
            *counts.entry(w.to_string()).or_default() += 1;
        }
    }
    for run in text.split(|c: char| c.is_ascii() || c.is_whitespace() || is_cjk_punct(c)) {
        let chars: Vec<char> = run.chars().collect();
        for n in 2..=4 {
            if chars.len() < n {
                break;
            }
            for w in chars.windows(n) {
                let s: String = w.iter().collect();
                if !STOP_ZH.iter().any(|st| s.contains(st)) {
                    *counts.entry(s).or_default() += 1;
                }
            }
        }
    }

    let mut kws: Vec<Keyword> = Vec::new();
    if let Some(g) = glossary {
        for t in g.terms() {
            let c = text.matches(t.term.as_str()).count();
            if c > 0 {
                kws.push(Keyword { text: t.term.clone(), count: c, in_glossary: true });
            }
        }
    }
    let mut rest: Vec<(String, usize)> = counts.into_iter().filter(|(_, c)| *c >= 2).collect();
    // Prefer longer n-grams when they are as frequent as their parts.
    rest.sort_by(|a, b| (b.1 * b.0.chars().count().min(4)).cmp(&(a.1 * a.0.chars().count().min(4))).then(a.0.cmp(&b.0)));
    for (w, c) in rest {
        if kws.len() >= top {
            break;
        }
        if kws.iter().any(|k| k.text.contains(&w) || w.contains(&k.text)) {
            continue;
        }
        kws.push(Keyword { text: w, count: c, in_glossary: false });
    }
    kws.sort_by(|a, b| b.in_glossary.cmp(&a.in_glossary).then(b.count.cmp(&a.count)));
    kws.truncate(top);
    kws
}

fn is_cjk_punct(c: char) -> bool {
    matches!(c, '，' | '。' | '、' | '？' | '！' | '：' | '；' | '「' | '」' | '（' | '）' | '…' | '・' | '“' | '”')
}

fn grep_items(segments: &[Segment], re: &Regex) -> Vec<EvidenceItem> {
    segments
        .iter()
        .filter(|s| re.is_match(&s.text_final))
        .map(|s| EvidenceItem { text: s.text_final.clone(), evidence: vec![s.line_no] })
        .collect()
}

pub fn action_candidates(segments: &[Segment]) -> Vec<ActionItem> {
    segments
        .iter()
        .filter(|s| ACTION_PATTERNS.iter().filter(|re| re.is_match(&s.text_final)).count() >= 1)
        .filter(|s| !QUESTION.is_match(&s.text_final) || DUE.is_match(&s.text_final))
        .map(|s| ActionItem {
            task: s.text_final.clone(),
            owner: s.speaker_id.clone().unwrap_or_else(|| OWNER_TBD.to_string()),
            due: DUE.find(&s.text_final).map(|m| m.as_str().to_string()).unwrap_or_default(),
            evidence: vec![s.line_no],
            done: false,
        })
        .collect()
}

pub fn questions(segments: &[Segment]) -> Vec<EvidenceItem> {
    grep_items(segments, &QUESTION)
}

fn build_summary(segments: &[Segment], ui: UiLang) -> String {
    if segments.is_empty() {
        return String::new();
    }
    let dur = segments.last().map(|s| s.end_ms).unwrap_or(0) - segments[0].start_ms;
    let mins = (dur as f64 / 60_000.0).round() as i64;
    let kw = keywords(segments, None, 5).into_iter().map(|k| k.text).collect::<Vec<_>>().join("、");
    match ui {
        UiLang::Zh => format!("本地规则分析：会议约 {mins} 分钟，共 {} 句。主要话题：{kw}。", segments.len()),
        UiLang::Ja => format!("ローカル分析：会議時間 約{mins}分、{}文。主な話題：{kw}。", segments.len()),
        UiLang::En => format!("Local rule-based analysis: about {mins} min, {} lines. Main topics: {kw}.", segments.len()),
    }
}

/// Recomputes the stored talk times after speakers were merged or renamed.
pub fn refresh_talk_time(db: &crate::db::Db, meeting_id: &str, ui: UiLang) -> anyhow::Result<()> {
    let key = format!("analysis:{meeting_id}");
    if let Some(mut a) = db.get_setting(&key)?.and_then(|s| serde_json::from_str::<Analysis>(&s).ok()) {
        a.talk_time = analyze(&db.segments(meeting_id)?, None, ui).talk_time;
        db.set_setting(&key, &serde_json::to_string(&a)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TrackKind;

    fn seg(n: i64, start: i64, kind: TrackKind, text: &str) -> Segment {
        Segment {
            id: n,
            meeting_id: "m".into(),
            line_no: n,
            track_kind: kind,
            speaker_id: None,
            start_ms: start,
            end_ms: start + 3000,
            lang: "zh".into(),
            text_raw: text.into(),
            text_final: text.into(),
            asr_engine: "t".into(),
        }
    }

    #[test]
    fn rules() {
        let segs = vec![
            seg(1, 0, TrackKind::System, "接口文档什么时候能给到？"),
            seg(2, 4000, TrackKind::Mic, "我来整理接口文档，下周三之前发出"),
            seg(3, 8000, TrackKind::System, "好的，那就决定采用方案B"),
            seg(4, 60_000, TrackKind::System, "来週までに見積もりをお願いします"),
            seg(5, 64_000, TrackKind::Mic, "I'll follow up by Friday."),
            seg(6, 70_000, TrackKind::Mic, "主要风险是测试环境可能来不及"),
        ];
        let a = analyze(&segs, None, UiLang::Zh);
        let lines: Vec<i64> = a.minutes.action_items.iter().map(|x| x.evidence[0]).collect();
        assert_eq!(lines, vec![2, 4, 5]);
        assert_eq!(a.minutes.action_items[0].due, "下周三");
        assert_eq!(a.minutes.open_questions[0].evidence, vec![1]);
        assert_eq!(a.minutes.decisions[0].evidence, vec![3]);
        assert_eq!(a.minutes.risks[0].evidence, vec![6]);
        assert_eq!(a.chapters.len(), 2);
        assert_eq!(a.talk_time.len(), 2);
        assert!(a.keywords.iter().any(|k| k.text.contains("接口文档")));
        assert_eq!(a.minutes.source, "local");
    }

    #[test]
    fn fast_on_long_meeting() {
        let segs: Vec<Segment> = (0..2000)
            .map(|i| seg(i, i * 5000, TrackKind::Mic, "我们讨论一下项目进度和接口文档的交付时间安排"))
            .collect();
        let t = std::time::Instant::now();
        analyze(&segs, None, UiLang::Zh);
        assert!(t.elapsed().as_secs() < 10);
    }
}
