//! Stand-in for `mra_asr::diarize` in builds without `local-asr`: no speakers
//! are ever found, only the types and model names remain.

pub const SEGMENTATION_DIR: &str = "sherpa-onnx-pyannote-segmentation-3-0";
pub const EMBEDDING_FILE: &str = "3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx";
pub const TAGGER_DIR: &str = "sherpa-onnx-ced-mini-audio-tagging-2024-04-19";

pub struct Utterance {
    pub start_ms: i64,
    pub end_ms: i64,
}

pub struct Span;

pub struct SpeakerInfo {
    pub index: i32,
    pub gender: &'static str,
    pub pitch_hz: Option<f32>,
    pub talk_ms: i64,
}

pub fn assign(utts: &[Utterance], _: &[Span]) -> Vec<Option<i32>> {
    vec![None; utts.len()]
}
