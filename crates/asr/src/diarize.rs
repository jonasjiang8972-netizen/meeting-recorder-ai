//! Speaker diarization (who spoke when) and male/female voice labels.
//! Shared by the desktop app and the web server (lifted from crates/server).
//!
//! sherpa-onnx offline diarization: pyannote segmentation-3.0 (~6 MB) +
//! 3D-Speaker ERes2Net embeddings (~38 MB) + clustering, and the CED-mini
//! AudioSet tagger (~10 MB) for "male speech" / "female speech".

use std::collections::HashMap;

pub const SR: u32 = 16_000;

/// A timed item (an utterance) to assign a speaker to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Utterance {
    pub start_ms: i64,
    pub end_ms: i64,
}

pub const SEGMENTATION_DIR: &str = "sherpa-onnx-pyannote-segmentation-3-0";
pub const EMBEDDING_FILE: &str = "3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx";
/// AudioSet tagger (10 MB int8) used for "Male speech" / "Female speech".
pub const TAGGER_DIR: &str = "sherpa-onnx-ced-mini-audio-tagging-2024-04-19";

/// Diarization span: seconds and a 0-based speaker index.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: f32,
    pub end: f32,
    pub speaker: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerInfo {
    pub index: i32,
    pub gender: &'static str,
    pub pitch_hz: Option<f32>,
    pub talk_ms: i64,
}

/// A stretch of audio (sample indices) spoken by one speaker, or a gap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub start: usize,
    pub end: usize,
    pub speaker: Option<i32>,
}

/// Partitions the whole timeline into speaker turns and the gaps between them,
/// so local ASR can run per turn (every line gets exactly one speaker) and
/// speech the diarizer missed is still transcribed (speaker None).
/// Consecutive spans of the same speaker closer than 0.5 s are merged;
/// overlapping speech goes to the earlier turn.
pub fn regions(spans: &[Span], len: usize, sr: u32) -> Vec<Region> {
    let to = |t: f32| ((t.max(0.0) * sr as f32) as usize).min(len);
    let mut turns: Vec<Region> = Vec::new();
    let mut sorted = spans.to_vec();
    sorted.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    for s in sorted {
        let (a, b) = (to(s.start), to(s.end));
        if b <= a {
            continue;
        }
        if let Some(last) = turns.last_mut() {
            if last.speaker == Some(s.speaker) && a <= last.end + sr as usize / 2 {
                last.end = last.end.max(b);
                continue;
            }
            if a < last.end {
                // Overlap: start the new turn where the previous one ends.
                if b <= last.end {
                    continue;
                }
                let start = last.end;
                turns.push(Region { start, end: b, speaker: Some(s.speaker) });
                continue;
            }
        }
        turns.push(Region { start: a, end: b, speaker: Some(s.speaker) });
    }
    let mut out = Vec::new();
    let mut pos = 0;
    for t in turns {
        if t.start > pos {
            out.push(Region { start: pos, end: t.start, speaker: None });
        }
        out.push(t);
        pos = t.end;
    }
    if pos < len {
        out.push(Region { start: pos, end: len, speaker: None });
    }
    out
}

/// Speaker index with the largest time overlap for each utterance; None when
/// nothing overlaps.
pub fn assign(utts: &[Utterance], spans: &[Span]) -> Vec<Option<i32>> {
    utts.iter()
        .map(|u| {
            let (a, b) = (u.start_ms as f32 / 1000.0, u.end_ms as f32 / 1000.0);
            let mut acc: HashMap<i32, f32> = HashMap::new();
            for s in spans {
                let o = s.end.min(b) - s.start.max(a);
                if o > 0.0 {
                    *acc.entry(s.speaker).or_default() += o;
                }
            }
            acc.into_iter().max_by(|x, y| x.1.partial_cmp(&y.1).unwrap()).map(|x| x.0)
        })
        .collect()
}

