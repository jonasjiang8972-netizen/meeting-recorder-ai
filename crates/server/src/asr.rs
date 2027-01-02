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


#[cfg(feature = "local-asr")]
pub mod local {
    //! Thin wrapper over the shared `mra-asr` hub (same engines and routing as
    //! the desktop app). Audio is cut into ~10 min slices at quiet points first,
    //! so VAD copies never hold more than one slice in memory.
    use super::*;
    use mra_asr::{vad_segments, AsrHub};
    use std::path::Path;

    pub struct LocalAsr {
        hub: AsrHub,
    }

    pub fn installed_packs(models_dir: &Path) -> Vec<String> {
        AsrHub::new(models_dir.to_path_buf(), mra_core::langpack::catalog()).installed_packs()
    }

    impl LocalAsr {
        pub fn load(models_dir: &Path, threads: i32) -> Result<Self> {
            let hub = AsrHub::new(models_dir.to_path_buf(), mra_core::langpack::catalog()).with_threads(threads);
            if !hub.ready() {
                bail!("core language pack or silero_vad.onnx missing in {}: run deploy/download-models.sh", models_dir.display());
            }
            Ok(Self { hub })
        }

        /// Loads the recognizer now (it is otherwise loaded on first use).
        pub fn warm_up(&self) {
            let _ = self.hub.transcribe(&vec![0.0f32; 16_000], None);
        }

        /// One short speech segment (live captions): text and language.
        pub fn recognize(&self, samples: &[f32]) -> Result<(String, String)> {
            let r = self.hub.transcribe(samples, None)?;
            Ok((r.text.trim().to_string(), r.lang))
        }

        pub fn installed(&self) -> Vec<String> {
            self.hub.installed_packs()
        }

        pub fn transcribe(&self, samples: &[f32], progress: AsrProgress<'_>) -> Result<Vec<Utterance>> {
            let slices = split_at_quiet(samples, SR, 600.0);
            let total = samples.len().max(1);
            let mut out = Vec::new();
            for (a, b) in slices {
                let offset_ms = a as i64 * 1000 / SR as i64;
                for c in vad_segments(&self.hub, &samples[a..b])? {
                    let r = self.hub.transcribe(&c.samples, None)?;
                    if !r.text.trim().is_empty() {
                        out.push(Utterance {
                            start_ms: offset_ms + c.start_ms,
                            end_ms: offset_ms + c.end_ms,
                            text: r.text.trim().to_string(),
                            lang: r.lang,
                            engine: r.engine,
                        });
                    }
                }
                progress(b, total);
            }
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
}
