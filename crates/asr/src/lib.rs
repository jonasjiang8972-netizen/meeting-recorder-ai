//! Local speech recognition on sherpa-onnx (architecture PRD 4.2–4.3.1).
//!
//! * Silero VAD cuts each track into speech segments (600 ms silence,
//!   20 s max, 250 ms min).
//! * Each segment is language-identified, routed to the pack owning that
//!   language (core: SenseVoice, Asia: Qwen3-ASR-0.6B, South Asia/long tail:
//!   Omnilingual CTC) and transcribed. One meeting may mix engines.
//! * Recognizers load lazily and can be unloaded to respect the 8 GB budget.

pub mod diarize;

use anyhow::{anyhow, Context, Result};
use mra_core::langpack::{normalize_lang, Catalog, EngineKind, Pack, Route, Router};
use sherpa_onnx::{
    OfflineOmnilingualAsrCtcModelConfig, OfflineQwen3ASRModelConfig, OfflineRecognizer, OfflineRecognizerConfig,
    OfflineSenseVoiceModelConfig, SileroVadModelConfig, SpokenLanguageIdentification,
    SpokenLanguageIdentificationConfig, SpokenLanguageIdentificationWhisperConfig, VadModelConfig,
    VoiceActivityDetector,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const SAMPLE_RATE: i32 = 16_000;

#[derive(Debug, Clone, serde::Serialize)]
pub struct AsrResult {
    pub text: String,
    pub lang: String,
    pub engine: String,
    pub experimental: bool,
    /// Language detected but no installed pack covers it.
    pub suggest_pack: Option<String>,
}

pub struct AsrHub {
    models_dir: PathBuf,
    catalog: Catalog,
    threads: i32,
    recognizers: Mutex<HashMap<EngineKind, Arc<OfflineRecognizer>>>,
    lid: Mutex<Option<Arc<SpokenLanguageIdentification>>>,
    /// Held while a recognizer loads, so two tracks never load the same model twice.
    loading: Mutex<()>,
}

impl AsrHub {
    pub fn new(models_dir: PathBuf, catalog: Catalog) -> Self {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        Self {
            models_dir,
            catalog,
            // Two tracks decode in parallel; leave a core for the UI and the meeting app.
            threads: ((cores.saturating_sub(1)) / 2).max(1) as i32,
            recognizers: Mutex::new(HashMap::new()),
            lid: Mutex::new(None),
            loading: Mutex::new(()),
        }
    }

    /// Overrides the ONNX threads per recognizer (default: (cores-1)/2, min 1).
    /// Call before the first transcription; loaded recognizers keep their setting.
    pub fn with_threads(mut self, n: i32) -> Self {
        self.threads = n.max(1);
        self
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    fn pack_dir(&self, p: &Pack) -> PathBuf {
        self.models_dir.join(&p.dir)
    }

    fn file(&self, p: &Pack, key: &str) -> Result<String> {
        let name = p.files.get(key).ok_or_else(|| anyhow!("pack {} lacks file key {key}", p.id))?;
        let path = self.pack_dir(p).join(name);
        Ok(path.to_string_lossy().into_owned())
    }

    pub fn is_installed(&self, p: &Pack) -> bool {
        p.files.values().all(|f| self.pack_dir(p).join(f).exists())
    }

    pub fn installed_packs(&self) -> Vec<String> {
        self.catalog.packs.iter().filter(|p| self.is_installed(p)).map(|p| p.id.clone()).collect()
    }

    pub fn vad_path(&self) -> PathBuf {
        self.models_dir.join("silero_vad.onnx")
    }

    pub fn ready(&self) -> bool {
        self.vad_path().exists() && self.catalog.pack("core").map(|p| self.is_installed(p)).unwrap_or(false)
    }

    /// A fresh VAD per track (it is stateful).
    pub fn new_vad(&self) -> Result<VoiceActivityDetector> {
        let cfg = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(self.vad_path().to_string_lossy().into_owned()),
                threshold: 0.5,
                min_silence_duration: 0.6,
                min_speech_duration: 0.25,
                window_size: 512,
                max_speech_duration: 20.0,
            },
            sample_rate: SAMPLE_RATE,
            num_threads: 1,
            provider: Some("cpu".into()),
            debug: false,
            ..Default::default()
        };
        VoiceActivityDetector::create(&cfg, 60.0).ok_or_else(|| anyhow!("failed to load Silero VAD"))
    }

    fn recognizer(&self, kind: EngineKind) -> Result<Arc<OfflineRecognizer>> {
        if let Some(r) = self.recognizers.lock().unwrap().get(&kind) {
            return Ok(r.clone());
        }
        let _loading = self.loading.lock().unwrap();
        if let Some(r) = self.recognizers.lock().unwrap().get(&kind) {
            return Ok(r.clone());
        }
        let p = self.catalog.pack_for_engine(kind).ok_or_else(|| anyhow!("no pack for {kind:?}"))?;
        if !self.is_installed(p) {
            return Err(anyhow!("language pack '{}' is not installed", p.id));
        }
        let mut cfg = OfflineRecognizerConfig::default();
        cfg.model_config.num_threads = self.threads;
        cfg.model_config.provider = Some("cpu".into());
        match kind {
            EngineKind::SenseVoice => {
                cfg.model_config.sense_voice = OfflineSenseVoiceModelConfig {
                    model: Some(self.file(p, "model")?),
                    language: Some("auto".into()),
                    use_itn: true,
                };
                cfg.model_config.tokens = Some(self.file(p, "tokens")?);
            }
            EngineKind::Qwen3Asr => {
                cfg.model_config.qwen3_asr = OfflineQwen3ASRModelConfig {
                    conv_frontend: Some(self.file(p, "conv_frontend")?),
                    encoder: Some(self.file(p, "encoder")?),
                    decoder: Some(self.file(p, "decoder")?),
                    tokenizer: Some(self.file(p, "tokenizer")?),
                    seed: 42,
                    ..Default::default()
                };
                cfg.model_config.tokens = Some(String::new());
            }
            EngineKind::OmnilingualCtc => {
                cfg.model_config.omnilingual = OfflineOmnilingualAsrCtcModelConfig { model: Some(self.file(p, "model")?) };
                cfg.model_config.tokens = Some(self.file(p, "tokens")?);
            }
            EngineKind::WhisperLid => return Err(anyhow!("whisper pack is used for language ID only")),
        }
        let r = Arc::new(
            OfflineRecognizer::create(&cfg).with_context(|| format!("failed to load {kind:?} from {}", self.pack_dir(p).display()))?,
        );
        self.recognizers.lock().unwrap().insert(kind, r.clone());
        Ok(r)
    }

    fn lid(&self) -> Result<Arc<SpokenLanguageIdentification>> {
        let mut slot = self.lid.lock().unwrap();
        if let Some(l) = slot.as_ref() {
            return Ok(l.clone());
        }
        let p = self.catalog.pack("lid").ok_or_else(|| anyhow!("no lid pack"))?;
        let cfg = SpokenLanguageIdentificationConfig {
            whisper: SpokenLanguageIdentificationWhisperConfig {
                encoder: Some(self.file(p, "encoder")?),
                decoder: Some(self.file(p, "decoder")?),
                tail_paddings: -1,
            },
            num_threads: 1,
            ..Default::default()
        };
        let l = Arc::new(SpokenLanguageIdentification::create(&cfg).ok_or_else(|| anyhow!("failed to load language ID"))?);
        *slot = Some(l.clone());
        Ok(l)
    }

    /// Frees all models (before the post-meeting stages; PRD 4.9 memory budget).
    pub fn unload_all(&self) {
        self.recognizers.lock().unwrap().clear();
        *self.lid.lock().unwrap() = None;
    }

    fn decode(&self, kind: EngineKind, samples: &[f32]) -> Result<(String, String)> {
        let r = self.recognizer(kind)?;
        let stream = r.create_stream();
        stream.accept_waveform(SAMPLE_RATE, samples);
        r.decode(&stream);
        let res = stream.get_result().ok_or_else(|| anyhow!("no result"))?;
        let lang = normalize_lang(&res.lang);
        Ok((tidy_spaces(&strip_tags(&res.text)), lang))
    }

    /// Transcribes one 16 kHz mono speech segment.
    /// `locked`: the user's main-language lock for this meeting, if any.
    pub fn transcribe(&self, samples: &[f32], locked: Option<&str>) -> Result<AsrResult> {
        let installed = self.installed_packs();
        let router = Router::new(&self.catalog, installed, false);

        let lang = if let Some(l) = locked {
            normalize_lang(l)
        } else if router.needs_lid(None) {
            let lid = self.lid()?;
            let st = lid.create_stream();
            st.accept_waveform(SAMPLE_RATE, samples);
            lid.compute(&st).map(|r| normalize_lang(&r.lang)).unwrap_or_default()
        } else {
            String::new()
        };

        // No LID and no lock: SenseVoice decides (it tags zh/en/ja/ko/yue).
        if lang.is_empty() {
            let (text, l) = self.decode(EngineKind::SenseVoice, samples)?;
            return Ok(AsrResult { text, lang: l, engine: "sense_voice".into(), experimental: false, suggest_pack: None });
        }

        match router.route(&lang) {
            Route::Local { engine, experimental, .. } => {
                let (text, l) = self.decode(engine, samples)?;
                let lang = if l.is_empty() { lang } else { l };
                Ok(AsrResult { text, lang, engine: engine_name(engine).into(), experimental, suggest_pack: None })
            }
            Route::Cloud { lang } | Route::Fallback { lang, suggest_pack: None } => {
                let (text, _) = self.decode(EngineKind::SenseVoice, samples)?;
                Ok(AsrResult { text, lang, engine: "sense_voice".into(), experimental: true, suggest_pack: None })
            }
            Route::Fallback { lang, suggest_pack } => {
                let (text, _) = self.decode(EngineKind::SenseVoice, samples)?;
                Ok(AsrResult { text, lang, engine: "sense_voice".into(), experimental: true, suggest_pack })
            }
        }
    }
}

