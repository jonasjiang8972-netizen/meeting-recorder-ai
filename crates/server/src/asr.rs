//! Speech recognition back ends.
//!
//! * Local: sherpa-onnx. Silero VAD cuts speech into utterances; each one is
//!   routed by `mra_core::langpack::Router` to the engine of the pack that owns
//!   its language (SenseVoice core pack; Qwen3-ASR / Omnilingual packs in full
//!   mode, with Whisper language ID in front).
//! * Cloud: any OpenAI-compatible `/audio/transcriptions` endpoint with the
//!   user's own key (OpenAI, Groq, SiliconFlow, a self-hosted whisper server…).

use crate::audio::{split_at_quiet, wav_bytes, SR};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// One recognised utterance, before speaker assignment.
#[derive(Debug, Clone, PartialEq)]
pub struct Utterance {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub lang: String,
    pub engine: String,
}

/// (done, total) progress for the current track.
pub type AsrProgress<'a> = &'a (dyn Fn(usize, usize) + Send + Sync);

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CloudAsrConfig {
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub api_key: String,
    /// ISO-639-1 hint, empty = auto.
    #[serde(default)]
    pub language: String,
}

impl CloudAsrConfig {
    pub fn is_set(&self) -> bool {
        !self.base_url.is_empty() && !self.model.is_empty()
    }
}

/// Pieces sent per request. 10 min of 16 kHz 16-bit mono WAV is ~19 MB, below
/// the common 25 MB upload limit.
const CLOUD_PIECE_S: f32 = 600.0;

pub async fn transcribe_cloud(cfg: &CloudAsrConfig, samples: &[f32], progress: AsrProgress<'_>) -> Result<Vec<Utterance>> {
    if !cfg.is_set() {
        bail!("cloud ASR is not configured: set base URL, model and key in Settings");
    }
    let http = reqwest::Client::builder().timeout(Duration::from_secs(600)).build()?;
    let url = format!("{}/audio/transcriptions", cfg.base_url.trim_end_matches('/'));
    let pieces = split_at_quiet(samples, SR, CLOUD_PIECE_S);
    let mut out = Vec::new();
    for (i, (a, b)) in pieces.iter().enumerate() {
        let offset_ms = (*a as i64) * 1000 / SR as i64;
        let wav = wav_bytes(&samples[*a..*b], SR);
        let make_form = || -> Result<reqwest::multipart::Form> {
            let mut form = reqwest::multipart::Form::new()
                .part("file", reqwest::multipart::Part::bytes(wav.clone()).file_name("audio.wav").mime_str("audio/wav")?)
                .text("model", cfg.model.clone())
                .text("response_format", "verbose_json")
                .text("timestamp_granularities[]", "segment");
            if !cfg.language.is_empty() {
                form = form.text("language", cfg.language.clone());
            }
            Ok(form)
        };
        let mut last_err = None;
        let mut body = None;
        for attempt in 0..3 {
            let r = http.post(&url).bearer_auth(&cfg.api_key).multipart(make_form()?).send().await;
            match r {
                Ok(resp) if resp.status().is_success() => {
                    body = Some(resp.text().await?);
                    break;
                }
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    let t = resp.text().await.unwrap_or_default();
                    last_err = Some(anyhow::anyhow!("{}", mra_core::llm::explain_http_error(code, &t)));
                    if code != 429 && code < 500 {
                        break;
                    }
                }
                Err(e) => last_err = Some(anyhow::anyhow!("network error: {e}")),
            }
            tokio::time::sleep(Duration::from_secs(2u64 << attempt)).await;
        }
        let Some(body) = body else { return Err(last_err.unwrap_or_else(|| anyhow::anyhow!("cloud ASR failed"))) };
        let piece_ms = ((*b - *a) as i64) * 1000 / SR as i64;
        out.extend(parse_cloud_response(&body, offset_ms, piece_ms, &cfg.model)?);
        progress(i + 1, pieces.len());
    }
    Ok(out)
}

