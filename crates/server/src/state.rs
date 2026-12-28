//! Shared server state, settings (BYOK keys) and the server's own tables.

use crate::asr::CloudAsrConfig;
use crate::config::{AsrMode, Config, Profile};
use anyhow::Result;
use mra_core::ai::{Recording, UsageSink};
use mra_core::db::Db;
use mra_core::llm::{region_presets, OpenAiCompatClient, ProviderConfig};
use mra_core::model::UiLang;
use mra_core::redact::{RedactOptions, Redacting};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Default, Serialize)]
pub struct JobProgress {
    pub stage: String,
    pub done: usize,
    pub total: usize,
    pub error: String,
}

pub struct AppState {
    pub cfg: Config,
    pub db: Arc<Mutex<Db>>,
    pub jobs: mpsc::UnboundedSender<String>,
    /// Seals webhook addresses, the mail password and voiceprints.
    pub secret_key: mra_core::sealed::Key,
    /// Held by memory-hungry work outside the job queue (PDF, voice
    /// enrolment), so a small server does one at a time.
    pub heavy: tokio::sync::Mutex<()>,
    pub progress: Mutex<HashMap<String, JobProgress>>,
    pub translating: Mutex<HashMap<String, crate::translate::TlProgress>>,
    pub ai_running: Mutex<HashMap<String, crate::ai::AiProgress>>,
    #[cfg(feature = "local-asr")]
    pub asr_cache: Mutex<Option<Arc<crate::asr::local::LocalAsr>>>,
    #[cfg(feature = "local-asr")]
    pub diar_cache: Mutex<Option<Arc<crate::diarize::Models>>>,
}

pub type Shared = Arc<AppState>;

/// Tables only the server has; the rest is shared with the desktop app.
const SERVER_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS web_sessions (
    token_hash TEXT PRIMARY KEY,
    created_at INTEGER NOT NULL
);
"#;

pub fn init_server_tables(db: &Db) -> Result<()> {
    mra_core::store::ensure_schema(db)?;
    db.conn.execute_batch(SERVER_SCHEMA)?;
    crate::insight::ensure_domain(db)
}

/// Server preferences set in the web UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Prefs {
    /// Keep a compressed copy of the audio after transcription (for playback
    /// and re-transcription). Off = only text is kept.
    #[serde(default = "yes")]
    pub keep_audio: bool,
    /// Opus bitrate for the kept copy. 24 kbps mono ≈ 11 MB per hour.
    #[serde(default = "default_kbps")]
    pub audio_kbps: u32,
    /// Delete audio this many days after the meeting; None = keep.
    #[serde(default)]
    pub audio_keep_days: Option<i64>,
    /// Hide phone numbers, addresses, amounts and `redact_words` from the AI
    /// provider (PRD 5.15 W7).
    #[serde(default = "yes")]
    pub redact: bool,
    #[serde(default)]
    pub redact_words: Vec<String>,
    /// Offer to learn glossary terms from transcript edits.
    #[serde(default = "yes")]
    pub glossary_learn: bool,
}

fn yes() -> bool {
    true
}
fn default_kbps() -> u32 {
    24
}

impl Default for Prefs {
    fn default() -> Self {
        Self { keep_audio: true, audio_kbps: 24, audio_keep_days: None, redact: true, redact_words: vec![], glossary_learn: true }
    }
}

/// LLM (BYOK) settings. The key stays on this server and is only sent to the
/// provider the user chose.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LlmSettings {
    #[serde(default)]
    pub provider_id: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub refine_model: String,
    #[serde(default)]
    pub summary_model: String,
    #[serde(default)]
    pub api_key: String,
}

impl LlmSettings {
    pub fn is_set(&self) -> bool {
        !self.base_url.is_empty() && !self.api_key.is_empty() && !self.summary_model.is_empty()
    }
}

fn env_nonempty(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty())
}

impl AppState {
    pub fn ui_lang(&self) -> UiLang {
        match self.cfg.ui_lang.as_str() {
            "ja" => UiLang::Ja,
            "en" => UiLang::En,
            _ => UiLang::Zh,
        }
    }

    /// Stored settings, with environment variables taking precedence.
    pub fn llm_settings(&self) -> LlmSettings {
        let mut s: LlmSettings = self
            .db
            .lock()
            .unwrap()
            .get_setting("web:llm")
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        if let Some(v) = env_nonempty("MRA_LLM_BASE_URL") {
            s.base_url = v;
        }
        if let Some(v) = env_nonempty("MRA_LLM_API_KEY") {
            s.api_key = v;
        }
        if let Some(v) = env_nonempty("MRA_LLM_REFINE_MODEL") {
            s.refine_model = v;
        }
        if let Some(v) = env_nonempty("MRA_LLM_SUMMARY_MODEL") {
            s.summary_model = v;
        }
        if s.refine_model.is_empty() {
            s.refine_model = s.summary_model.clone();
        }
        s
    }

