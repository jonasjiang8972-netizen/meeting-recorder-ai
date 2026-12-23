//! Recognising people across meetings (PRD 5.13 V1, F-19). Off until the
//! person remembers someone; voiceprints are encrypted with a keychain key.

use crate::keychain;
use crate::state::AppState;
use anyhow::{anyhow, ensure, Result};
use base64::Engine;
use mra_asr::diarize;
use mra_core::store::{self, Speaker};
use mra_core::voiceprint as vp;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

const KEY_REF: &str = "voiceprint-key";
const SETTING: &str = "voice_id";
const SR: i64 = diarize::SR as i64;

fn read_key() -> Result<Option<vp::Key>> {
    let Some(s) = keychain::get(KEY_REF)? else { return Ok(None) };
    let v = base64::engine::general_purpose::STANDARD.decode(s)?;
    Ok(Some(v.try_into().map_err(|_| anyhow!("damaged voiceprint key"))?))
}

fn key_or_new() -> Result<vp::Key> {
    if let Some(k) = read_key()? {
        return Ok(k);
    }
    let k = vp::new_key();
    keychain::set(KEY_REF, &base64::engine::general_purpose::STANDARD.encode(k))?;
    Ok(k)
}

/// Voiceprints of different embedding models cannot be compared.
fn model_name(models_dir: &Path) -> Option<String> {
    diarize::embedding_file(models_dir)?.file_name()?.to_str().map(str::to_string)
}

/// Known voices to compare a meeting with; empty when the feature is off.
pub struct Known(Vec<(vp::Known, Vec<f32>)>);

impl Known {
    pub fn load(state: &AppState) -> Self {
        let read = || -> Result<Vec<(vp::Known, Vec<f32>)>> {
            // No keychain access unless there is something to decrypt.
            if state.setting(SETTING).as_deref() != Some("1") || vp::list(&state.db.lock().unwrap())?.is_empty() {
                return Ok(vec![]);
            }
            let Some(model) = model_name(&state.data_dir.join("models")) else { return Ok(vec![]) };
            let key = read_key()?.ok_or_else(|| anyhow!("the voiceprint key is missing from the keychain"))?;
            vp::load(&state.db.lock().unwrap(), &key, &model)
        };
        Known(read().unwrap_or_else(|e| {
            tracing::warn!("voice recognition skipped: {e:#}");
            vec![]
        }))
    }

    /// Forgets earlier recognition results; speakers are numbered anew.
    pub fn reset(&self, db: &mra_core::db::Db, id: &str) -> Result<()> {
        for (track, idx, _) in vp::matches(db, id)? {
            vp::clear_match(db, id, &track, idx)?;
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Names the meeting's speakers that match a known voice.
    pub fn apply(&self, db: &mra_core::db::Db, id: &str, found: &[(Speaker, Vec<f32>)]) -> Result<usize> {
        let speakers: Vec<Vec<f32>> = found.iter().map(|f| f.1.clone()).collect();
        let known: Vec<Vec<f32>> = self.0.iter().map(|k| k.1.clone()).collect();
        let mut n = 0;
        for (s, k, score) in vp::match_speakers(&speakers, &known) {
            let (sp, who) = (&found[s].0, &self.0[k].0);
            // Fails if someone in this meeting already has the name; then it stays as it is.
            if store::rename_speaker(db, id, &sp.name, &who.name).is_ok() {
                vp::save_match(db, id, &sp.track, sp.idx, &who.id, score)?;
                n += 1;
            }
        }
        Ok(n)
    }
}

/// The speech of one speaker, cut from the meeting's audio by transcript line.
fn speech_of(state: &AppState, id: &str, speaker: &str) -> Result<Vec<Vec<f32>>> {
    let (segs, tracks) = {
        let db = state.db.lock().unwrap();
        (db.segments(id)?, db.tracks(id)?)
    };
    let mut clips = Vec::new();
    for (kind, path, _) in tracks {
        let spans: Vec<(i64, i64)> = segs
            .iter()
            .filter(|s| s.track_kind == kind && s.speaker_id.as_deref() == Some(speaker))
            .map(|s| (s.start_ms * SR / 1000, s.end_ms * SR / 1000))
            .collect();
        if spans.is_empty() || !Path::new(&path).is_file() {
            continue;
        }
        let all = mra_asr::read_wav_16k(Path::new(&path))?;
        clips.extend(spans.iter().map(|(a, b)| all[(*a as usize).min(all.len())..(*b as usize).min(all.len())].to_vec()));
    }
    Ok(clips)
}

/// Remembers the voice of `speaker` as `name` and renames the speaker.
#[tauri::command(async)]
pub fn voice_remember(state: State<AppState>, id: String, speaker: String, name: String, consent: bool) -> CmdResult<()> {
    let run = || -> Result<()> {
        ensure!(consent, "consent of the person is needed");
        let name = name.trim();
        ensure!(!name.is_empty() && name.chars().count() <= 40, "name must be 1-40 characters");
        let models_dir = state.data_dir.join("models");
        let model = model_name(&models_dir).ok_or_else(|| anyhow!("speaker models are not installed"))?;
        let clips = speech_of(&state, &id, &speaker)?;
        ensure!(!clips.is_empty(), "no_audio: the audio of this speaker is not available");
        let refs: Vec<&[f32]> = clips.iter().map(Vec::as_slice).collect();
        let voice = diarize::voice(&models_dir, crate::speakers::threads(), &refs)?.ok_or_else(|| anyhow!("too_short: not enough speech of this person"))?;
        let ms = clips.iter().map(|c| c.len() as i64 * 1000 / SR).sum();
        let key = key_or_new()?;
        let db = state.db.lock().unwrap();
        if name != speaker {
            store::rename_speaker(&db, &id, &speaker, name)?;
        }
        // Named by hand now, whatever was recognised before.
        if let Some(s) = store::speakers(&db, &id)?.iter().find(|s| s.name == name) {
            vp::clear_match(&db, &id, &s.track, s.idx)?;
        }
        vp::save(&db, &key, name, &model, &voice, ms)?;
        db.set_setting(SETTING, "1")
    };
    run().map_err(err)
}

#[tauri::command(async)]
pub fn voices_list(state: State<AppState>) -> CmdResult<Value> {
    let on = state.setting(SETTING).as_deref() == Some("1");
    let v = vp::list(&state.db.lock().unwrap()).map_err(err)?;
    Ok(json!({"enabled": on, "voices": v, "models": crate::speakers::installed(&state.data_dir.join("models"))}))
}

/// Deletes one voiceprint, or all of them (then the key goes too).
#[tauri::command(async)]
pub fn voices_delete(state: State<AppState>, id: Option<String>) -> CmdResult<()> {
    vp::delete(&state.db.lock().unwrap(), id.as_deref()).map_err(err)?;
    if id.is_none() {
        keychain::delete(KEY_REF).map_err(err)?;
    }
    Ok(())
}

/// Which speakers of a meeting were named automatically: name -> score.
#[tauri::command(async)]
pub fn voice_matches(state: State<AppState>, id: String) -> CmdResult<BTreeMap<String, f32>> {
    let db = state.db.lock().unwrap();
    let sp = store::speakers(&db, &id).map_err(err)?;
    Ok(vp::matches(&db, &id)
        .map_err(err)?
        .into_iter()
        .filter_map(|(t, i, score)| Some((sp.iter().find(|s| s.track == t && s.idx == i)?.name.clone(), score)))
        .collect())
}
