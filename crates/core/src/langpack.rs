//! Language packs and per-segment engine routing (product PRD 5.6,
//! architecture PRD 4.3.1). Every segment is language-identified first and
//! then handed to the engine of the pack that owns that language. One meeting
//! may mix several engines.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const CATALOG_JSON: &str = include_str!("../../../resources/langpacks.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub version: u32,
    pub base_url: String,
    #[serde(default)]
    pub mirror_cn: String,
    #[serde(default)]
    pub common: Vec<CommonFile>,
    pub packs: Vec<Pack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommonFile {
    pub id: String,
    pub file: String,
    #[serde(default)]
    pub archive: bool,
    pub size_mb: u32,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    SenseVoice,
    WhisperLid,
    Qwen3Asr,
    OmnilingualCtc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: HashMap<String, String>,
    pub engine: EngineKind,
    pub archive: String,
    pub dir: String,
    pub files: HashMap<String, String>,
    pub size_mb: u32,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub required: bool,
    /// Packs that automatically pull this one in (language ID).
    #[serde(default)]
    pub auto_with: Vec<String>,
    #[serde(default)]
    pub streaming: bool,
    pub languages: Vec<Language>,
    #[serde(default)]
    pub pop_total_m: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Language {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub pop_m: u32,
    /// "verified" (passed the <=15% error gate) or "experimental".
    pub status: String,
}

pub fn catalog() -> Catalog {
    serde_json::from_str(CATALOG_JSON).expect("bundled langpacks.json is valid")
}

impl Catalog {
    pub fn pack(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.id == id)
    }

    pub fn pack_for_engine(&self, e: EngineKind) -> Option<&Pack> {
        self.packs.iter().find(|p| p.engine == e)
    }

    /// Packs a download of `id` implies (e.g. language ID with extension packs).
    pub fn with_dependencies(&self, id: &str) -> Vec<String> {
        let mut v = vec![id.to_string()];
        for p in &self.packs {
            if p.auto_with.iter().any(|a| a == id) {
                v.push(p.id.clone());
            }
        }
        v
    }

    pub fn url(&self, file: &str, prefer_cn_mirror: bool) -> String {
        let base = if prefer_cn_mirror && !self.mirror_cn.is_empty() { &self.mirror_cn } else { &self.base_url };
        format!("{}/{}", base.trim_end_matches('/'), file)
    }
}

