//! Chunking for LLM stages (architecture PRD 7.1).
//!
//! * Sentences are the smallest unit; a chunk never splits a sentence.
//! * Default budget 4,000 tokens per chunk.
//! * Each chunk carries 2 read-only context lines before and after.
//! * Line format: `L0123 [00:12:05] [对方] text` — numbers and timestamps are
//!   generated locally; the model only ever references line numbers.

use crate::model::{fmt_line_no, fmt_ts, Segment, UiLang};

pub const DEFAULT_CHUNK_TOKENS: usize = 4000;
pub const CONTEXT_LINES: usize = 2;

#[derive(Debug, Clone)]
pub struct Chunk {
    pub index: usize,
    /// Line numbers the model may modify / cite.
    pub editable: Vec<i64>,
    /// Rendered prompt text: context lines are marked read-only.
    pub text: String,
}

/// Rough token estimate good enough for budgeting: CJK ≈ 1 token per char,
/// Latin ≈ 1 token per 4 chars.
pub fn estimate_tokens(s: &str) -> usize {
    let mut cjk = 0usize;
    let mut other = 0usize;
    for c in s.chars() {
        if c.is_ascii() {
            other += 1;
        } else {
            cjk += 1;
        }
    }
    cjk + other.div_ceil(4)
}

pub fn render_line(s: &Segment, lang: UiLang) -> String {
    let who = s
        .speaker_id
        .clone()
        .unwrap_or_else(|| s.track_kind.label(lang).to_string());
    format!("{} [{}] [{}] {}", fmt_line_no(s.line_no), fmt_ts(s.start_ms), who, s.text_final)
}

pub fn make_chunks(segments: &[Segment], budget: usize, lang: UiLang) -> Vec<Chunk> {
    let lines: Vec<String> = segments.iter().map(|s| render_line(s, lang)).collect();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    let mut acc = 0;
    for (i, l) in lines.iter().enumerate() {
        let t = estimate_tokens(l) + 1;
        if acc + t > budget && i > start {
            ranges.push((start, i));
            start = i;
            acc = 0;
        }
        acc += t;
    }
    if start < lines.len() {
        ranges.push((start, lines.len()));
    }

    ranges
        .into_iter()
        .enumerate()
        .map(|(index, (a, b))| {
            let mut text = String::new();
            let ctx_a = a.saturating_sub(CONTEXT_LINES);
            if ctx_a < a {
                text.push_str("<context readonly>\n");
                for l in &lines[ctx_a..a] {
                    text.push_str(l);
                    text.push('\n');
                }
                text.push_str("</context>\n");
            }
            for l in &lines[a..b] {
                text.push_str(l);
                text.push('\n');
            }
            let ctx_b = (b + CONTEXT_LINES).min(lines.len());
            if b < ctx_b {
                text.push_str("<context readonly>\n");
                for l in &lines[b..ctx_b] {
                    text.push_str(l);
                    text.push('\n');
                }
                text.push_str("</context>\n");
            }
            Chunk {
                index,
                editable: segments[a..b].iter().map(|s| s.line_no).collect(),
                text,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TrackKind;

    pub fn segs(n: usize, text: &str) -> Vec<Segment> {
        (0..n)
            .map(|i| Segment {
                id: i as i64 + 1,
                meeting_id: "m".into(),
                line_no: i as i64 + 1,
                track_kind: if i % 2 == 0 { TrackKind::Mic } else { TrackKind::System },
                speaker_id: None,
                start_ms: i as i64 * 5000,
                end_ms: i as i64 * 5000 + 4000,
                lang: "zh".into(),
                text_raw: text.into(),
                text_final: text.into(),
                asr_engine: "t".into(),
            })
            .collect()
    }

    #[test]
    fn line_format() {
        let s = &segs(2, "你好")[1];
        assert_eq!(render_line(s, UiLang::Zh), "L0002 [00:00:05] [对方] 你好");
    }

    #[test]
    fn chunks_cover_all_lines_once() {
        let s = segs(100, &"测".repeat(100));
        let chunks = make_chunks(&s, 1000, UiLang::Zh);
        assert!(chunks.len() > 5);
        let all: Vec<i64> = chunks.iter().flat_map(|c| c.editable.clone()).collect();
        assert_eq!(all, (1..=100).collect::<Vec<_>>());
        assert!(chunks[1].text.starts_with("<context readonly>"));
    }

    #[test]
    fn single_chunk_for_short_meeting() {
        let s = segs(5, "short");
        assert_eq!(make_chunks(&s, DEFAULT_CHUNK_TOKENS, UiLang::Zh).len(), 1);
    }
}