pub fn engine_name(e: EngineKind) -> &'static str {
    match e {
        EngineKind::SenseVoice => "sense_voice",
        EngineKind::WhisperLid => "whisper_lid",
        EngineKind::Qwen3Asr => "qwen3_asr_0.6b",
        EngineKind::OmnilingualCtc => "omnilingual_ctc_300m",
    }
}

/// SenseVoice output carries tags such as `<|zh|><|NEUTRAL|><|Speech|>`; the
/// C API strips them from `text`, but older models may leak them.
pub fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0;
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' && chars.get(i + 1) == Some(&'|') {
            depth += 1;
            i += 2;
            continue;
        }
        if depth > 0 && chars[i] == '|' && chars.get(i + 1) == Some(&'>') {
            depth -= 1;
            i += 2;
            continue;
        }
        if depth == 0 {
            out.push(chars[i]);
        }
        i += 1;
    }
    out.trim().to_string()
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x3000..=0x303F)
}

/// Some decodes join CJK tokens with spaces ("うち の 中学"). Remove a space
/// when both neighbours are CJK; keep spaces around Latin words and Hangul.
pub fn tidy_spaces(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' && i > 0 && i + 1 < chars.len() && is_cjk(chars[i - 1]) && is_cjk(chars[i + 1]) {
            continue;
        }
        out.push(*c);
    }
    out
}