/// Per-speaker pitch and gender from up to 60 s of that speaker's audio.
/// `classify` (audio tagger) decides when installed; pitch is the fallback.
pub fn speaker_infos(
    samples: &[f32],
    spans: &[Span],
    classify: Option<&dyn Fn(&[f32]) -> Option<&'static str>>,
) -> Vec<SpeakerInfo> {
    let mut by: HashMap<i32, Vec<f32>> = HashMap::new();
    let mut talk: HashMap<i32, i64> = HashMap::new();
    for s in spans {
        *talk.entry(s.speaker).or_default() += ((s.end - s.start) * 1000.0) as i64;
        let buf = by.entry(s.speaker).or_default();
        if buf.len() > 60 * SR as usize {
            continue;
        }
        let a = ((s.start * SR as f32) as usize).min(samples.len());
        let b = ((s.end * SR as f32) as usize).min(samples.len());
        buf.extend_from_slice(&samples[a..b]);
    }
    let mut v: Vec<SpeakerInfo> = by
        .into_iter()
        .map(|(i, buf)| {
            let p = median_pitch(&buf, SR);
            // With the tagger installed its verdict is final ("" when unsure):
            // pitch alone mislabels raised or stage voices.
            let g = match classify {
                Some(c) => c(&buf).unwrap_or(""),
                None => gender_from_pitch(p),
            };
            SpeakerInfo { index: i, gender: g, pitch_hz: p, talk_ms: talk[&i] }
        })
        .collect();
    v.sort_by_key(|s| s.index);
    v
}

/// Embedding models in order of preference. CAM++ is about 2x faster than
/// ERes2Net but split or merged speakers on the 4-speaker test clip at every
/// threshold tried, so ERes2Net stays the default and the only one downloaded;
/// CAM++ is used only if ERes2Net is absent or MRA_DIARIZATION_EMBEDDING names it.
pub const EMBEDDING_FILES: [&str; 2] = [EMBEDDING_FILE, EMBEDDING_FAST];
pub const EMBEDDING_FAST: &str = "3dspeaker_speech_campplus_sv_zh-cn_16k-common.onnx";

/// The embedding model to use: MRA_DIARIZATION_EMBEDDING if set, else the
/// first installed one of EMBEDDING_FILES.
pub fn embedding_file(models_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    if let Ok(f) = std::env::var("MRA_DIARIZATION_EMBEDDING") {
        if !f.is_empty() {
            let p = models_dir.join(f);
            return p.is_file().then_some(p);
        }
    }
    EMBEDDING_FILES.iter().map(|f| models_dir.join(f)).find(|p| p.is_file())
}

/// Clustering distance threshold (higher = fewer speakers). Tuned per
/// embedding model on the 4-speaker test clip; MRA_DIARIZATION_THRESHOLD wins.
fn cluster_threshold(_emb: &std::path::Path) -> f32 {
    std::env::var("MRA_DIARIZATION_THRESHOLD").ok().and_then(|v| v.parse().ok()).unwrap_or(0.6)
}

pub fn load(
    models_dir: &std::path::Path,
    threads: i32,
    num_speakers: i32,
    window_shift: f32,
) -> anyhow::Result<sherpa_onnx::OfflineSpeakerDiarization> {
    let cfg = diar_config(models_dir, threads, num_speakers, window_shift)?;
    sherpa_onnx::OfflineSpeakerDiarization::create(&cfg).ok_or_else(|| anyhow::anyhow!("failed to load diarization models"))
}

