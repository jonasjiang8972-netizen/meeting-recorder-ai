//! Font choice: a short list of system fonts per language, then any installed
//! font that has the character.

use anyhow::{anyhow, Result};
use fontdb::{Database, Family, Query, Weight, ID};
use krilla::text::Font;
use mra_core::model::UiLang;
use std::collections::HashMap;

/// macOS, Windows and Linux names, best first.
const ZH: &[&str] = &["Hiragino Sans GB", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", "Heiti SC", "STHeiti", "SimSun"];
const JA: &[&str] = &["Hiragino Sans", "Hiragino Kaku Gothic ProN", "Yu Gothic", "Meiryo", "Noto Sans CJK JP", "MS Gothic"];
const KO: &[&str] = &["Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR"];
const LATIN: &[&str] = &["Helvetica Neue", "Arial", "Segoe UI", "Liberation Sans", "DejaVu Sans"];

struct Loaded {
    font: Font,
    data: Vec<u8>,
    index: u32,
    /// Advance in em, None when the font lacks the character.
    advance: HashMap<char, Option<f32>>,
}

impl Loaded {
    fn advance(&mut self, c: char) -> Option<f32> {
        if let Some(a) = self.advance.get(&c) {
            return *a;
        }
        let a = ttf_parser::Face::parse(&self.data, self.index).ok().and_then(|f| {
            let g = f.glyph_index(c)?;
            Some(f.glyph_hor_advance(g)? as f32 / f.units_per_em() as f32)
        });
        self.advance.insert(c, a);
        a
    }
}

pub struct Fonts {
    db: Database,
    /// Regular and bold chains; index 0 is the main font.
    loaded: [Vec<Loaded>; 2],
    /// Characters no preferred font has: position in the chain, None = nowhere.
    other: [HashMap<char, Option<usize>>; 2],
}

fn load(db: &Database, id: ID) -> Option<Loaded> {
    // Fonts without outlines (colour emoji, Apple's newest format) cannot be embedded.
    let (data, index) = db.with_face_data(id, |d, i| {
        let f = ttf_parser::RawFace::parse(d, i).ok()?;
        let has = |t: &[u8; 4]| f.table(ttf_parser::Tag::from_bytes(t)).is_some();
        ((has(b"glyf") || has(b"CFF ")) && !has(b"sbix") && !has(b"CBDT") && !has(b"hvgl")).then(|| (d.to_vec(), i))
    })??;
    let font = Font::new(data.clone().into(), index)?;
    Some(Loaded { font, data, index, advance: HashMap::new() })
}

impl Fonts {
    /// `texts` decides between Chinese and Japanese letter shapes.
    pub fn system<'a>(ui: UiLang, texts: impl Iterator<Item = &'a str>) -> Result<Self> {
        let mut db = Database::new();
        db.load_system_fonts();
        let (mut kana, mut han) = (0usize, 0usize);
        for c in texts.flat_map(str::chars) {
            match c {
                '\u{3040}'..='\u{30ff}' => kana += 1,
                '\u{4e00}'..='\u{9fff}' => han += 1,
                _ => {}
            }
        }
        let ja = kana * 2 > han || (ui == UiLang::Ja && kana > 0);
        let chain: Vec<&str> = match (ui, ja) {
            (UiLang::En, true) => [LATIN, JA, ZH, KO].concat(),
            (UiLang::En, false) => [LATIN, ZH, JA, KO].concat(),
            (_, true) => [JA, ZH, KO, LATIN].concat(),
            (_, false) => [ZH, JA, KO, LATIN].concat(),
        };
        let pick = |weight: Weight| -> Vec<Loaded> {
            chain
                .iter()
                .filter_map(|n| {
                    let id = db.query(&Query { families: &[Family::Name(n)], weight, ..Default::default() })?;
                    load(&db, id)
                })
                .collect()
        };
        let mut loaded = [pick(Weight::NORMAL), pick(Weight::BOLD)];
        for l in &mut loaded {
            if l.is_empty() {
                let any = db.faces().map(|f| f.id).find_map(|id| load(&db, id));
                l.push(any.ok_or_else(|| anyhow!("no usable font on this computer"))?);
            }
        }
        Ok(Self { db, loaded, other: Default::default() })
    }

    /// Chain position of the font for `c`; the main font when nothing has it.
    fn find(&mut self, c: char, bold: bool) -> Option<usize> {
        let b = bold as usize;
        if let Some(i) = self.loaded[b].iter_mut().position(|l| l.advance(c).is_some()) {
            return Some(i);
        }
        if let Some(i) = self.other[b].get(&c) {
            return *i;
        }
        // Another script (Thai, Hindi, ...): any installed font that has it.
        let id = self.db.faces().map(|f| f.id).find(|id| {
            let has = |d: &[u8], i| ttf_parser::Face::parse(d, i).is_ok_and(|f| f.glyph_index(c).is_some());
            self.db.with_face_data(*id, has) == Some(true)
        });
        let at = id.and_then(|id| load(&self.db, id)).map(|l| {
            self.loaded[b].push(l);
            self.loaded[b].len() - 1
        });
        self.other[b].insert(c, at);
        at
    }

    #[cfg(test)]
    pub fn covers(&mut self, s: &str) -> bool {
        s.chars().all(|c| self.find(c, false).is_some())
    }

    pub fn width(&mut self, s: &str, size: f32, bold: bool) -> f32 {
        s.chars()
            .map(|c| match self.find(c, bold) {
                Some(i) => self.loaded[bold as usize][i].advance(c).unwrap_or(0.0),
                None => 0.6,
            })
            .sum::<f32>()
            * size
    }

    /// Splits a line into stretches of one font.
    pub fn runs(&mut self, s: &str, bold: bool) -> Vec<(Font, String)> {
        let mut out: Vec<(usize, String)> = Vec::new();
        for c in s.chars() {
            let i = self.find(c, bold).unwrap_or(0);
            match out.last_mut() {
                Some((j, t)) if *j == i => t.push(c),
                _ => out.push((i, c.to_string())),
            }
        }
        out.into_iter().map(|(i, t)| (self.loaded[bold as usize][i].font.clone(), t)).collect()
    }
}
