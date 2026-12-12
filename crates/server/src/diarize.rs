//! Speaker diarization (who spoke when) and male/female voice labels.
//!
//! sherpa-onnx offline diarization: pyannote segmentation-3.0 (~6 MB) +
//! 3D-Speaker ERes2Net embeddings (~38 MB) + clustering. Light enough for a
//! 1 vCPU / 2 GB server. Platform-free; can move into a shared ASR crate.

use crate::asr::Utterance;
use crate::audio::{gender_from_pitch, median_pitch, SR};
use std::collections::HashMap;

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

#[cfg(feature = "local-asr")]
pub fn run(
    models_dir: &std::path::Path,
    threads: i32,
    samples: &[f32],
    num_speakers: i32,
    window_shift: f32,
) -> anyhow::Result<Vec<Span>> {
    use sherpa_onnx as so;
    let seg = models_dir.join(SEGMENTATION_DIR).join("model.onnx");
    let emb = models_dir.join(EMBEDDING_FILE);
    if !seg.is_file() || !emb.is_file() {
        anyhow::bail!("diarization models missing in {}", models_dir.display());
    }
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
            threshold: 0.6,
            compute_confidence: false,
        },
        ..Default::default()
    };
    let sd = so::OfflineSpeakerDiarization::create(&cfg).ok_or_else(|| anyhow::anyhow!("failed to load diarization models"))?;
    let r = sd.process(samples).ok_or_else(|| anyhow::anyhow!("diarization failed"))?;
    Ok(r.sort_by_start_time().into_iter().map(|s| Span { start: s.start, end: s.end, speaker: s.speaker }).collect())
}

/// Returns a classifier over the AudioSet tagger, if its model is installed.
/// Scores "Male speech, man speaking" against "Female speech, woman speaking"
/// on 10 s windows and needs a 1.5x margin; otherwise defers to pitch.
#[cfg(feature = "local-asr")]
pub fn gender_classifier(models_dir: &std::path::Path, threads: i32) -> Option<impl Fn(&[f32]) -> Option<&'static str>> {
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
    let tagger = so::AudioTagging::create(&cfg)?;
    Some(move |buf: &[f32]| {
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(a: i64, b: i64) -> Utterance {
        Utterance { start_ms: a, end_ms: b, text: "x".into(), lang: "zh".into(), engine: "t".into() }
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