fn diar_config(
    models_dir: &std::path::Path,
    threads: i32,
    num_speakers: i32,
    window_shift: f32,
) -> anyhow::Result<sherpa_onnx::OfflineSpeakerDiarizationConfig> {
    use sherpa_onnx as so;
    let seg = models_dir.join(SEGMENTATION_DIR).join("model.onnx");
    let emb = embedding_file(models_dir);
    let (true, Some(emb)) = (seg.is_file(), emb) else {
        anyhow::bail!("diarization models missing in {}", models_dir.display());
    };
    let cfg = so::OfflineSpeakerDiarizationConfig {
        segmentation: so::OfflineSpeakerSegmentationModelConfig {
            pyannote: so::OfflineSpeakerSegmentationPyannoteModelConfig {
                model: Some(seg.to_string_lossy().into_owned()),
                window_shift_ratio: window_shift,
            },
            num_threads: threads,
            debug: false,
            provider: None,
        },
        embedding: so::SpeakerEmbeddingExtractorConfig {
            model: Some(emb.to_string_lossy().into_owned()),
            num_threads: threads,
            debug: false,
            provider: None,
        },
        clustering: so::FastClusteringConfig {
            num_clusters: if num_speakers > 0 { num_speakers } else { -1 },
            threshold: cluster_threshold(&emb),
            compute_confidence: false,
        },
        ..Default::default()
    };
    Ok(cfg)
}

/// Diarization, single-speaker check and gender models loaded once and kept
/// (PRD 6.1 P1): on a slow server loading them took longer than using them.
pub struct Models {
    sd: sherpa_onnx::OfflineSpeakerDiarization,
    cfg: sherpa_onnx::OfflineSpeakerDiarizationConfig,
    emb: sherpa_onnx::SpeakerEmbeddingExtractor,
    emb_path: std::path::PathBuf,
    tagger: Option<sherpa_onnx::AudioTagging>,
}

impl Models {
    pub fn load(models_dir: &std::path::Path, threads: i32, window_shift: f32) -> anyhow::Result<Self> {
        let cfg = diar_config(models_dir, threads, 0, window_shift)?;
        let sd = sherpa_onnx::OfflineSpeakerDiarization::create(&cfg).ok_or_else(|| anyhow::anyhow!("failed to load diarization models"))?;
        let emb_path = embedding_file(models_dir).ok_or_else(|| anyhow::anyhow!("embedding model missing"))?;
        let emb = new_extractor(&emb_path, threads)?;
        Ok(Self { sd, cfg, emb, emb_path, tagger: new_tagger(models_dir, threads) })
    }

    /// `num_speakers` 0 = detect.
    pub fn diarize(&self, samples: &[f32], num_speakers: i32) -> anyhow::Result<Vec<Span>> {
        let mut c = self.cfg.clone();
        c.clustering.num_clusters = if num_speakers > 0 { num_speakers } else { -1 };
        self.sd.set_config(&c);
        process(&self.sd, samples)
    }

    pub fn single_speaker(&self, samples: &[f32]) -> anyhow::Result<Option<bool>> {
        single_speaker_with(&self.emb, &self.emb_path, samples)
    }

    /// Voiceprint of one speaker from stretches of their speech; None when
    /// there is less than `MIN_VOICE_SECS` of it.
    pub fn voice(&self, clips: &[&[f32]]) -> Option<Vec<f32>> {
        voice_with(&self.emb, clips)
    }

    pub fn gender(&self, buf: &[f32]) -> Option<&'static str> {
        self.tagger.as_ref().and_then(|t| tag_gender(t, buf))
    }

    pub fn has_tagger(&self) -> bool {
        self.tagger.is_some()
    }
}

/// Speech needed for a voiceprint; shorter samples match poorly.
pub const MIN_VOICE_SECS: usize = 4;
const VOICE_WINDOW: usize = 3 * SR as usize;

/// `Models::voice` without loading the diarization models.
pub fn voice(models_dir: &std::path::Path, threads: i32, clips: &[&[f32]]) -> anyhow::Result<Option<Vec<f32>>> {
    let Some(emb) = embedding_file(models_dir) else { anyhow::bail!("embedding model missing") };
    Ok(voice_with(&new_extractor(&emb, threads)?, clips))
}

