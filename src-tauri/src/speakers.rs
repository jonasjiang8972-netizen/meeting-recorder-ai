//! Speaker diarization and male/female voice labels on desktop (PRD 5.11 D1).
//!
//! Runs after recording, per track: the system track ("them") always, the mic
//! track only in meeting-room mode (several people around one computer) or
//! when it is the only track. Models are loaded for the step and dropped
//! after it; the speech models are unloaded first, so the 8 GB budget holds.

use crate::models::{DownloadProgress, ProgressFn};
use crate::state::AppState;
use anyhow::{anyhow, Result};
use mra_asr::diarize::{self, Models, Span, Utterance};
use mra_core::model::{TrackKind, UiLang};
use mra_core::store::{self, Speaker};
use std::collections::HashMap;
use std::path::Path;

pub const PACK_ID: &str = "speakers";
const BASE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
/// Approximate download size, shown before installing.
pub const SIZE_MB: u32 = 55;

/// Files to fetch: (url, file name in models dir, is a .tar.bz2 archive).
fn files() -> Vec<(String, String, bool)> {
    vec![
        (
            format!("{BASE}/speaker-segmentation-models/{}.tar.bz2", diarize::SEGMENTATION_DIR),
            format!("{}.tar.bz2", diarize::SEGMENTATION_DIR),
            true,
        ),
        (format!("{BASE}/speaker-recongition-models/{}", diarize::EMBEDDING_FILE), diarize::EMBEDDING_FILE.to_string(), false),
        (format!("{BASE}/audio-tagging-models/{}.tar.bz2", diarize::TAGGER_DIR), format!("{}.tar.bz2", diarize::TAGGER_DIR), true),
    ]
}

pub fn installed(models_dir: &Path) -> bool {
    models_dir.join(diarize::SEGMENTATION_DIR).join("model.onnx").is_file() && diarize::embedding_file(models_dir).is_some()
}

pub async fn install(models_dir: &Path, progress: ProgressFn) -> Result<()> {
    std::fs::create_dir_all(models_dir)?;
    for (url, name, archive) in files() {
        let done = if archive {
            models_dir.join(name.trim_end_matches(".tar.bz2")).is_dir()
        } else {
            models_dir.join(&name).is_file()
        };
        if done {
            continue;
        }
        let dest = models_dir.join(&name);
        crate::models::download(&url, &dest, "", PACK_ID, &progress).await?;
        if archive {
            progress(DownloadProgress { pack: PACK_ID.into(), file: name.clone(), done: 0, total: 0, stage: "extracting", message: None });
            let (a, m) = (dest.clone(), models_dir.to_path_buf());
            tokio::task::spawn_blocking(move || crate::models::extract_tar_bz2(&a, &m)).await??;
            let _ = std::fs::remove_file(&dest);
            // The tagger ships fp32 and int8; only int8 is used.
            let _ = std::fs::remove_file(models_dir.join(diarize::TAGGER_DIR).join("model.onnx"));
            for d in [diarize::SEGMENTATION_DIR, diarize::TAGGER_DIR] {
                let _ = std::fs::remove_dir_all(models_dir.join(d).join("test_wavs"));
            }
        }
    }
    progress(DownloadProgress { pack: PACK_ID.into(), file: String::new(), done: 1, total: 1, stage: "done", message: None });
    Ok(())
}

pub fn remove(models_dir: &Path) -> Result<()> {
    for d in [diarize::SEGMENTATION_DIR, diarize::TAGGER_DIR] {
        let p = models_dir.join(d);
        if p.exists() {
            std::fs::remove_dir_all(p)?;
        }
    }
    for f in diarize::EMBEDDING_FILES {
        let _ = std::fs::remove_file(models_dir.join(f));
    }
    Ok(())
}

/// Threads for local models: all cores but one, which stays with the meeting app.
pub fn threads() -> i32 {
    std::thread::available_parallelism().map(|n| n.get() as i32 - 1).unwrap_or(2).clamp(1, 8)
}

fn prefix(kind: TrackKind, many_tracks: bool, ui: UiLang) -> &'static str {
    match (kind, many_tracks, ui) {
        (TrackKind::System, _, UiLang::Zh) => "对方",
        (TrackKind::System, _, UiLang::Ja) => "相手",
        (TrackKind::System, _, UiLang::En) => "Remote ",
        (TrackKind::Mic, true, UiLang::Zh) => "现场",
        (TrackKind::Mic, true, UiLang::Ja) => "会場",
        (TrackKind::Mic, true, UiLang::En) => "Room ",
        (TrackKind::Mic, false, UiLang::Zh) => "说话人",
        (TrackKind::Mic, false, UiLang::Ja) => "話者",
        (TrackKind::Mic, false, UiLang::En) => "Speaker ",
    }
}

/// Names speakers in order of first appearance: 对方1, 对方2, ...
fn names(spans: &[Span], pre: &str) -> HashMap<i32, String> {
    let mut order: Vec<i32> = Vec::new();
    let mut sorted = spans.to_vec();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    for s in sorted {
        if !order.contains(&s.speaker) {
            order.push(s.speaker);
        }
    }
    order.into_iter().enumerate().map(|(i, s)| (s, format!("{pre}{}", i + 1))).collect()
}

