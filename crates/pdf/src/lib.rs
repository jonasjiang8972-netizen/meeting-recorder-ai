//! Minutes as PDF (product PRD 5.13 V3, F-42), laid out like the Docx.
//!
//! Text is drawn with the fonts of the operating system; only the glyphs used
//! are embedded, so no font ships with the app. Each character takes the first
//! font that has it, so mixed Chinese, Japanese, Korean and Latin text works.

mod fonts;
pub use fonts::NO_FONT;

use anyhow::{anyhow, Result};
use fonts::Fonts;
use krilla::geom::Point;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::text::TextDirection;
use krilla::Document;
use mra_core::export::{minutes_layout, Style};
use mra_core::model::{Meeting, Minutes, Segment, UiLang};
use unicode_segmentation::UnicodeSegmentation;

/// A4 in points.
const PAGE: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 56.0;

pub fn minutes_pdf(meeting: &Meeting, m: &Minutes, segments: &[Segment], ui: UiLang) -> Result<Vec<u8>> {
    render(&meeting.title, &minutes_layout(meeting, m, segments, ui)?, ui)
}

/// Minutes without the transcript, for sending to others.
pub fn minutes_only_pdf(meeting: &Meeting, m: &Minutes, ui: UiLang) -> Result<Vec<u8>> {
    let mut blocks = minutes_layout(meeting, m, &[], ui)?;
    // The last block is the empty transcript's heading.
    blocks.pop();
    render(&meeting.title, &blocks, ui)
}

/// Any export layout, e.g. `export::translated_layout`. `ui` picks the fonts tried first.
pub fn layout_pdf(title: &str, blocks: &[(Style, String)], ui: UiLang) -> Result<Vec<u8>> {
    render(title, blocks, ui)
}

fn render(title: &str, blocks: &[(Style, String)], ui: UiLang) -> Result<Vec<u8>> {
    let mut fonts = Fonts::system(ui, blocks.iter().map(|b| b.1.as_str()))?;
    let mut lines: Vec<(f32, bool, f32, String)> = Vec::new(); // size, bold, space before, text
    for (style, text) in blocks {
        let size = style.half_points() as f32 / 2.0;
        let bold = matches!(style, Style::Title | Style::Heading);
        let before = match style {
            Style::Title => 0.0,
            Style::Heading => 10.0,
            Style::Small => 2.0,
            _ => 3.0,
        };
        // Tabs and control characters have no glyph.
        let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let indent = if *style == Style::Bullet { size } else { 0.0 };
        for (i, l) in wrap(&text, PAGE.0 - 2.0 * MARGIN - indent, &mut |s| fonts.width(s, size, bold)).into_iter().enumerate() {
            lines.push((size, bold, if i == 0 { before } else { 0.0 }, l));
        }
    }

    let mut doc = Document::new();
    doc.set_metadata(Metadata::new().title(title.to_string()).creator("Meeting Recorder AI".into()));
    let mut it = lines.iter().peekable();
    while it.peek().is_some() {
        let settings = PageSettings::from_wh(PAGE.0, PAGE.1).ok_or_else(|| anyhow!("page size"))?;
        let mut page = doc.start_page_with(settings);
        let mut surface = page.surface();
        let mut y = MARGIN;
        while let Some((size, bold, before, text)) = it.peek() {
            let height = size * 1.5;
            let before = if y == MARGIN { 0.0 } else { *before };
            if y + before + height > PAGE.1 - MARGIN && y > MARGIN {
                break;
            }
            // Baseline: about 0.88 em below the top of the text, half the leading above.
            let base = y + before + size * 1.13;
            let mut x = MARGIN;
            for (font, run) in fonts.runs(text, *bold) {
                surface.draw_text(Point::from_xy(x, base), font, *size, &run, false, TextDirection::Auto);
                x += fonts.width(&run, *size, *bold);
            }
            y += before + height;
            it.next();
        }
        surface.finish();
        page.finish();
    }
    doc.finish().map_err(|e| anyhow!("write PDF: {e:?}"))
}

/// Characters that may not start a line, and that may not end one.
const NO_START: &str = "、。，．,.!?！？:;：；)）]］】」』〉》”’…ー々〜%％·ぁぃぅぇぉっゃゅょァィゥェォッャュョ";
const NO_END: &str = "(（[［【「『〈《“‘";