/// One speaker's stretches, without those where others talk at the same time.
pub fn clips<'a>(samples: &'a [f32], spans: &[Span], speaker: i32) -> Vec<&'a [f32]> {
    let at = |t: f32| ((t.max(0.0) * SR as f32) as usize).min(samples.len());
    let clear = |s: &Span| !spans.iter().any(|o| o.speaker != speaker && o.start < s.end && o.end > s.start);
    let own: Vec<&Span> = spans.iter().filter(|s| s.speaker == speaker && s.end > s.start).collect();
    let alone: Vec<&Span> = own.iter().copied().filter(|s| clear(s)).collect();
    let secs: f32 = alone.iter().map(|s| s.end - s.start).sum();
    let use_ = if secs >= MIN_VOICE_SECS as f32 { alone } else { own };
    use_.into_iter().map(|s| &samples[at(s.start)..at(s.end)]).collect()
}

/// Mean of the normalised embeddings of up to 20 windows of 3 s, spread over
/// all the speech, so one noisy stretch does not decide.
fn voice_with(ex: &sherpa_onnx::SpeakerEmbeddingExtractor, clips: &[&[f32]]) -> Option<Vec<f32>> {
    // Very short clips are mostly overlap and breath.
    let speech: Vec<f32> = clips.iter().filter(|c| c.len() >= SR as usize / 2).flat_map(|c| c.iter().copied()).collect();
    if speech.len() < MIN_VOICE_SECS * SR as usize {
        return None;
    }
    let all: Vec<&[f32]> = speech.chunks(VOICE_WINDOW).filter(|w| w.len() * 2 >= VOICE_WINDOW).collect();
    let n = all.len().min(20);
    let mut sum: Vec<f32> = Vec::new();
    for w in (0..n).map(|k| all[k * all.len() / n]) {
        let st = ex.create_stream()?;
        st.accept_waveform(SR as i32, w);
        st.input_finished();
        if !ex.is_ready(&st) {
            continue;
        }
        let e = ex.compute(&st)?;
        let len = e.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        sum.resize(e.len(), 0.0);
        sum.iter_mut().zip(&e).for_each(|(s, x)| *s += x / len);
    }
    let len = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    (len > 1e-6).then(|| sum.iter().map(|x| x / len).collect())
}

fn new_extractor(emb: &std::path::Path, threads: i32) -> anyhow::Result<sherpa_onnx::SpeakerEmbeddingExtractor> {
    sherpa_onnx::SpeakerEmbeddingExtractor::create(&sherpa_onnx::SpeakerEmbeddingExtractorConfig {
        model: Some(emb.to_string_lossy().into_owned()),
        num_threads: threads,
        debug: false,
        provider: None,
    })
    .ok_or_else(|| anyhow::anyhow!("failed to load embedding model"))
}

pub fn process(sd: &sherpa_onnx::OfflineSpeakerDiarization, samples: &[f32]) -> anyhow::Result<Vec<Span>> {
    let r = sd.process(samples).ok_or_else(|| anyhow::anyhow!("diarization failed"))?;
    Ok(r.sort_by_start_time().into_iter().map(|s| Span { start: s.start, end: s.end, speaker: s.speaker }).collect())
}

/// Quick check whether a recording has only one speaker, so the full
/// diarization (the slowest step on a small VPS) can be skipped. Embeds up to
/// 16 loud 2 s windows spread over the recording and calls it one speaker
/// only if every pair is similar (lowest pairwise cosine: one speaker measured
/// 0.43-0.54 with ERes2Net, 0.52-0.70 with CAM++; two or more speakers 0.10 or
/// lower, so the limits 0.3 / 0.45 sit between, erring towards "more": a wrong
/// "one" would merge people, a wrong "more" only costs time). Some(true) one speaker, Some(false) more,
/// None when there is too little speech to tell. Costs about a second.
pub fn single_speaker(models_dir: &std::path::Path, threads: i32, samples: &[f32]) -> anyhow::Result<Option<bool>> {
    let Some(emb) = embedding_file(models_dir) else { anyhow::bail!("embedding model missing") };
    single_speaker_with(&new_extractor(&emb, threads)?, &emb, samples)
}