/// Parses `verbose_json` (segments with timestamps). Providers that return
/// only `{"text": ...}` get sentence splitting with proportional timestamps.
pub fn parse_cloud_response(body: &str, offset_ms: i64, piece_ms: i64, model: &str) -> Result<Vec<Utterance>> {
    #[derive(Deserialize)]
    struct Seg {
        start: f64,
        end: f64,
        text: String,
    }
    #[derive(Deserialize)]
    struct Resp {
        #[serde(default)]
        text: String,
        #[serde(default)]
        language: String,
        #[serde(default)]
        segments: Option<Vec<Seg>>,
    }
    let r: Resp = serde_json::from_str(body).map_err(|e| anyhow::anyhow!("unexpected ASR response: {e}"))?;
    let lang = mra_core::langpack::normalize_lang(&lang_code(&r.language));
    let engine = format!("cloud:{model}");
    if let Some(segs) = r.segments.filter(|s| !s.is_empty()) {
        return Ok(segs
            .into_iter()
            .filter(|s| !s.text.trim().is_empty())
            .map(|s| Utterance {
                start_ms: offset_ms + (s.start * 1000.0) as i64,
                end_ms: offset_ms + (s.end * 1000.0) as i64,
                text: s.text.trim().to_string(),
                lang: lang.clone(),
                engine: engine.clone(),
            })
            .collect());
    }
    let sentences = split_sentences(&r.text);
    let total: usize = sentences.iter().map(|s| s.chars().count()).sum::<usize>().max(1);
    let mut acc = 0usize;
    Ok(sentences
        .into_iter()
        .map(|s| {
            let n = s.chars().count();
            let st = offset_ms + piece_ms * acc as i64 / total as i64;
            acc += n;
            let en = offset_ms + piece_ms * acc as i64 / total as i64;
            Utterance { start_ms: st, end_ms: en, text: s, lang: lang.clone(), engine: engine.clone() }
        })
        .collect())
}

/// OpenAI returns language names ("chinese"); map the common ones to codes.
fn lang_code(l: &str) -> String {
    match l.to_lowercase().as_str() {
        "chinese" | "mandarin" => "zh",
        "english" => "en",
        "japanese" => "ja",
        "korean" => "ko",
        "cantonese" => "yue",
        "hindi" => "hi",
        "indonesian" => "id",
        "vietnamese" => "vi",
        "thai" => "th",
        "malay" => "ms",
        "tagalog" => "fil",
        other => return other.to_string(),
    }
    .to_string()
}

