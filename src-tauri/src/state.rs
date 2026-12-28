use mra_asr::AsrHub;
use crate::recorder::Recorder;
use anyhow::Result;
use mra_core::db::Db;
use mra_core::dict::{Glossary, Term};
use mra_core::langpack;
use mra_core::ai::{Recording, UsageSink};
use mra_core::llm::{LlmClient, OpenAiCompatClient, ProviderConfig};
use mra_core::redact::{RedactOptions, Redacting};
use mra_core::model::UiLang;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct AppState {
    /// Not re-entrant: never call `setting`, `ui_lang`, `summary_model`,
    /// `has_llm` or any other method that locks `db` while holding this guard.
    /// Read those values first, and keep the guard short (no file I/O).
    pub db: Arc<Mutex<Db>>,
    pub data_dir: PathBuf,
    pub meetings_dir: PathBuf,
    pub hub: Arc<AsrHub>,
    pub recorder: Mutex<Option<Recorder>>,
    /// Running audio self-check. Lock it before `recorder`, never after.
    pub check: Mutex<Option<crate::selfcheck::Check>>,
    /// Meetings whose post-processing is running (avoid double runs).
    pub processing: Mutex<std::collections::HashSet<String>>,
    /// Running or failed AI runs, by meeting id or cross-summary key.
    pub ai_running: Mutex<std::collections::HashMap<String, Progress>>,
    /// Running or failed translations, by meeting id.
    pub translating: Mutex<std::collections::HashMap<String, Progress>>,
    pub local_ai: crate::local_ai::Control,
}

/// Progress of a background job shown in the UI.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Progress {
    /// What runs (AI sections, or the target language).
    pub what: Vec<String>,
    pub done: usize,
    pub total: usize,
    pub running: bool,
    pub error: String,
}

#[derive(Deserialize)]
struct DomainsFile {
    domains: Vec<DomainSeed>,
}
#[derive(Deserialize)]
struct DomainSeed {
    id: String,
    name_zh: String,
    name_ja: String,
    terms: Vec<TermSeed>,
}
#[derive(Deserialize)]
struct TermSeed {
    term: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    source_url: String,
}

pub const DOMAINS_JSON: &str = include_str!("../../resources/domains.json");
pub const TEMPLATES_JSON: &str = include_str!("../../resources/templates.json");

impl AppState {
    pub fn init(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let meetings_dir = data_dir.join("meetings");
        std::fs::create_dir_all(&meetings_dir)?;
        let mut db = Db::open(&data_dir.join("meetings.db"))?;
        mra_core::store::ensure_schema(&db)?;
        seed_builtin(&mut db)?;
        let hub = Arc::new(AsrHub::new(data_dir.join("models"), langpack::catalog()));
        Ok(Self {
            db: Arc::new(Mutex::new(db)),
            data_dir,
            meetings_dir,
            hub,
            recorder: Mutex::new(None),
            check: Mutex::new(None),
            processing: Mutex::new(Default::default()),
            ai_running: Mutex::new(Default::default()),
            translating: Mutex::new(Default::default()),
            local_ai: Default::default(),
        })
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.db.lock().unwrap().get_setting(key).ok().flatten()
    }

    pub fn ui_lang(&self) -> UiLang {
        match self.setting("ui_lang").as_deref() {
            Some("ja") => UiLang::Ja,
            Some("en") => UiLang::En,
            _ => UiLang::Zh,
        }
    }

    pub fn glossary(&self, domain_id: Option<&str>) -> Option<Glossary> {
        let id = domain_id?;
        let terms: Vec<Term> = self.db.lock().unwrap().terms(id).ok()?;
        (!terms.is_empty()).then(|| Glossary::new(terms))
    }

    /// The active cloud provider and its key, if configured.
    pub fn active_provider(&self) -> Option<(ProviderConfig, String)> {
        let active = self.setting("provider_active")?;
        let (cfg, keyref) = self.db.lock().unwrap().providers().ok()?.into_iter().find(|(p, _)| p.id == active)?;
        let key = crate::keychain::get(&keyref).ok()??;
        Some((cfg, key))
    }