fn single_speaker_with(ex: &sherpa_onnx::SpeakerEmbeddingExtractor, emb: &std::path::Path, samples: &[f32]) -> anyhow::Result<Option<bool>> {
    let win = 2 * SR as usize;
    let rms: Vec<f32> = samples.chunks_exact(win).map(|w| (w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).sqrt()).collect();
    let mut sorted = rms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let Some(&p90) = sorted.get(sorted.len() * 9 / 10) else { return Ok(None) };
    let loud: Vec<usize> = (0..rms.len()).filter(|&i| rms[i] >= 0.35 * p90 && rms[i] > 1e-3).collect();
    if loud.len() < 4 {
        return Ok(None);
    }
    let pick: Vec<usize> = (0..loud.len().min(16)).map(|k| loud[k * loud.len() / loud.len().min(16)]).collect();
    let mut embs: Vec<Vec<f32>> = Vec::new();
    for i in pick {
        let Some(st) = ex.create_stream() else { continue };
        st.accept_waveform(SR as i32, &samples[i * win..(i + 1) * win]);
        st.input_finished();
        if !ex.is_ready(&st) {
            continue;
        }
        if let Some(mut e) = ex.compute(&st) {
            let n = e.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
            e.iter_mut().for_each(|x| *x /= n);
            embs.push(e);
        }
    }
    if embs.len() < 4 {
        return Ok(None);
    }
    let mut min_sim = 1.0f32;
    for a in 0..embs.len() {
        for b in a + 1..embs.len() {
            min_sim = min_sim.min(embs[a].iter().zip(&embs[b]).map(|(x, y)| x * y).sum());
        }
    }
    let limit = if emb.ends_with(EMBEDDING_FAST) { 0.45 } else { 0.3 };
    tracing::info!(min_sim, windows = embs.len(), limit, "single-speaker check");
    Ok(Some(min_sim >= limit))
}

/// Recordings shorter than this go straight to diarization: there the check
/// would cost about as much as diarization itself.
pub const SINGLE_CHECK_MIN_SECS: u64 = 180;

/// Returns a classifier over the AudioSet tagger, if its model is installed.
/// Scores "Male speech, man speaking" against "Female speech, woman speaking"
/// on 10 s windows and needs a 1.5x margin; otherwise defers to pitch.
pub fn gender_classifier(models_dir: &std::path::Path, threads: i32) -> Option<impl Fn(&[f32]) -> Option<&'static str>> {
    let tagger = new_tagger(models_dir, threads)?;
    Some(move |buf: &[f32]| tag_gender(&tagger, buf))
}

fn new_tagger(models_dir: &std::path::Path, threads: i32) -> Option<sherpa_onnx::AudioTagging> {
    use sherpa_onnx as so;
    let dir = models_dir.join(TAGGER_DIR);
    let model = dir.join("model.int8.onnx");
    if !model.is_file() {
        return None;
    }
    let cfg = so::AudioTaggingConfig {
        model: so::AudioTaggingModelConfig {
            ced: Some(model.to_string_lossy().into_owned()),
            num_threads: threads,
            ..Default::default()
        },
        labels: Some(dir.join("class_labels_indices.csv").to_string_lossy().into_owned()),
        top_k: 50,
    };
    so::AudioTagging::create(&cfg)
}

fn tag_gender(tagger: &sherpa_onnx::AudioTagging, buf: &[f32]) -> Option<&'static str> {
    {
        let (mut male, mut female) = (0.0f32, 0.0f32);
        for w in buf.chunks(10 * SR as usize).take(6) {
            if w.len() < SR as usize {
                continue;
            }
            let st = tagger.create_stream();
            st.accept_waveform(SR as i32, w);
            for e in tagger.compute(&st, 50) {
                match e.index {
                    1 => male += e.prob,
                    2 => female += e.prob,
                    _ => {}
                }
            }
        }
        if male > female * 1.5 && male > 0.1 {
            Some("male")
        } else if female > male * 1.5 && female > 0.1 {
            Some("female")
        } else {
            None
        }
    }
}