fn wide(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

/// Breaks a paragraph into lines: between words, and between CJK characters.
fn wrap(text: &str, max: f32, width: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    // Pieces that stay together.
    let mut pieces: Vec<String> = Vec::new();
    let mut prev: Option<char> = None;
    for g in text.graphemes(true) {
        let c = g.chars().next().expect("graphemes are not empty");
        let may_break = prev.is_some_and(|p| (p == ' ' && c != ' ') || ((wide(p) || wide(c)) && c != ' ' && !NO_START.contains(c) && !NO_END.contains(p)));
        match pieces.last_mut() {
            Some(last) if !may_break => last.push_str(g),
            _ => pieces.push(g.to_string()),
        }
        prev = g.chars().last();
    }
    let mut out = Vec::new();
    let (mut line, mut w) = (String::new(), 0.0);
    for p in pieces {
        let pw = width(&p);
        // A trailing space may hang over the edge.
        if !line.is_empty() && w + width(p.trim_end()) > max {
            out.push(std::mem::take(&mut line).trim_end().to_string());
            w = 0.0;
        }
        if pw <= max {
            line.push_str(&p);
            w += pw;
            continue;
        }
        // One piece longer than the line (a URL): cut it anywhere.
        for g in p.graphemes(true) {
            let gw = width(g);
            if !line.is_empty() && w + gw > max {
                out.push(std::mem::take(&mut line));
                w = 0.0;
            }
            line.push_str(g);
            w += gw;
        }
    }
    out.push(line.trim_end().to_string());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mra_core::model::*;

    #[test]
    fn lines_break_at_words_and_not_before_punctuation() {
        let mut w = |s: &str| s.chars().map(|c| if wide(c) { 2.0 } else { 1.0 }).sum::<f32>();
        assert_eq!(wrap("hello big world", 10.0, &mut w), ["hello big", "world"]);
        assert_eq!(wrap("一二三四五，六七", 10.0, &mut w), ["一二三四", "五，六七"]);
        assert_eq!(wrap("一二三四「五六」", 10.0, &mut w), ["一二三四", "「五六」"]);
        assert_eq!(wrap("abcdefghijklm", 5.0, &mut w), ["abcde", "fghij", "klm"]);
        assert_eq!(wrap("", 5.0, &mut w), [""]);
    }

    fn sample(lines: usize) -> (Meeting, Minutes, Vec<Segment>) {
        let m = Meeting {
            id: "m".into(),
            title: "技术评审会 Tech Review 2026".into(),
            started_at: 1_765_000_000_000,
            duration_ms: 3_600_000,
            domain_id: None,
            template_id: None,
            cloud_policy: CloudPolicy::LocalOnly,
            status: MeetingStatus::Done,
            folder: String::new(),
        };
        let mins = Minutes {
            summary: "讨论了接口方案，决定采用方案B。".repeat(8),
            decisions: vec![EvidenceItem { text: "采用 Kubernetes 部署".into(), evidence: vec![1] }],
            ..Default::default()
        };
        let texts = ["我们下周三之前完成接口文档的整理工作。", "来週までに仕様書を確認しておきます。", "다음 주까지 확인하겠습니다.", "We ship the release next Wednesday."];
        let segs = (0..lines)
            .map(|i| Segment {
                id: i as i64,
                meeting_id: "m".into(),
                line_no: i as i64 + 1,
                track_kind: TrackKind::Mic,
                speaker_id: Some("张伟".into()),
                start_ms: i as i64 * 1000,
                end_ms: 0,
                lang: String::new(),
                text_raw: String::new(),
                text_final: texts[i % 4].into(),
                asr_engine: String::new(),
            })
            .collect();
        (m, mins, segs)
    }

    /// The text must come back out of the file unchanged (searchable, no
    /// missing glyphs). Needs CJK fonts and pdftotext; skipped without them.
    #[test]
    fn text_can_be_searched_and_copied() {
        let (m, mins, segs) = sample(200);
        let t = std::time::Instant::now();
        let pdf = minutes_pdf(&m, &mins, &segs, UiLang::Zh).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        eprintln!("{} KB in {:?}", pdf.len() / 1024, t.elapsed());
        let f = std::env::temp_dir().join(format!("mra-pdf-{}.pdf", std::process::id()));
        std::fs::write(&f, &pdf).unwrap();
        let out = std::process::Command::new("pdftotext").arg(&f).arg("-").output();
        if std::env::var_os("KEEP_PDF").is_none() {
            let _ = std::fs::remove_file(&f);
        }
        let cjk = Fonts::system(UiLang::Zh, ["中日한"].into_iter()).is_ok_and(|mut f| f.covers("中の한"));
        let Ok(out) = out else { return };
        if !cjk {
            eprintln!("skipped: no CJK fonts");
            return;
        }
        let text: String = String::from_utf8_lossy(&out.stdout).chars().filter(|c| !c.is_whitespace()).collect();
        for want in ["技术评审会TechReview2026", "摘要", "采用Kubernetes部署[L0001]", "逐字稿", "来週までに仕様書を確認しておきます。", "다음주까지확인하겠습니다.", "L0200[00:03:19][张伟]"] {
            assert!(text.contains(want), "{want} not found");
        }
    }
}
