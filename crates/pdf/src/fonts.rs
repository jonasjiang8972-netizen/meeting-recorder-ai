//! Font choice: a short list of system fonts per language, then any installed
//! font that has the character.

use anyhow::{anyhow, ensure, Result};
use fontdb::{Database, Family, Query, Source, Weight, ID};
use krilla::text::Font;
use mra_core::model::UiLang;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// Starts the error when the computer lacks a needed font.
pub const NO_FONT: &str = "no_font";

/// macOS, Windows and Linux names, best first.
const ZH: &[&str] = &["Hiragino Sans GB", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", "Heiti SC", "STHeiti", "SimSun"];
const JA: &[&str] = &["Hiragino Sans", "Hiragino Kaku Gothic ProN", "Yu Gothic", "Meiryo", "Noto Sans CJK JP", "MS Gothic"];
const KO: &[&str] = &["Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans CJK KR"];
const LATIN: &[&str] = &["Helvetica Neue", "Arial", "Segoe UI", "Liberation Sans", "DejaVu Sans"];

/// A font file in memory, shared by all its faces and by the PDF writer.
type Bytes = Arc<Vec<u8>>;

struct Loaded {
    font: Font,
    data: Bytes,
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
    /// Preferred fonts, best first; loaded only when a character needs them,
    /// because one CJK file is about 20 MB.
    chain: Vec<&'static str>,
    /// Regular and bold: the fonts in use, in chain order.
    loaded: [Vec<Loaded>; 2],
    /// How far down the chain each weight has been loaded.
    tried: [usize; 2],
    files: HashMap<PathBuf, Bytes>,
    /// Characters no preferred font has: position in `loaded`, None = nowhere.
    other: [HashMap<char, Option<usize>>; 2],
}

/// The bytes of a face's file, read once however many faces it holds.
fn bytes(db: &Database, files: &mut HashMap<PathBuf, Bytes>, id: ID) -> Option<(Bytes, u32)> {
    let face = db.face(id)?;
    let path = match &face.source {
        Source::File(p) | Source::SharedFile(p, _) => p.clone(),
        Source::Binary(d) => return Some((Arc::new(d.as_ref().as_ref().to_vec()), face.index)),
    };
    let data = match files.get(&path) {
        Some(b) => b.clone(),
        None => {
            let b = Arc::new(std::fs::read(&path).ok()?);
            files.insert(path, b.clone());
            b
        }
    };
    Some((data, face.index))
}

fn load(db: &Database, files: &mut HashMap<PathBuf, Bytes>, id: ID) -> Option<Loaded> {
    // Fonts without outlines (colour emoji, Apple's newest format) cannot be embedded.
    let usable = db.with_face_data(id, |d, i| {
        let f = ttf_parser::RawFace::parse(d, i).ok()?;
        let has = |t: &[u8; 4]| f.table(ttf_parser::Tag::from_bytes(t)).is_some();
        ((has(b"glyf") || has(b"CFF ")) && !has(b"sbix") && !has(b"CBDT") && !has(b"hvgl")).then_some(())
    });
    usable??;
    let (data, index) = bytes(db, files, id)?;
    let font = Font::new(data.clone().into(), index)?;
    Some(Loaded { font, data, index, advance: HashMap::new() })
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}

impl Fonts {
    /// `texts` decides between Chinese and Japanese letter shapes.
    pub fn system<'a>(ui: UiLang, texts: impl Iterator<Item = &'a str>) -> Result<Self> {
        let mut db = Database::new();
        db.load_system_fonts();
        Self::new(db, ui, texts)
    }

    fn new<'a>(db: Database, ui: UiLang, texts: impl Iterator<Item = &'a str>) -> Result<Self> {
        let (mut kana, mut han) = (0usize, 0usize);
        let mut seen: HashSet<char> = HashSet::new();
        for c in texts.flat_map(str::chars) {
            match c {
                '\u{3040}'..='\u{30ff}' => kana += 1,
                '\u{4e00}'..='\u{9fff}' => han += 1,
                _ => {}
            }
            if is_cjk(c) {
                seen.insert(c);
            }
        }
        let ja = kana * 2 > han || (ui == UiLang::Ja && kana > 0);
        let chain: Vec<&str> = match (ui, ja) {
            (UiLang::En, true) => [LATIN, JA, ZH, KO].concat(),
            (UiLang::En, false) => [LATIN, ZH, JA, KO].concat(),
            (_, true) => [JA, ZH, KO, LATIN].concat(),
            (_, false) => [ZH, JA, KO, LATIN].concat(),
        };
        let mut f = Self { db, chain, loaded: Default::default(), tried: [0, 0], files: HashMap::new(), other: Default::default() };
        for b in 0..2 {
            if !f.load_next(b) {
                let any = f.db.faces().map(|x| x.id).collect::<Vec<_>>().into_iter().find_map(|id| load(&f.db, &mut f.files, id));
                f.loaded[b].push(any.ok_or_else(|| anyhow!("{NO_FONT}: no usable font on this computer"))?);
            }
        }
        // A page of empty boxes helps nobody: say what is missing instead.
        let missing = seen.iter().filter(|c| f.find(**c, false).is_none()).count();
        ensure!(missing * 2 <= seen.len() || seen.is_empty(), "{NO_FONT}: no Chinese, Japanese or Korean font is installed");
        Ok(f)
    }

    /// Loads the next installed font of the chain; false when there is none.
    fn load_next(&mut self, b: usize) -> bool {
        let weight = if b == 1 { Weight::BOLD } else { Weight::NORMAL };
        while let Some(n) = self.chain.get(self.tried[b]) {
            self.tried[b] += 1;
            let id = self.db.query(&Query { families: &[Family::Name(n)], weight, ..Default::default() });
            if let Some(l) = id.and_then(|id| load(&self.db, &mut self.files, id)) {
                self.loaded[b].push(l);
                return true;
            }
        }
        false
    }

    /// Position of the font for `c` in `loaded`; None when nothing has it.
    fn find(&mut self, c: char, bold: bool) -> Option<usize> {
        let b = bold as usize;
        if let Some(i) = self.loaded[b].iter_mut().position(|l| l.advance(c).is_some()) {
            return Some(i);
        }
        if let Some(i) = self.other[b].get(&c) {
            return *i;
        }
        // Ask the font files on disk before loading one that lacks it too.
        let has = |db: &Database, id: ID| {
            db.with_face_data(id, |d, i| ttf_parser::Face::parse(d, i).is_ok_and(|f| f.glyph_index(c).is_some())) == Some(true)
        };
        let weight = if bold { Weight::BOLD } else { Weight::NORMAL };
        let preferred = self.chain[self.tried[b]..]
            .iter()
            .filter_map(|n| self.db.query(&Query { families: &[Family::Name(n)], weight, ..Default::default() }))
            .find(|id| has(&self.db, *id));
        // Another script (Thai, Hindi, ...): any installed font that has it.
        let id = preferred.or_else(|| self.db.faces().map(|f| f.id).find(|id| has(&self.db, *id)));
        let at = id.and_then(|id| load(&self.db, &mut self.files, id)).map(|l| {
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