/// Audio kept before a VAD speech start: Silero tends to clip the first
/// syllable (e.g. "うちの" → "の").
pub const PRE_ROLL: usize = SAMPLE_RATE as usize / 4;

/// One speech segment cut by the VAD, timestamps relative to the input start.
#[derive(Debug, Clone)]
pub struct SpeechChunk {
    pub start_ms: i64,
    pub end_ms: i64,
    pub samples: Vec<f32>,
}

/// Reads any PCM/float WAV and returns 16 kHz mono samples. Mixes and resamples
/// block by block, so only the result is held in memory.
pub fn read_wav_16k(path: &Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let frames = reader.duration() as u64;
    match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, _) => mono_16k(reader.samples::<f32>().filter_map(|s| s.ok()), spec, frames),
        (hound::SampleFormat::Int, 16) => mono_16k(reader.samples::<i16>().filter_map(|s| s.ok()).map(|s| s as f32 / 32768.0), spec, frames),
        (hound::SampleFormat::Int, bits) => {
            let scale = (1i64 << (bits - 1)) as f32;
            mono_16k(reader.samples::<i32>().filter_map(|s| s.ok()).map(|s| s as f32 / scale), spec, frames)
        }
    }
}

fn mono_16k(mut samples: impl Iterator<Item = f32>, spec: hound::WavSpec, frames: u64) -> Result<Vec<f32>> {
    const BLOCK_FRAMES: usize = 16_384;
    let channels = spec.channels.max(1) as usize;
    let mut resampler = mra_core::audio_util::Resampler::new(spec.sample_rate, SAMPLE_RATE as u32);
    let mut out = Vec::with_capacity((frames * SAMPLE_RATE as u64 / spec.sample_rate.max(1) as u64) as usize + 1);
    let mut block = Vec::with_capacity(BLOCK_FRAMES * channels);
    loop {
        block.clear();
        block.extend(samples.by_ref().take(BLOCK_FRAMES * channels));
        if block.is_empty() {
            return Ok(out);
        }
        out.extend(resampler.process(&mra_core::audio_util::to_mono(&block, channels)));
    }
}