    pub fn prefs(&self) -> Prefs {
        self.db
            .lock()
            .unwrap()
            .get_setting("web:prefs")
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    pub fn is_busy(&self, id: &str) -> bool {
        self.progress.lock().unwrap().contains_key(id)
            || self.translating.lock().unwrap().get(id).is_some_and(|p| p.running)
            || self.ai_running.lock().unwrap().get(id).is_some_and(|p| p.running)
    }

    pub fn cloud_asr_settings(&self) -> CloudAsrConfig {
        let mut s: CloudAsrConfig = self
            .db
            .lock()
            .unwrap()
            .get_setting("web:cloud_asr")
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        if let Some(v) = env_nonempty("MRA_CLOUD_ASR_BASE_URL") {
            s.base_url = v;
        }
        if let Some(v) = env_nonempty("MRA_CLOUD_ASR_MODEL") {
            s.model = v;
        }
        if let Some(v) = env_nonempty("MRA_CLOUD_ASR_API_KEY") {
            s.api_key = v;
        }
        s
    }

    pub fn llm_client(&self) -> Result<Option<OpenAiCompatClient>> {
        let s = self.llm_settings();
        if !s.is_set() {
            return Ok(None);
        }
        Ok(Some(OpenAiCompatClient::new(provider_config(&self.cfg.region, &s), s.api_key)?))
    }

    /// The LLM client with every call recorded in the usage ledger
    /// (PRD 5.9 U2) and sensitive text hidden from the provider. `feature` "pipeline" splits refine and AI calls.
    pub fn llm_recording(&self, feature: &'static str, meeting_id: Option<&str>) -> Result<Option<Recording<Redacting<OpenAiCompatClient>>>> {
        let Some(c) = self.llm_client()? else { return Ok(None) };
        let p = self.prefs();
        let redact = p.redact.then(|| RedactOptions::all(p.redact_words));
        let db = self.db.clone();
        let presets = c.cfg.caps.prices.clone();
        let provider = c.cfg.name.clone();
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
        Ok(Some(Recording { inner: Redacting::new(c, redact), sink }))
    }

    pub fn set_progress(&self, id: &str, stage: &str, done: usize, total: usize) {
        let mut p = self.progress.lock().unwrap();
        let e = p.entry(id.to_string()).or_default();
        e.stage = stage.to_string();
        e.done = done;
        e.total = total;
    }

    pub fn profile_name(&self) -> &'static str {
        match self.cfg.profile {
            Profile::Lite => "lite",
            Profile::Full => "full",
        }
    }

    pub fn asr_name(&self) -> &'static str {
        match self.cfg.asr {
            AsrMode::Local => "local",
            AsrMode::Cloud => "cloud",
        }
    }
}

/// Starts from the matching preset (caps such as concurrency, prices and
/// thinking switches) and applies the user's URL and models.
pub fn provider_config(region: &str, s: &LlmSettings) -> ProviderConfig {
    let presets = region_presets(region);
    let mut p = presets
        .iter()
        .find(|p| p.id == s.provider_id)
        .or_else(|| presets.iter().find(|p| p.base_url.trim_end_matches('/') == s.base_url.trim_end_matches('/')))
        .or_else(|| presets.iter().find(|p| p.id == "openai_compat"))
        .cloned()
        .unwrap();
    p.base_url = s.base_url.clone();
    p.refine_model = s.refine_model.clone();
    p.summary_model = s.summary_model.clone();
    p
}

pub fn mask_key(k: &str) -> String {
    if k.is_empty() {
        return String::new();
    }
    let tail: String = k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("••••{tail}")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A server state on an in-memory database and a scratch data directory.
    pub fn state() -> Shared {
        let db = Db::open_in_memory().unwrap();
        init_server_tables(&db).unwrap();
        let mut cfg = Config::from_env();
        cfg.password = String::new();
        cfg.data_dir = std::env::temp_dir().join(format!("mra-test-{}", uuid::Uuid::new_v4().simple()));
        cfg.models_dir = cfg.data_dir.join("models");
        Arc::new(AppState {
            cfg,
            db: Arc::new(Mutex::new(db)),
            jobs: mpsc::unbounded_channel().0,
            secret_key: mra_core::sealed::new_key(),
            heavy: tokio::sync::Mutex::new(()),
            progress: Default::default(),
            translating: Default::default(),
            ai_running: Default::default(),
            #[cfg(feature = "local-asr")]
            asr_cache: Default::default(),
            #[cfg(feature = "local-asr")]
            diar_cache: Default::default(),
        })
    }

    #[test]
    fn masks() {
        assert_eq!(mask_key(""), "");
        assert_eq!(mask_key("sk-abcdef1234"), "••••1234");
    }

    #[test]
    fn provider_from_preset() {
        let s = LlmSettings {
            provider_id: "deepseek".into(),
            base_url: "https://api.deepseek.com".into(),
            refine_model: "a".into(),
            summary_model: "b".into(),
            api_key: "k".into(),
        };
        let p = provider_config("cn", &s);
        assert_eq!(p.id, "deepseek");
        assert_eq!(p.summary_model, "b");
        assert!(!p.caps.no_thinking_params.is_null());
    }
}
