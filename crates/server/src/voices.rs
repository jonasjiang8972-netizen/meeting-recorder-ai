//! Recognising people across meetings (PRD 5.15 W1). Off until the person
//! remembers someone; voiceprints are sealed with the server's key.

use crate::api::{bad, not_found, R};
use crate::state::Shared;
use anyhow::Result;
use axum::extract::{Path, State};
use axum::Json;
use mra_core::db::Db;
use mra_core::store::{self, Speaker};
use mra_core::voiceprint as vp;
use serde::Deserialize;
use serde_json::{json, Value};

const SETTING: &str = "voice_id";

fn enabled(db: &Db) -> bool {
    db.get_setting(SETTING).ok().flatten().as_deref() == Some("1")
}

/// Voiceprints of different embedding models cannot be compared. None: the
/// speaker models are not installed.
fn model_name(state: &Shared) -> Option<String> {
    #[cfg(feature = "local-asr")]
    return crate::diarize::embedding_file(&state.cfg.models_dir)?.file_name()?.to_str().map(str::to_string);
    #[cfg(not(feature = "local-asr"))]
    {
        let _ = state;
        None
    }
}

/// Known voices to compare a meeting with; empty when the feature is off.
#[derive(Clone)]
pub struct Known(Vec<(vp::Known, Vec<f32>)>);

impl Known {
    pub fn load(state: &Shared) -> Self {
        let Some(model) = model_name(state) else { return Known(vec![]) };
        let db = state.db.lock().unwrap();
        if !enabled(&db) {
            return Known(vec![]);
        }
        Known(vp::load(&db, &state.secret_key, &model).unwrap_or_else(|e| {
            tracing::warn!("voice recognition skipped: {e:#}");
            vec![]
        }))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn apply(&self, db: &Db, id: &str, found: &[(Speaker, Vec<f32>)]) -> Result<usize> {
        vp::apply(db, id, &self.0, found)
    }
}

pub async fn list(State(state): State<Shared>) -> R<Json<Value>> {
    let ready = state.cfg.diarization && model_name(&state).is_some();
    let db = state.db.lock().unwrap();
    Ok(Json(json!({"enabled": enabled(&db), "voices": vp::list(&db)?, "ready": ready})))
}

#[derive(Deserialize)]
pub struct Switch {
    enabled: bool,
}

/// Turns recognition on or off; stored voices stay until deleted.
pub async fn switch(State(state): State<Shared>, Json(s): Json<Switch>) -> R<Json<Value>> {
    state.db.lock().unwrap().set_setting(SETTING, if s.enabled { "1" } else { "0" })?;
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_one(State(state): State<Shared>, Path(vid): Path<String>) -> R<Json<Value>> {
    if vp::delete(&state.db.lock().unwrap(), Some(&vid))? == 0 {
        return Err(not_found());
    }
    Ok(Json(json!({"ok": true})))
}

pub async fn delete_all(State(state): State<Shared>) -> R<Json<Value>> {
    vp::delete(&state.db.lock().unwrap(), None)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct Remember {
    speaker: String,
    name: String,
    #[serde(default)]
    consent: bool,
}

/// Remembers the voice of `speaker` as `name` and renames the speaker.
pub async fn remember(State(state): State<Shared>, Path(id): Path<String>, Json(r): Json<Remember>) -> R<Json<Value>> {
    if !r.consent {
        return Err(bad("consent of the person is needed"));
    }
    let name = r.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(bad("name must be 1-40 characters"));
    }
    let model = model_name(&state).ok_or_else(|| bad("no_models: speaker models are not installed"))?;
    let (clips, ms) = speech_of(&state, &id, &r.speaker).await?;
    if clips.iter().all(Vec::is_empty) {
        return Err(bad("no_audio: the audio of this speaker is not available"));
    }
    let voice = embed(&state, clips).await?.ok_or_else(|| bad("too_short: not enough speech of this person"))?;
    let db = state.db.lock().unwrap();
    if name != r.speaker {
        store::rename_speaker(&db, &id, &r.speaker, name).map_err(|e| bad(e.to_string()))?;
    }
    // Named by hand now, whatever was recognised before.
    if let Some(s) = store::speakers(&db, &id)?.iter().find(|s| s.name == name) {
        vp::clear_match(&db, &id, &s.track, s.idx)?;
    }
    vp::save(&db, &state.secret_key, name, &model, &voice, ms)?;
    db.set_setting(SETTING, "1")?;
    Ok(Json(json!({"ok": true})))
}

#[cfg(feature = "local-asr")]
async fn embed(state: &Shared, clips: Vec<Vec<f32>>) -> Result<Option<Vec<f32>>> {
    let _one = state.heavy.lock().await;
    let st = state.clone();
    tokio::task::spawn_blocking(move || {
        let refs: Vec<&[f32]> = clips.iter().map(Vec::as_slice).collect();
        // The models of the job queue if they are in memory, else only the small one needed.
        let loaded = st.diar_cache.lock().unwrap().clone();
        match loaded {
            Some(m) => Ok(m.voice(&refs)),
            None => crate::diarize::voice(&st.cfg.models_dir, st.cfg.threads, &refs),
        }
    })
    .await?
}

#[cfg(not(feature = "local-asr"))]
async fn embed(_: &Shared, _: Vec<Vec<f32>>) -> Result<Option<Vec<f32>>> {
    anyhow::bail!("this build has no speaker models")
}

/// Speech beyond this does not make a voiceprint better.
const MAX_SPEECH: usize = 10 * 60 * crate::audio::SR as usize;

/// The speech of one speaker, cut from the kept audio by transcript line, and
/// how much of it (ms) the recording holds.
async fn speech_of(state: &Shared, id: &str, speaker: &str) -> R<(Vec<Vec<f32>>, i64)> {
    let (segs, tracks) = {
        let db = state.db.lock().unwrap();
        db.get_meeting(id)?.ok_or_else(not_found)?;
        (db.segments(id)?, db.tracks(id)?)
    };
    let (mut clips, mut total) = (Vec::new(), 0);
    for (kind, path, _) in tracks {
        let spans: Vec<(usize, usize)> = segs
            .iter()
            .filter(|s| s.track_kind == kind && s.speaker_id.as_deref() == Some(speaker))
            .map(|s| (at(s.start_ms), at(s.end_ms)))
            .collect();
        if spans.is_empty() || !std::path::Path::new(&path).is_file() {
            continue;
        }
        let all: usize = spans.iter().map(|s| s.1.saturating_sub(s.0)).sum();
        total += all as i64 * 1000 / crate::audio::SR as i64;
        clips.extend(crate::audio::decode_spans(std::path::Path::new(&path), &spread(&spans, all)).await?);
    }
    Ok((clips, total))
}

fn at(ms: i64) -> usize {
    (ms.max(0) as usize) * crate::audio::SR as usize / 1000
}

/// Every k-th stretch, so that at most about MAX_SPEECH remains.
fn spread(spans: &[(usize, usize)], total: usize) -> Vec<(usize, usize)> {
    spans.iter().copied().step_by(total.div_ceil(MAX_SPEECH).max(1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_speech_is_thinned_evenly() {
        let min = 60 * crate::audio::SR as usize;
        let spans: Vec<_> = (0..40).map(|i| (i * min, (i + 1) * min)).collect();
        assert_eq!(spread(&spans, 40 * min).len(), 10);
        assert_eq!(spread(&spans[..5], 5 * min).len(), 5);
    }
}
