//! Background job worker. One meeting at a time (a 1 vCPU server cannot do
//! better, and a bigger one gives the threads to the ASR engine instead).
//!
//! Stages: decode → ASR → diarization → segments → mra-core pipeline
//! (glossary, offline analysis, then BYOK refine + minutes if allowed).

use crate::asr::{self, Utterance};
use crate::audio;
use crate::config::{AsrMode, Profile};
use crate::state::Shared;
use anyhow::{bail, Result};
use mra_core::model::{MeetingStatus, Segment, TrackKind, UiLang};
use mra_core::pipeline::{self, PipelineOptions};
use rusqlite::params;
use std::sync::Arc;

pub async fn worker(state: Shared, mut rx: tokio::sync::mpsc::UnboundedReceiver<String>) {
    while let Some(id) = rx.recv().await {
        tracing::info!(meeting = %id, "job start");
        let t0 = std::time::Instant::now();
        let r = run(&state, &id).await;
        if let Err(e) = &r {
            tracing::error!(meeting = %id, "job failed: {e:#}");
            let db = state.db.lock().unwrap();
            let _ = db.update_meeting_status(&id, MeetingStatus::Failed);
            let _ = db.conn.execute(
                "INSERT INTO web_meta(meeting_id,error) VALUES(?1,?2) ON CONFLICT(meeting_id) DO UPDATE SET error=excluded.error",
                params![id, format!("{e:#}")],
            );
        }
        state.progress.lock().unwrap().remove(&id);
        tracing::info!(meeting = %id, secs = t0.elapsed().as_secs_f32(), ok = r.is_ok(), "job end");
        #[cfg(feature = "local-asr")]
        if state.cfg.profile == Profile::Lite {
            // Lite: give the memory back between jobs.
            *state.asr_cache.lock().unwrap() = None;
        }
    }
}

/// Re-queues meetings interrupted by a restart.
pub fn resume_unfinished(state: &Shared) -> Result<()> {
    let ids = state.db.lock().unwrap().unfinished_meetings()?;
    for id in ids {
        let _ = state.jobs.send(id);
    }
    Ok(())
}

async fn run(state: &Shared, id: &str) -> Result<()> {
    let has_segments = !state.db.lock().unwrap().segments(id)?.is_empty();
    if !has_segments {
        transcribe(state, id).await?;
    }
    summarize(state, id).await
}

fn speaker_label(ui: UiLang, n: usize) -> String {
    match ui {
        UiLang::Zh => format!("说话人{n}"),
        UiLang::Ja => format!("話者{n}"),
        UiLang::En => format!("Speaker {n}"),
    }
}

#[cfg(feature = "local-asr")]
fn local_asr(state: &Shared) -> Result<Arc<asr::local::LocalAsr>> {
    if let Some(a) = state.asr_cache.lock().unwrap().clone() {
        return Ok(a);
    }
    // Lite keeps to the core pack: Qwen3-ASR alone would need ~1.5 GB.
    let allowed: &[&str] = match state.cfg.profile {
        Profile::Lite => &["core"],
        Profile::Full => &[],
    };
    let a = Arc::new(asr::local::LocalAsr::load(&state.cfg.models_dir, state.cfg.threads, allowed)?);
    *state.asr_cache.lock().unwrap() = Some(a.clone());
    Ok(a)
}

