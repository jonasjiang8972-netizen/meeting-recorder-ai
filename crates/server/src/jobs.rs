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
use mra_core::model::{MeetingStatus, TrackKind, UiLang};
use mra_core::pipeline::{self, PipelineOptions};
use mra_core::store::Speaker;
use mra_core::voiceprint;
use rusqlite::params;
use std::collections::HashMap;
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
        let _ = state.db.lock().unwrap().conn.execute(
            "UPDATE web_meta SET timings=json_set(COALESCE(NULLIF(timings,''),'{}'),'$.total',?2) WHERE meeting_id=?1",
            params![id, (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0],
        );
        tracing::info!(meeting = %id, secs = t0.elapsed().as_secs_f32(), ok = r.is_ok(), "job end");
        #[cfg(feature = "local-asr")]
        if state.cfg.profile == Profile::Lite && !state.cfg.keep_models {
            // MRA_KEEP_MODELS=off: give the memory back between jobs.
            *state.asr_cache.lock().unwrap() = None;
            *state.diar_cache.lock().unwrap() = None;
            #[cfg(target_os = "linux")]
            // SAFETY: malloc_trim only releases free heap pages to the OS.
            unsafe {
                libc::malloc_trim(0);
            }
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

/// Speaker models, loaded once and kept (unless MRA_KEEP_MODELS=off in lite).
#[cfg(feature = "local-asr")]
pub(crate) fn diar_models(state: &Shared) -> Result<Arc<crate::diarize::Models>> {
    let mut c = state.diar_cache.lock().unwrap();
    if let Some(m) = c.clone() {
        return Ok(m);
    }
    let m = Arc::new(crate::diarize::Models::load(&state.cfg.models_dir, state.cfg.threads, state.cfg.diarization_shift)?);
    *c = Some(m.clone());
    Ok(m)
}

#[cfg(feature = "local-asr")]
pub(crate) fn local_asr(state: &Shared) -> Result<Arc<asr::local::LocalAsr>> {
    // Held while loading, so a job and the start-up preload never load twice.
    let mut cache = state.asr_cache.lock().unwrap();
    if let Some(a) = cache.clone() {
        return Ok(a);
    }
    // Lite only downloads the core pack (Qwen3-ASR alone would need ~1.5 GB),
    // so routing stays on SenseVoice there.
    let a = Arc::new(asr::local::LocalAsr::load(&state.cfg.models_dir, state.cfg.threads)?);
    *cache = Some(a.clone());
    Ok(a)
}

/// Who speaks when on one track, and the voices of those speakers (only when
/// there are known voices to compare them with).
struct Diarized {
    spans: Vec<crate::diarize::Span>,
    infos: Vec<crate::diarize::SpeakerInfo>,
    voices: HashMap<i32, Vec<f32>>,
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
    let mut speaker_rows: Vec<Speaker> = Vec::new();
    let mut found: Vec<(Speaker, Vec<f32>)> = Vec::new();
    let known = crate::voices::Known::load(state);
    let mut next_speaker = 1usize;
    let mut duration_ms = 0i64;
    let mut timings: Vec<(String, f32)> = Vec::new();

    for (kind, path, _) in tracks.iter() {
        let stage = format!("asr:{}", kind.as_str());
        state.set_progress(id, &stage, 0, 1);
        let samples = Arc::new(audio::decode_16k_mono(std::path::Path::new(path)).await?);
        let secs = samples.len() as u64 / audio::SR as u64;
        if secs > state.cfg.max_minutes as u64 * 60 {
            bail!("recording is {} min, limit is {} min (MRA_MAX_MINUTES)", secs / 60, state.cfg.max_minutes);
        }
        duration_ms = duration_ms.max(secs as i64 * 1000);

        // 1. Diarization first (light models; also used with cloud ASR), so local
        //    ASR can run per speaker turn and every line has exactly one speaker.
        #[cfg_attr(not(feature = "local-asr"), allow(unused_mut))]
        let mut diar: Option<Diarized> = None;
        #[cfg(feature = "local-asr")]
        if state.cfg.diarization {
            state.set_progress(id, &format!("diarize:{}", kind.as_str()), 0, 1);
            let s = samples.clone();
            let st = state.clone();
            let compare = !known.is_empty();
            let n = if *kind == TrackKind::Mic && two_tracks { 0 } else { num_speakers };
            let t_d = std::time::Instant::now();
            let res = tokio::task::spawn_blocking(move || {
                let models = diar_models(&st)?;
                // One speaker (chosen at upload, or detected on a long recording):
                // skip diarization, the slowest step on a small server.
                let one = n == 1
                    || (n == 0
                        && secs >= crate::diarize::SINGLE_CHECK_MIN_SECS
                        && matches!(models.single_speaker(&s), Ok(Some(true))));
                let spans = if one {
                    vec![crate::diarize::Span { start: 0.0, end: s.len() as f32 / audio::SR as f32, speaker: 0 }]
                } else {
                    models.diarize(&s, n)?
                };
                let cls = |b: &[f32]| models.gender(b);
                let cls_ref = models.has_tagger().then_some(&cls as &dyn Fn(&[f32]) -> Option<&'static str>);
                let infos = crate::diarize::speaker_infos(&s, &spans, cls_ref);
                let voices = if compare {
                    infos.iter().filter_map(|i| Some((i.index, models.voice(&crate::diarize::clips(&s, &spans, i.index))?))).collect()
                } else {
                    HashMap::new()
                };
                anyhow::Ok(Diarized { spans, infos, voices })
            })
            .await?;
            let d_s = t_d.elapsed().as_secs_f32();
            timings.push((format!("diarize:{}", kind.as_str()), d_s));
            tracing::info!(meeting = %id, track = kind.as_str(), audio_s = secs, diarize_s = d_s, "diarization done");
            match res {
                Ok(v) if !v.spans.is_empty() => diar = Some(v),
                Ok(_) => {}
                Err(e) => tracing::warn!("diarization skipped: {e:#}"),
            }
        }

        // 2. Speech recognition.
        state.set_progress(id, &stage, 0, 1);
        let st = state.clone();
        let idc = id.to_string();
        let stage_c = stage.clone();
        let progress = move |d: usize, t: usize| st.set_progress(&idc, &stage_c, d, t);
        let t_asr = std::time::Instant::now();
        let (utts, spk_idx): (Vec<Utterance>, Vec<Option<i32>>) = match state.cfg.asr {
            AsrMode::Cloud => {
                let u = asr::transcribe_cloud(&state.cloud_asr_settings(), &samples, &progress).await?;
                let idx = match &diar {
                    Some(d) => {
                        let times: Vec<_> = u.iter().map(|u| crate::diarize::Utterance { start_ms: u.start_ms, end_ms: u.end_ms }).collect();
                        crate::diarize::assign(&times, &d.spans)
                    }
                    None => vec![None; u.len()],
                };
                (u, idx)
            }
            AsrMode::Local => {
                #[cfg(feature = "local-asr")]
                {
                    let a = local_asr(state)?;
                    let s = samples.clone();
                    let regions = match &diar {
                        Some(d) => crate::diarize::regions(&d.spans, s.len(), audio::SR),
                        None => vec![crate::diarize::Region { start: 0, end: s.len(), speaker: None }],
                    };
                    tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
                        let total = s.len();
                        let mut utts = Vec::new();
                        let mut idx = Vec::new();
                        for r in &regions {
                            let off = r.start as i64 * 1000 / audio::SR as i64;
                            let noop = |_: usize, _: usize| {};
                            for mut u in a.transcribe(&s[r.start..r.end], &noop)? {
                                // Outside every speaker turn, 1-2 character results are
                                // noise or music read as words ("I.", "嗯").
                                if r.speaker.is_none() && meaningful_chars(&u.text) < 3 {
                                    continue;
                                }
                                u.start_ms += off;
                                u.end_ms += off;
                                utts.push(u);
                                idx.push(r.speaker);
                            }
                            progress(r.end, total);
                        }
                        Ok((utts, idx))
                    })
                    .await??
                }
                #[cfg(not(feature = "local-asr"))]
                {
                    bail!("this build has no local ASR; set MRA_ASR=cloud")
                }
            }
        };
        let a_s = t_asr.elapsed().as_secs_f32();
        timings.push((stage.clone(), a_s));
        tracing::info!(meeting = %id, track = kind.as_str(), audio_s = secs, asr_s = a_s, utterances = utts.len(), "asr done");

        // 3. Speaker names in order of first appearance.
        let mut speakers: Vec<Option<String>> = vec![None; utts.len()];
        if let Some(d) = &mut diar {
            let mut order: Vec<i32> = Vec::new();
            for a in spk_idx.iter().flatten() {
                if !order.contains(a) {
                    order.push(*a);
                }
            }
            let mut names = HashMap::new();
            for idx in &order {
                let name = if two_tracks && *kind == TrackKind::Mic && order.len() == 1 {
                    kind.label(ui).to_string()
                } else {
                    let n = speaker_label(ui, next_speaker);
                    next_speaker += 1;
                    n
                };
                let info = d.infos.iter().find(|i| i.index == *idx);
                let row = Speaker {
                    track: kind.as_str().to_string(),
                    idx: *idx as i64,
                    name: name.clone(),
                    gender: info.map(|i| i.gender.to_string()).unwrap_or_default(),
                    pitch_hz: info.and_then(|i| i.pitch_hz),
                    talk_ms: info.map(|i| i.talk_ms).unwrap_or(0),
                };
                if let Some(v) = d.voices.remove(idx) {
                    found.push((row.clone(), v));
                }
                speaker_rows.push(row);
                names.insert(*idx, name);
            }
            speakers = spk_idx.iter().map(|a| a.and_then(|a| names.get(&a).cloned())).collect();
        }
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
    for r in &speaker_rows {
        tx.execute(
            "INSERT INTO web_speakers(meeting_id,track,idx,name,gender,pitch_hz,talk_ms) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id, r.track, r.idx, r.name, r.gender, r.pitch_hz, r.talk_ms],
        )?;
    }
    let lang = dominant_lang(rows.iter().map(|r| &r.1));
    let tm: serde_json::Map<String, serde_json::Value> =
        timings.iter().map(|(k, v)| (k.clone(), serde_json::json!((*v as f64 * 10.0).round() / 10.0))).collect();
    tx.execute(
        "INSERT INTO web_meta(meeting_id,language,timings) VALUES(?1,?2,?3)
         ON CONFLICT(meeting_id) DO UPDATE SET language=excluded.language, timings=excluded.timings, error=''",
        params![id, lang, serde_json::Value::Object(tm).to_string()],
    )?;
    tx.execute("UPDATE meetings SET duration_ms=?2 WHERE id=?1", params![id, duration_ms])?;
    tx.commit()?;
    voiceprint::reset_matches(&db, id)?;
    if !found.is_empty() {
        // A recognition problem must not cost the transcript.
        match known.apply(&db, id, &found) {
            Ok(n) => tracing::info!(meeting = %id, speakers = found.len(), recognised = n, "known voices"),
            Err(e) => tracing::warn!(meeting = %id, "voice recognition: {e:#}"),
        }
    }

    let tracks = db.tracks(id)?;
    drop(db);
    store_audio(state, id, &tracks).await;
    Ok(())
}

/// After transcription: keep a compact Opus copy (playback, re-transcription)
/// or delete the audio, per the "keep audio" preference. Failures only log:
/// the transcript is already saved.
async fn store_audio(state: &Shared, id: &str, tracks: &[(TrackKind, String, u32)]) {
    let prefs = state.prefs();
    for (kind, path, _) in tracks {
        let p = std::path::Path::new(path);
        if !p.is_file() {
            continue;
        }
        if !prefs.keep_audio {
            let _ = std::fs::remove_file(p);
            continue;
        }
        if path.ends_with(".opus.ogg") {
            continue;
        }
        let out = p.with_file_name(format!("{}.opus.ogg", kind.as_str()));
        match audio::to_opus(p, &out, prefs.audio_kbps).await {
            Ok(()) => {
                let db = state.db.lock().unwrap();
                let ok = db.conn.execute(
                    "UPDATE tracks SET file_path=?3, codec='opus' WHERE meeting_id=?1 AND file_path=?2",
                    params![id, path, out.to_string_lossy()],
                );
                if ok.is_ok() {
                    let _ = std::fs::remove_file(p);
                }
            }
            Err(e) => tracing::warn!(meeting = %id, "audio compression failed, keeping original: {e:#}"),
        }
    }
}

fn meaningful_chars(t: &str) -> usize {
    t.chars().filter(|c| c.is_alphanumeric()).count()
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
    let client = state.llm_recording("pipeline", Some(id))?;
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
    // PRD 5.9: the AI pass of the meeting's template replaces the plain
    // summary; with auto-generation off only refine runs.
    let mut template = {
        let d = db.lock().unwrap();
        let tid = d.get_meeting(id)?.and_then(|m| m.template_id).unwrap_or_else(|| mra_core::ai::DEFAULT_TEMPLATE.into());
        mra_core::ai::template(&d, &tid)?
    };
    if !crate::ai::auto_enabled(state) {
        template.sections.clear();
    }
    // PRD 5.10 B3: the server's glossary feeds refine and dictionary fixes.
    let glossary = crate::insight::glossary(state);
    mra_core::ai::process_meeting(&db, client_ref, id, glossary.as_ref(), &opt, template, progress).await?;
    Ok(())
}