/// One speaker's stretches, without those where others talk at the same time.
fn clips<'a>(samples: &'a [f32], spans: &[Span], speaker: i32) -> Vec<&'a [f32]> {
    let at = |t: f32| ((t.max(0.0) * diarize::SR as f32) as usize).min(samples.len());
    let clear = |s: &Span| !spans.iter().any(|o| o.speaker != speaker && o.start < s.end && o.end > s.start);
    let own: Vec<&Span> = spans.iter().filter(|s| s.speaker == speaker && s.end > s.start).collect();
    let alone: Vec<&Span> = own.iter().copied().filter(|s| clear(s)).collect();
    let secs: f32 = alone.iter().map(|s| s.end - s.start).sum();
    let use_ = if secs >= diarize::MIN_VOICE_SECS as f32 { alone } else { own };
    use_.into_iter().map(|s| &samples[at(s.start)..at(s.end)]).collect()
}

/// Diarizes the meeting's tracks and labels its transcript lines. A no-op
/// when the speaker models are not installed or the setting is off.
pub fn diarize_meeting(state: &AppState, id: &str) -> Result<()> {
    let models_dir = state.data_dir.join("models");
    if state.setting("diarization").as_deref() == Some("0") || !installed(&models_dir) {
        return Ok(());
    }
    let room = state.setting("room_mode").as_deref() == Some("1");
    let genders = state.setting("gender_labels").as_deref() != Some("0");
    let ui = state.ui_lang();
    let tracks = state.db.lock().unwrap().tracks(id)?;
    let two = tracks.len() > 1;
    let todo: Vec<_> = tracks.into_iter().filter(|(k, _, _)| *k == TrackKind::System || room || !two).collect();
    if todo.is_empty() {
        return Ok(());
    }
    // Staged loading (D7): speech models out before speaker models come in.
    state.hub.unload_all();
    let default = crate::import::is_import(state, id).then(|| crate::import::generic_speaker(ui));
    let known = crate::voices::Known::load(state);
    known.reset(&state.db.lock().unwrap(), id)?;
    let mut found: Vec<(Speaker, Vec<f32>)> = Vec::new();
    let models = Models::load(&models_dir, threads(), 0.5).map_err(|e| anyhow!("speaker models: {e:#}"))?;
    for (kind, path, _) in todo {
        let samples = mra_asr::read_wav_16k(Path::new(&path))?;
        let secs = samples.len() as u64 / diarize::SR as u64;
        if secs < 2 {
            continue;
        }
        let t = std::time::Instant::now();
        let one = secs >= diarize::SINGLE_CHECK_MIN_SECS && matches!(models.single_speaker(&samples), Ok(Some(true)));
        let spans = if one {
            vec![Span { start: 0.0, end: secs as f32, speaker: 0 }]
        } else {
            models.diarize(&samples, 0)?
        };
        if spans.is_empty() {
            continue;
        }
        let cls = |b: &[f32]| models.gender(b);
        let cls_ref = models.has_tagger().then_some(&cls as &dyn Fn(&[f32]) -> Option<&'static str>);
        let infos = diarize::speaker_infos(&samples, &spans, cls_ref);
        let distinct = infos.len();
        // One voice keeps the track's own label (我 / 对方), now with a voice label.
        let name_of: HashMap<i32, String> = if distinct <= 1 && two {
            spans.iter().map(|s| (s.speaker, kind.label(ui).to_string())).collect()
        } else {
            names(&spans, prefix(kind, two, ui))
        };
        let voices: HashMap<i32, Vec<f32>> = if known.is_empty() {
            HashMap::new()
        } else {
            infos.iter().filter_map(|i| Some((i.index, models.voice(&clips(&samples, &spans, i.index))?))).collect()
        };
        let db = state.db.lock().unwrap();
        let segs: Vec<_> = db.segments(id)?.into_iter().filter(|s| s.track_kind == kind).collect();
        let utts: Vec<Utterance> = segs.iter().map(|s| Utterance { start_ms: s.start_ms, end_ms: s.end_ms }).collect();
        for (seg, sp) in segs.iter().zip(diarize::assign(&utts, &spans)) {
            store::set_segment_speaker(&db, seg.id, sp.and_then(|i| name_of.get(&i)).map(String::as_str).or(default))?;
        }
        let rows: Vec<Speaker> = infos
            .iter()
            .filter_map(|i| {
                Some(Speaker {
                    track: kind.as_str().into(),
                    idx: i.index as i64,
                    name: name_of.get(&i.index)?.clone(),
                    gender: if genders { i.gender.to_string() } else { String::new() },
                    pitch_hz: i.pitch_hz,
                    talk_ms: i.talk_ms,
                })
            })
            .collect();
        store::save_speakers(&db, id, kind.as_str(), &rows)?;
        found.extend(rows.into_iter().filter_map(|r| Some((r.clone(), voices.get(&(r.idx as i32))?.clone()))));
        tracing::info!(meeting = %id, track = kind.as_str(), audio_s = secs, speakers = distinct, secs = t.elapsed().as_secs_f32(), "diarization done");
    }
    if !found.is_empty() {
        let n = known.apply(&state.db.lock().unwrap(), id, &found)?;
        tracing::info!(meeting = %id, speakers = found.len(), recognised = n, "known voices");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_first_appearance() {
        let spans = [
            Span { start: 5.0, end: 6.0, speaker: 3 },
            Span { start: 1.0, end: 2.0, speaker: 7 },
            Span { start: 7.0, end: 8.0, speaker: 7 },
        ];
        let n = names(&spans, "对方");
        assert_eq!(n[&7], "对方1");
        assert_eq!(n[&3], "对方2");
    }

    #[test]
    fn threads_leave_a_core() {
        assert!(threads() >= 1);
    }
}