pub fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        cur.push(c);
        if matches!(c, '。' | '！' | '？' | '!' | '?' | '.' | '\n') && cur.trim().chars().count() > 1 {
            out.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// SenseVoice wraps tags like `<|zh|>`; keep only the code.
pub fn clean_lang_tag(s: &str) -> String {
    mra_core::langpack::normalize_lang(s)
}

#[cfg(feature = "local-asr")]
pub mod local {
    use super::*;
    use mra_core::langpack::{catalog, Catalog, EngineKind, Route, Router};
    use sherpa_onnx as so;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    pub struct LocalAsr {
        vad_model: String,
        threads: i32,
        catalog: Catalog,
        installed: Vec<String>,
        engines: HashMap<EngineKind, so::OfflineRecognizer>,
        lid: Option<so::SpokenLanguageIdentification>,
    }

    /// Pack ids whose model directory exists under `models_dir`.
    pub fn installed_packs(models_dir: &Path) -> Vec<String> {
        let c = catalog();
        c.packs.iter().filter(|p| models_dir.join(&p.dir).is_dir()).map(|p| p.id.clone()).collect()
    }

    fn path(dir: &Path, f: &str) -> Option<String> {
        Some(dir.join(f).to_string_lossy().into_owned())
    }

    impl LocalAsr {
        /// `allowed`: packs this profile may load (lite: core only).
        pub fn load(models_dir: &Path, threads: i32, allowed: &[&str]) -> Result<Self> {
            let c = catalog();
            let installed: Vec<String> =
                installed_packs(models_dir).into_iter().filter(|p| allowed.is_empty() || allowed.contains(&p.as_str())).collect();
            if !installed.iter().any(|p| p == "core") {
                bail!("core language pack missing in {}: run deploy/download-models.sh", models_dir.display());
            }
            let vad = models_dir.join("silero_vad.onnx");
            if !vad.is_file() {
                bail!("silero_vad.onnx missing in {}", models_dir.display());
            }
            let mut engines = HashMap::new();
            let mut lid = None;
            for id in &installed {
                let p = c.pack(id).unwrap();
                let dir: PathBuf = models_dir.join(&p.dir);
                let f = |k: &str| p.files.get(k).and_then(|v| path(&dir, v));
                let mut mc = so::OfflineModelConfig { num_threads: threads, ..Default::default() };
                match p.engine {
                    EngineKind::SenseVoice => {
                        mc.sense_voice = so::OfflineSenseVoiceModelConfig { model: f("model"), language: None, use_itn: true };
                        mc.tokens = f("tokens");
                    }
                    EngineKind::Qwen3Asr => {
                        mc.qwen3_asr = so::OfflineQwen3ASRModelConfig {
                            conv_frontend: f("conv_frontend"),
                            encoder: f("encoder"),
                            decoder: f("decoder"),
                            tokenizer: f("tokenizer"),
                            ..Default::default()
                        };
                    }
                    EngineKind::OmnilingualCtc => {
                        mc.omnilingual = so::OfflineOmnilingualAsrCtcModelConfig { model: f("model") };
                        mc.tokens = f("tokens");
                    }
                    EngineKind::WhisperLid => {
                        let cfg = so::SpokenLanguageIdentificationConfig {
                            whisper: so::SpokenLanguageIdentificationWhisperConfig {
                                encoder: f("encoder"),
                                decoder: f("decoder"),
                                tail_paddings: -1,
                            },
                            num_threads: threads,
                            debug: false,
                            provider: None,
                        };
                        lid = so::SpokenLanguageIdentification::create(&cfg);
                        continue;
                    }
                }
                let rc = so::OfflineRecognizerConfig { model_config: mc, ..Default::default() };
                let r = so::OfflineRecognizer::create(&rc)
                    .ok_or_else(|| anyhow::anyhow!("failed to load {} model from {}", p.id, dir.display()))?;
                engines.insert(p.engine, r);
            }
            Ok(Self { vad_model: vad.to_string_lossy().into_owned(), threads, catalog: c, installed, engines, lid })
        }

        pub fn installed(&self) -> &[String] {
            &self.installed
        }

        /// VAD → (language ID) → per-utterance engine.
        pub fn transcribe(&self, samples: &[f32], progress: AsrProgress<'_>) -> Result<Vec<Utterance>> {
            let vad_cfg = so::VadModelConfig {
                silero_vad: so::SileroVadModelConfig {
                    model: Some(self.vad_model.clone()),
                    threshold: 0.5,
                    min_silence_duration: 0.4,
                    min_speech_duration: 0.25,
                    window_size: 512,
                    max_speech_duration: 15.0,
                },
                sample_rate: SR as i32,
                num_threads: 1,
                ..Default::default()
            };
            let vad = so::VoiceActivityDetector::create(&vad_cfg, 60.0).ok_or_else(|| anyhow::anyhow!("failed to load VAD"))?;
            let router = Router::new(&self.catalog, self.installed.clone(), false);
            let use_lid = self.lid.is_some() && router.needs_lid(None);
            let total = samples.len().max(1);
            let mut out = Vec::new();
            let handle = |seg: so::SpeechSegment, out: &mut Vec<Utterance>| {
                let s = seg.samples();
                let start_ms = seg.start() * 1000 / SR as i64;
                let end_ms = start_ms + s.len() as i64 * 1000 / SR as i64;
                let mut engine = EngineKind::SenseVoice;
                if use_lid {
                    let lid = self.lid.as_ref().unwrap();
                    let st = lid.create_stream();
                    st.accept_waveform(SR as i32, s);
                    if let Some(r) = lid.compute(&st) {
                        if let Route::Local { engine: e, .. } = router.route(&r.lang) {
                            engine = e;
                        }
                    }
                }
                let rec = self.engines.get(&engine).or_else(|| self.engines.get(&EngineKind::SenseVoice)).unwrap();
                let st = rec.create_stream();
                st.accept_waveform(SR as i32, s);
                rec.decode(&st);
                if let Some(r) = st.get_result() {
                    let text = r.text.trim().to_string();
                    if !text.is_empty() {
                        out.push(Utterance {
                            start_ms,
                            end_ms,
                            text,
                            lang: clean_lang_tag(&r.lang),
                            engine: format!("{engine:?}").to_lowercase(),
                        });
                    }
                }
            };
            let win = 512;
            let mut i = 0;
            while i < samples.len() {
                let end = (i + win).min(samples.len());
                vad.accept_waveform(&samples[i..end]);
                while let Some(seg) = vad.front() {
                    vad.pop();
                    handle(seg, &mut out);
                }
                i = end;
                if i % (SR as usize * 30) < win {
                    progress(i, total);
                }
            }
            vad.flush();
            while let Some(seg) = vad.front() {
                vad.pop();
                handle(seg, &mut out);
            }
            progress(total, total);
            let _ = self.threads;
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbose_json() {
        let b = r#"{"text":"x","language":"chinese","segments":[{"start":0.0,"end":1.5,"text":" 你好 "},{"start":1.5,"end":2.0,"text":" "}]}"#;
        let u = parse_cloud_response(b, 60_000, 10_000, "whisper-1").unwrap();
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].start_ms, 60_000);
        assert_eq!(u[0].end_ms, 61_500);
        assert_eq!(u[0].text, "你好");
        assert_eq!(u[0].lang, "zh");
    }

    #[test]
    fn text_only_is_split() {
        let b = r#"{"text":"第一句。第二句话！"}"#;
        let u = parse_cloud_response(b, 0, 9_000, "m").unwrap();
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].text, "第一句。");
        assert_eq!(u[1].end_ms, 9_000);
    }

    #[test]
    fn tags() {
        assert_eq!(clean_lang_tag("<|ja|>"), "ja");
    }
}