/// Cuts 16 kHz mono audio into speech chunks with pre-roll (offline use:
/// imports, crash recovery, server-side processing).
pub fn vad_segments(hub: &AsrHub, samples: &[f32]) -> Result<Vec<SpeechChunk>> {
    let vad = hub.new_vad()?;
    let mut out = Vec::new();
    let sr = SAMPLE_RATE as i64;
    let drain = |v: &VoiceActivityDetector, out: &mut Vec<SpeechChunk>| {
        while !v.is_empty() {
            if let Some(seg) = v.front() {
                let start = seg.start().max(0) as usize;
                let pre = start.saturating_sub(PRE_ROLL);
                let mut s = samples[pre..start.min(samples.len())].to_vec();
                s.extend_from_slice(seg.samples());
                let start_ms = pre as i64 * 1000 / sr;
                out.push(SpeechChunk { start_ms, end_ms: start_ms + s.len() as i64 * 1000 / sr, samples: s });
            }
            v.pop();
        }
    };
    let whole = samples.len() / 512 * 512;
    // One Silero window per call (see recorder): bigger buffers clip speech starts.
    for chunk in samples[..whole].chunks(512) {
        vad.accept_waveform(chunk);
        drain(&vad, &mut out);
    }
    vad.flush();
    drain(&vad, &mut out);
    Ok(out)
}