/// Median fundamental frequency (Hz) of voiced 40 ms frames, by
/// autocorrelation in the 70–350 Hz range. None if too little voiced audio.
pub fn median_pitch(samples: &[f32], sr: u32) -> Option<f32> {
    let frame = (sr as usize) * 40 / 1000;
    let min_lag = sr as usize / 350;
    let max_lag = sr as usize / 70;
    let mut pitches = Vec::new();
    let mut i = 0;
    while i + frame + max_lag <= samples.len() && pitches.len() < 2000 {
        let x = &samples[i..i + frame + max_lag];
        let energy: f32 = x[..frame].iter().map(|v| v * v).sum::<f32>() / frame as f32;
        if energy > 1e-4 {
            let r0: f32 = x[..frame].iter().map(|v| v * v).sum();
            let rs: Vec<f32> = (min_lag..=max_lag).map(|lag| (0..frame).map(|k| x[k] * x[k + lag]).sum::<f32>() / r0).collect();
            let peak = rs.iter().cloned().fold(0.0f32, f32::max);
            // Smallest lag that is a local peak close to the global one: avoids
            // picking a sub-harmonic (2x, 3x the period).
            let mut best = 0.0f32;
            let mut best_lag = 0;
            for i in 1..rs.len().saturating_sub(1) {
                if rs[i] >= 0.9 * peak && rs[i] >= rs[i - 1] && rs[i] >= rs[i + 1] {
                    best = rs[i];
                    best_lag = min_lag + i;
                    break;
                }
            }
            let r0 = 1.0;
            if best_lag > 0 && best / r0 > 0.5 {
                pitches.push(sr as f32 / best_lag as f32);
            }
        }
        i += frame;
    }
    if pitches.len() < 10 {
        return None;
    }
    pitches.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(pitches[pitches.len() / 2])
}

/// "male" / "female" / "" from median pitch. Typical adult male F0 is
/// 85–155 Hz and female 165–255 Hz; the gap in between stays unlabelled.
pub fn gender_from_pitch(f0: Option<f32>) -> &'static str {
    match f0 {
        Some(f) if f < 160.0 => "male",
        Some(f) if f > 170.0 => "female",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(a: i64, b: i64) -> Utterance {
        Utterance { start_ms: a, end_ms: b }
    }

    #[test]
    fn regions_cover_timeline() {
        let spans = [
            Span { start: 1.0, end: 2.0, speaker: 0 },
            Span { start: 2.2, end: 3.0, speaker: 0 },
            Span { start: 2.8, end: 5.0, speaker: 1 },
            Span { start: 4.0, end: 4.5, speaker: 2 },
        ];
        let r = regions(&spans, 8, 1);
        // sr = 1 sample/s keeps numbers readable; merge gap is 0 samples then.
        assert_eq!(r.first().unwrap().start, 0);
        assert_eq!(r.last().unwrap().end, 8);
        for w in r.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
        let r = regions(&spans, 80, 10);
        assert_eq!(
            r,
            vec![
                Region { start: 0, end: 10, speaker: None },
                Region { start: 10, end: 30, speaker: Some(0) },
                Region { start: 30, end: 50, speaker: Some(1) },
                Region { start: 50, end: 80, speaker: None },
            ]
        );
    }

    #[test]
    fn assigns_by_max_overlap() {
        let spans = [Span { start: 0.0, end: 2.0, speaker: 0 }, Span { start: 2.0, end: 6.0, speaker: 1 }];
        let r = assign(&[u(0, 1500), u(1500, 5000), u(9000, 9500)], &spans);
        assert_eq!(r, vec![Some(0), Some(1), None]);
    }
}
