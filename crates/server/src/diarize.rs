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
/// `classify` (audio tagger) wins over pitch when it is confident.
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
            let g = classify.and_then(|c| c(&buf)).unwrap_or_else(|| gender_from_pitch(p));
            SpeakerInfo { index: i, gender: g, pitch_hz: p, talk_ms: talk[&i] }
        })
        .collect();
    v.sort_by_key(|s| s.index);
    v
}

#[cfg(feature = "local-asr")]
pub fn run(models_dir: &std::path::Path, threads: i32, samples: &[f32], num_speakers: i32) -> anyhow::Result<Vec<Span>> {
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
                ..Default::default()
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
    fn assigns_by_max_overlap() {
        let spans = [Span { start: 0.0, end: 2.0, speaker: 0 }, Span { start: 2.0, end: 6.0, speaker: 1 }];
        let r = assign(&[u(0, 1500), u(1500, 5000), u(9000, 9500)], &spans);
        assert_eq!(r, vec![Some(0), Some(1), None]);
    }
}