/// Like `vad_segments`, but reads a WAV file from `from_ms` on and hands over
/// each speech chunk as it is cut, so memory does not grow with the length.
/// `on` gets the chunk (times relative to the file start) and the share of the
/// file read so far; returning false stops early.
pub fn vad_file(hub: &AsrHub, path: &Path, from_ms: i64, on: &mut dyn FnMut(SpeechChunk, f32) -> bool) -> Result<()> {
    let sr = SAMPLE_RATE as i64;
    let from = from_ms.max(0) * sr / 1000;
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    if (spec.channels, spec.sample_rate, spec.bits_per_sample) != (1, SAMPLE_RATE as u32, 16) {
        // Not one of our own tracks: convert in memory first.
        let all = read_wav_16k(path)?;
        let skip = (from as usize).min(all.len());
        for mut c in vad_segments(hub, &all[skip..])? {
            c.start_ms += from_ms.max(0);
            c.end_ms += from_ms.max(0);
            let done = c.end_ms as f32 * SAMPLE_RATE as f32 / 1000.0 / all.len() as f32;
            if !on(c, done.min(1.0)) {
                break;
            }
        }
        return Ok(());
    }
    let total = reader.duration() as i64;
    reader.seek(from.min(total) as u32)?;
    let vad = hub.new_vad()?;
    let mut tail = Tail::default();
    let mut samples = reader.samples::<i16>().filter_map(|s| s.ok()).map(|s| s as f32 / 32768.0);
    let mut window = Vec::with_capacity(512);
    let mut fed = 0i64;
    loop {
        window.clear();
        window.extend(samples.by_ref().take(512));
        let end = window.len() < 512;
        if end {
            vad.flush();
        } else {
            vad.accept_waveform(&window);
            tail.push(&window);
            fed += 512;
        }
        while !vad.is_empty() {
            if let Some(seg) = vad.front() {
                let start = (seg.start() as i64).max(0);
                let mut s = tail.before(start);
                let first = from + start - s.len() as i64;
                s.extend_from_slice(seg.samples());
                let c = SpeechChunk { start_ms: first * 1000 / sr, end_ms: (first + s.len() as i64) * 1000 / sr, samples: s };
                if !on(c, ((from + fed) as f32 / total.max(1) as f32).min(1.0)) {
                    return Ok(());
                }
            }
            vad.pop();
        }
        if end {
            return Ok(());
        }
    }
}

/// The last minute of audio, for the pre-roll of a chunk (chunks are cut after
/// at most about 20 s).
#[derive(Default)]
struct Tail {
    buf: std::collections::VecDeque<f32>,
    /// Position of `buf[0]` in the stream.
    start: i64,
}

impl Tail {
    fn push(&mut self, s: &[f32]) {
        self.buf.extend(s);
        while self.buf.len() > 60 * SAMPLE_RATE as usize {
            self.buf.pop_front();
            self.start += 1;
        }
    }

    /// Up to PRE_ROLL samples before stream position `at`.
    fn before(&self, at: i64) -> Vec<f32> {
        let end = (at - self.start).clamp(0, self.buf.len() as i64) as usize;
        self.buf.range(end.saturating_sub(PRE_ROLL)..end).copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_roll_comes_from_the_right_place() {
        let mut t = Tail::default();
        let len = 61 * SAMPLE_RATE as usize / 512 * 512;
        let all: Vec<f32> = (0..len).map(|i| i as f32).collect();
        all.chunks(512).for_each(|c| t.push(c));
        let at = len - 5_000;
        assert_eq!(t.before(at as i64), &all[at - PRE_ROLL..at]);
        // Older than the buffer: nothing rather than wrong audio.
        assert!(t.before(10).is_empty());
        let mut t = Tail::default();
        t.push(&all[..512]);
        assert_eq!(t.before(100), &all[..100]);
    }

    #[test]
    fn wav_read_in_blocks_matches_one_pass() {
        // 48 kHz stereo, longer than two blocks and not a whole number of them.
        let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let path = std::env::temp_dir().join(format!("mra-wav-{}.wav", std::process::id()));
        let raw: Vec<i16> = (0..2 * 40_001).map(|i| ((i as f32 * 0.013).sin() * 12_000.0) as i16).collect();
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        raw.iter().for_each(|s| w.write_sample(*s).unwrap());
        w.finalize().unwrap();
        let got = read_wav_16k(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let all: Vec<f32> = raw.iter().map(|s| *s as f32 / 32768.0).collect();
        let want = mra_core::audio_util::Resampler::new(48_000, 16_000).process(&mra_core::audio_util::to_mono(&all, 2));
        assert_eq!(got.len(), want.len());
        assert!(got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-4));
    }

    #[test]
    fn spaces() {
        assert_eq!(tidy_spaces("うち の 中学 は、50 円 の パン"), "うちの中学は、50 円のパン");
        assert_eq!(tidy_spaces("用 Kubernetes 部署"), "用 Kubernetes 部署");
        assert_eq!(tidy_spaces("조금만 생각을"), "조금만 생각을");
    }

    #[test]
    fn tags() {
        assert_eq!(strip_tags("<|zh|><|NEUTRAL|>你好"), "你好");
    }
}