/// Normalises codes produced by language ID (Whisper / SenseVoice tags) to
/// the catalogue's codes.
pub fn normalize_lang(code: &str) -> String {
    let c = code.trim().trim_matches(|ch| ch == '<' || ch == '>' || ch == '|').to_lowercase();
    match c.as_str() {
        "tl" | "tagalog" => "fil".into(),
        "zh-cn" | "zh-tw" | "cmn" | "chinese" => "zh".into(),
        "jw" | "jv" => "jv".into(),
        "prs" => "fa".into(),
        "nospeech" | "" => "".into(),
        other => other.to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Route {
    /// Run this pack's local engine.
    Local { pack: String, engine: EngineKind, experimental: bool },
    /// No installed pack covers the language; user configured cloud ASR.
    Cloud { lang: String },
    /// Nothing better available: core pack best effort, UI suggests a pack.
    Fallback { lang: String, suggest_pack: Option<String> },
}

pub struct Router<'a> {
    catalog: &'a Catalog,
    installed: Vec<String>,
    cloud_asr: bool,
}

impl<'a> Router<'a> {
    pub fn new(catalog: &'a Catalog, installed: Vec<String>, cloud_asr: bool) -> Self {
        Self { catalog, installed, cloud_asr }
    }

    fn installed(&self, id: &str) -> bool {
        self.installed.iter().any(|i| i == id)
    }

    /// Whether segments must go through Whisper language ID before ASR.
    /// Only needed when an extension pack is installed and no language is locked.
    pub fn needs_lid(&self, locked: Option<&str>) -> bool {
        locked.is_none() && self.installed("lid") && (self.installed("asia") || self.installed("south_asia"))
    }

    pub fn route(&self, lang: &str) -> Route {
        let lang = normalize_lang(lang);
        // Order matters: the lightest, best engine for a language wins.
        for id in ["core", "asia", "south_asia"] {
            let Some(p) = self.catalog.pack(id) else { continue };
            if let Some(l) = p.languages.iter().find(|l| l.code == lang) {
                if self.installed(id) {
                    return Route::Local { pack: id.into(), engine: p.engine, experimental: l.status != "verified" };
                }
            }
        }
        // Omnilingual covers 1600+ languages, including the Asia pack's ones.
        if self.installed("south_asia") && !lang.is_empty() {
            let p = self.catalog.pack("south_asia").unwrap();
            return Route::Local { pack: p.id.clone(), engine: p.engine, experimental: true };
        }
        if self.cloud_asr && !lang.is_empty() {
            return Route::Cloud { lang };
        }
        let suggest = ["asia", "south_asia"]
            .into_iter()
            .find(|id| self.catalog.pack(id).map(|p| p.languages.iter().any(|l| l.code == lang)).unwrap_or(false))
            .map(String::from);
        Route::Fallback { lang, suggest_pack: suggest }
    }
}

/// APAC coverage as defined in product PRD 5.6: share of population whose
/// usual meeting language is supported *and* verified. Returns
/// (verified_share, supported_share) in [0,1].
pub fn coverage(catalog: &Catalog, installed: &[String], total_pop_m: f64) -> (f64, f64) {
    let mut verified = 0.0;
    let mut supported = 0.0;
    for p in &catalog.packs {
        if !installed.contains(&p.id) || p.languages.is_empty() {
            continue;
        }
        let per_lang_known: u32 = p.languages.iter().map(|l| l.pop_m).sum();
        for l in &p.languages {
            // Packs whose per-language split is not in the catalogue spread the
            // pack total evenly; good enough for a progress indicator.
            let pop = if per_lang_known > 0 { l.pop_m as f64 } else { p.pop_total_m as f64 / p.languages.len() as f64 };
            supported += pop;
            if l.status == "verified" {
                verified += pop;
            }
        }
    }
    ((verified / total_pop_m).min(1.0), (supported / total_pop_m).min(1.0))
}

pub const APAC_POP_M: f64 = 4320.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_parses() {
        let c = catalog();
        assert!(c.pack("core").unwrap().required);
        assert_eq!(c.pack("asia").unwrap().engine, EngineKind::Qwen3Asr);
        assert_eq!(c.with_dependencies("asia"), vec!["asia".to_string(), "lid".to_string()]);
    }

    #[test]
    fn routing() {
        let c = catalog();
        let r = Router::new(&c, vec!["core".into()], false);
        assert!(matches!(r.route("ja"), Route::Local { ref pack, .. } if pack == "core"));
        assert_eq!(r.route("hi"), Route::Fallback { lang: "hi".into(), suggest_pack: Some("asia".into()) });
        assert!(!r.needs_lid(None));

        let r = Router::new(&c, vec!["core".into(), "lid".into(), "asia".into()], true);
        assert!(r.needs_lid(None));
        assert!(!r.needs_lid(Some("zh")));
        assert!(matches!(r.route("tl"), Route::Local { ref pack, experimental: true, .. } if pack == "asia"));
        assert_eq!(r.route("ta"), Route::Cloud { lang: "ta".into() });

        let r = Router::new(&c, vec!["core".into(), "lid".into(), "south_asia".into()], false);
        assert!(matches!(r.route("ta"), Route::Local { ref pack, .. } if pack == "south_asia"));
        // Asia-pack language falls back to Omnilingual when only South Asia is installed.
        assert!(matches!(r.route("vi"), Route::Local { ref pack, .. } if pack == "south_asia"));
    }

    #[test]
    fn coverage_grows_with_packs() {
        let c = catalog();
        let (v1, s1) = coverage(&c, &["core".into()], APAC_POP_M);
        let (_, s3) = coverage(&c, &["core".into(), "asia".into(), "south_asia".into()], APAC_POP_M);
        assert!((v1 - 0.389).abs() < 0.01, "core verified {v1}");
        assert!((s1 - 0.389).abs() < 0.01);
        assert!(s3 > 0.9, "all packs supported {s3}");
    }
}
