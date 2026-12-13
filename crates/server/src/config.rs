//! Server configuration, read from environment variables (see deploy/.env.example).

use std::path::PathBuf;

/// Hardware profile. `lite` targets a 1 vCPU / 2 GB VPS: one job at a time,
/// one inference thread, models loaded per job and freed afterwards, only the
/// core language pack. `full` keeps models resident and uses every core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Lite,
    Full,
}

/// Where speech recognition runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsrMode {
    /// sherpa-onnx on this server (SenseVoice core pack, plus language packs in full mode).
    Local,
    /// OpenAI-compatible `/audio/transcriptions` endpoint with the user's own key (BYOK).
    Cloud,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    /// Login password. Empty disables auth (only for a server bound to localhost).
    pub password: String,
    pub profile: Profile,
    pub asr: AsrMode,
    pub threads: i32,
    /// Keep speech models loaded between meetings (PRD 6.1 P1). On by default.
    pub keep_models: bool,
    pub diarization: bool,
    /// pyannote sliding-window shift (fraction of the 10 s window). Larger is
    /// faster and slightly coarser at speaker turns.
    pub diarization_shift: f32,
    pub max_upload_mb: usize,
    /// Longest accepted recording; protects a small VPS from a 10-hour upload.
    pub max_minutes: u32,
    /// UI / prompt language default: zh, ja, en.
    pub ui_lang: String,
    pub region: String,
}

fn env(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| d.to_string())
}

impl Config {
    pub fn from_env() -> Self {
        let profile = match env("MRA_PROFILE", "lite").as_str() {
            "full" => Profile::Full,
            _ => Profile::Lite,
        };
        let asr = match env("MRA_ASR", "local").as_str() {
            "cloud" => AsrMode::Cloud,
            _ => AsrMode::Local,
        };
        // Threads follow the CPU quota (cgroup), not the host's CPU count:
        // more threads than the quota only get throttled (PRD 6.1 P2).
        let cores = crate::sysinfo::usable_cores() as i32;
        let default_threads = match profile {
            Profile::Lite => cores.clamp(1, 4),
            Profile::Full => cores.clamp(1, 8),
        };
        let default_max_min = match profile {
            Profile::Lite => "120",
            Profile::Full => "480",
        };
        Self {
            bind: env("MRA_BIND", "0.0.0.0:8080"),
            data_dir: PathBuf::from(env("MRA_DATA_DIR", "./data")),
            models_dir: PathBuf::from(env("MRA_MODELS_DIR", "./models")),
            password: env("MRA_PASSWORD", ""),
            profile,
            asr,
            threads: env("MRA_THREADS", &default_threads.to_string()).parse().unwrap_or(default_threads),
            keep_models: env("MRA_KEEP_MODELS", "on") != "off",
            diarization: env("MRA_DIARIZATION", "on") != "off",
            diarization_shift: env(
                "MRA_DIARIZATION_SHIFT",
                match profile {
                    Profile::Lite => "0.5",
                    Profile::Full => "0.2",
                },
            )
            .parse::<f32>()
            .unwrap_or(0.5)
            .clamp(0.05, 1.0),
            max_upload_mb: env("MRA_MAX_UPLOAD_MB", "500").parse().unwrap_or(500),
            max_minutes: env("MRA_MAX_MINUTES", default_max_min).parse().unwrap_or(180),
            ui_lang: env("MRA_UI_LANG", "zh"),
            region: env("MRA_REGION", "cn"),
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("meetings.sqlite")
    }

    pub fn audio_dir(&self) -> PathBuf {
        self.data_dir.join("audio")
    }
}