async fn transcribe(state: &Shared, id: &str) -> Result<()> {
    let (tracks, num_speakers) = {
        let db = state.db.lock().unwrap();
        db.update_meeting_status(id, MeetingStatus::Transcribing)?;
        let n: i32 = db
            .conn
            .query_row("SELECT num_speakers FROM web_meta WHERE meeting_id=?1", [id], |r| r.get(0))
            .unwrap_or(0);
        (db.tracks(id)?, n)
    };
    if tracks.is_empty() {
        bail!("no audio uploaded");
    }
    let ui = state.ui_lang();
    let two_tracks = tracks.len() > 1;
    let mut rows: Vec<(TrackKind, Utterance, Option<String>)> = Vec::new();
    let mut speaker_rows: Vec<(String, i32, String, String, Option<f32>, i64)> = Vec::new();
    let mut next_speaker = 1usize;
    let mut duration_ms = 0i64;

    for (ti, (kind, path, _)) in tracks.iter().enumerate() {
        let stage = format!("asr:{}", kind.as_str());
        state.set_progress(id, &stage, 0, 1);
        let samples = Arc::new(audio::decode_16k_mono(std::path::Path::new(path)).await?);
        let secs = samples.len() as u64 / audio::SR as u64;
        if secs > state.cfg.max_minutes as u64 * 60 {
            bail!("recording is {} min, limit is {} min (MRA_MAX_MINUTES)", secs / 60, state.cfg.max_minutes);
        }
        duration_ms = duration_ms.max(secs as i64 * 1000);

        let st = state.clone();
        let idc = id.to_string();
        let stage_c = stage.clone();
        let progress = move |d: usize, t: usize| st.set_progress(&idc, &stage_c, d, t);
        let utts: Vec<Utterance> = match state.cfg.asr {
            AsrMode::Cloud => asr::transcribe_cloud(&state.cloud_asr_settings(), &samples, &progress).await?,
            AsrMode::Local => {
                #[cfg(feature = "local-asr")]
                {
                    let a = local_asr(state)?;
                    let s = samples.clone();
                    tokio::task::spawn_blocking(move || a.transcribe(&s, &progress)).await??
                }
                #[cfg(not(feature = "local-asr"))]
                {
                    bail!("this build has no local ASR; set MRA_ASR=cloud")
                }
            }
        };

        // Diarization (optional; light models, also used in cloud-ASR mode).
        let mut speakers: Vec<Option<String>> = vec![None; utts.len()];
        #[cfg(feature = "local-asr")]
        if state.cfg.diarization && !utts.is_empty() {
            state.set_progress(id, &format!("diarize:{}", kind.as_str()), 0, 1);
            let s = samples.clone();
            let dir = state.cfg.models_dir.clone();
            let threads = state.cfg.threads;
            let n = if *kind == TrackKind::Mic && two_tracks { 0 } else { num_speakers };
            let res = tokio::task::spawn_blocking(move || {
                let spans = crate::diarize::run(&dir, threads, &s, n)?;
                let cls = crate::diarize::gender_classifier(&dir, threads);
                let cls_ref = cls.as_ref().map(|c| c as &dyn Fn(&[f32]) -> Option<&'static str>);
                let infos = crate::diarize::speaker_infos(&s, &spans, cls_ref);
                anyhow::Ok((spans, infos))
            })
            .await?;
            match res {
                Ok((spans, infos)) => {
                    let assigned = crate::diarize::assign(&utts, &spans);
                    // Number speakers in order of first appearance.
                    let mut order: Vec<i32> = Vec::new();
                    for a in assigned.iter().flatten() {
                        if !order.contains(a) {
                            order.push(*a);
                        }
                    }
                    let mut names = std::collections::HashMap::new();
                    for idx in &order {
                        let name = if two_tracks && *kind == TrackKind::Mic && order.len() == 1 {
                            kind.label(ui).to_string()
                        } else {
                            let n = speaker_label(ui, next_speaker);
                            next_speaker += 1;
                            n
                        };
                        let info = infos.iter().find(|i| i.index == *idx);
                        speaker_rows.push((
                            kind.as_str().to_string(),
                            *idx,
                            name.clone(),
                            info.map(|i| i.gender.to_string()).unwrap_or_default(),
                            info.and_then(|i| i.pitch_hz),
                            info.map(|i| i.talk_ms).unwrap_or(0),
                        ));
                        names.insert(*idx, name);
                    }
                    speakers = assigned.iter().map(|a| a.and_then(|a| names.get(&a).cloned())).collect();
                }
                Err(e) => tracing::warn!("diarization skipped: {e:#}"),
            }
        }
        let _ = (ti, num_speakers, two_tracks, &mut next_speaker, &mut speaker_rows);
        rows.extend(utts.into_iter().zip(speakers).map(|(u, s)| (*kind, u, s)));
        // `samples` dropped here: at most one decoded track in memory at a time.
    }

    rows.sort_by_key(|r| r.1.start_ms);
    let mut db = state.db.lock().unwrap();
    let tx = db.conn.transaction()?;
    for (kind, u, spk) in &rows {
        let line: i64 = tx.query_row("SELECT COALESCE(MAX(line_no),0)+1 FROM segments WHERE meeting_id=?1", [id], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO segments(meeting_id,line_no,track_kind,speaker_id,start_ms,end_ms,lang,text_raw,text_final,asr_engine)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?8,?9)",
            params![id, line, kind.as_str(), spk, u.start_ms, u.end_ms, u.lang, u.text, u.engine],
        )?;
    }
    tx.execute("DELETE FROM web_speakers WHERE meeting_id=?1", [id])?;
    for (track, idx, name, gender, pitch, talk) in &speaker_rows {
        tx.execute(
            "INSERT INTO web_speakers(meeting_id,track,idx,name,gender,pitch_hz,talk_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id, track, idx, name, gender, pitch, talk],
        )?;
    }
    let lang = dominant_lang(rows.iter().map(|r| &r.1));
    tx.execute(
        "INSERT INTO web_meta(meeting_id,language) VALUES(?1,?2) ON CONFLICT(meeting_id) DO UPDATE SET language=excluded.language, error=''",
        params![id, lang],
    )?;
    tx.execute("UPDATE meetings SET duration_ms=?2 WHERE id=?1", params![id, duration_ms])?;
    tx.commit()?;
    let _ = Segment::clone; // keep the model type in scope for readers

    if !state.cfg.keep_audio {
        for (_, path, _) in db.tracks(id)? {
            let _ = std::fs::remove_file(&path);
        }
    }
    drop(db);
    Ok(())
}

fn dominant_lang<'a>(u: impl Iterator<Item = &'a Utterance>) -> String {
    let mut m = std::collections::HashMap::<&str, usize>::new();
    for x in u {
        if !x.lang.is_empty() {
            *m.entry(x.lang.as_str()).or_default() += x.text.chars().count();
        }
    }
    m.into_iter().max_by_key(|x| x.1).map(|x| x.0.to_string()).unwrap_or_default()
}

async fn summarize(state: &Shared, id: &str) -> Result<()> {
    let client = state.llm_client()?;
    let s = state.llm_settings();
    let opt = PipelineOptions {
        ui_lang: state.ui_lang(),
        refine_model: s.refine_model.clone(),
        summary_model: s.summary_model.clone(),
        concurrency: if state.cfg.profile == Profile::Lite { 2 } else { 4 },
        ..Default::default()
    };
    let st = state.clone();
    let idc = id.to_string();
    let progress: pipeline::Progress = Arc::new(move |stage: &str, d, t| st.set_progress(&idc, stage, d, t));
    let client_ref = client.as_ref().map(|c| c as &dyn mra_core::llm::LlmClient);
    let db = state.db.clone();
    pipeline::process_meeting(&db, client_ref, id, None, &opt, progress).await?;
    Ok(())
}