    /// Whether an AI provider with a key is configured.
    pub fn has_llm(&self) -> bool {
        self.active_provider().is_some()
    }

    /// The model used for minutes, AI processing, translation and Q&A.
    pub fn summary_model(&self) -> String {
        self.active_provider().map(|p| p.0.summary_model).unwrap_or_default()
    }

    /// Preset prices of the active provider (model -> USD per 1M in/out).
    pub fn price_presets(&self) -> std::collections::HashMap<String, (f64, f64)> {
        self.active_provider().map(|p| p.0.caps.prices).unwrap_or_default()
    }

    /// What to hide from AI providers; None when the person turned it off.
    pub fn redact_options(&self) -> Option<RedactOptions> {
        if self.setting("redact_enabled").as_deref() == Some("0") {
            return None;
        }
        let custom = self.setting("redact_custom").unwrap_or_default();
        Some(RedactOptions::all(custom.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()))
    }

    /// The active cloud provider with its key, if configured.
    pub fn llm_client(&self) -> Option<(Arc<dyn LlmClient>, String, String)> {
        let (cfg, key) = self.active_provider()?;
        let (rm, sm) = (cfg.refine_model.clone(), cfg.summary_model.clone());
        let c = OpenAiCompatClient::new(cfg, key).ok()?;
        Some((Arc::new(c), rm, sm))
    }

    /// The active provider's client, recording every call in the usage
    /// ledger (PRD 5.9 U2) and hiding sensitive text (PRD 5.15 W7), under `feature` ("pipeline" splits refine/generate).
    pub fn llm_recording(&self, feature: &'static str, meeting_id: Option<&str>) -> Option<Recording<Redacting<OpenAiCompatClient>>> {
        let (cfg, key) = self.active_provider()?;
        let presets = cfg.caps.prices.clone();
        let provider = cfg.name.clone();
        let c = OpenAiCompatClient::new(cfg, key).ok()?;
        let db = self.db.clone();
        let mid = meeting_id.map(str::to_string);
        let sink: UsageSink = Arc::new(move |req, u, ms| {
            let f = match feature {
                "pipeline" if req.system == mra_core::refine::system_prompt() => "refine",
                "pipeline" => mra_core::ai::FEATURE_GENERATE,
                f => f,
            };
            let db = db.lock().unwrap();
            let price = mra_core::ai::price_for(&db, &req.model, &presets).ok().flatten();
            let rec = mra_core::ai::usage_record(mid.as_deref(), f, &provider, req, u, ms, price.as_ref());
            if let Err(e) = mra_core::ai::record_usage(&db, &rec) {
                tracing::warn!("usage ledger: {e:#}");
            }
        });
        Some(Recording { inner: Redacting::new(c, self.redact_options()), sink })
    }

    /// True while a meeting is being processed, translated or AI-run.
    pub fn is_busy(&self, id: &str) -> bool {
        self.processing.lock().unwrap().contains(id)
            || self.translating.lock().unwrap().get(id).is_some_and(|p| p.running)
            || self.ai_running.lock().unwrap().get(id).is_some_and(|p| p.running)
    }
}

fn seed_builtin(db: &mut Db) -> Result<()> {
    let f: DomainsFile = serde_json::from_str(DOMAINS_JSON)?;
    let seeded = db.get_setting("builtin_domains_seeded")?.is_some();
    for d in f.domains {
        db.upsert_domain(&d.id, &d.name_zh, &d.name_ja, true)?;
        if seeded {
            continue;
        }
        let terms: Vec<Term> = d
            .terms
            .into_iter()
            .enumerate()
            .map(|(i, t)| Term {
                id: format!("builtin:{}:{i}", d.id),
                domain_id: d.id.clone(),
                term: t.term,
                aliases: t.aliases,
                lang: t.lang,
                weight: 1.0,
                note: String::new(),
                source: "builtin".into(),
                source_url: t.source_url,
            })
            .collect();
        db.insert_terms(&terms)?;
    }
    db.set_setting("builtin_domains_seeded", "1")?;
    Ok(())
}
