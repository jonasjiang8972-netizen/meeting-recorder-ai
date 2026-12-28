//! Live captions and live translation while recording (PRD 5.8 T6).
//!
//! Only used when the user ticks it before recording starts. The browser
//! streams 16 kHz mono Int16 PCM over a WebSocket; per connection a Silero
//! VAD cuts sentences, each is recognized (local engine or cloud ASR) and
//! sent back, then translated with the user's LLM key if asked. The browser
//! keeps the results and uploads them with the recording, where they are
//! stored per meeting (`web_live_captions`). The full recording still goes
//! through the normal pipeline.

use crate::api::{bad, not_found, R};
use crate::config::AsrMode;
use crate::state::Shared;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::Json;
use futures::{SinkExt, StreamExt};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS web_live_captions (
    meeting_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    text TEXT NOT NULL,
    translation TEXT NOT NULL DEFAULT '',
    lang TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (meeting_id, seq)
);
"#;

/// Sentences waiting longer than this behind real time are dropped.
const MAX_LAG_MS: i64 = 15_000;
const SR: usize = 16_000;

#[derive(Deserialize)]
pub struct LiveQ {
    /// Target language for live translation; empty: captions only.
    #[serde(default)]
    lang: String,
}

pub async fn ws(ws: WebSocketUpgrade, State(state): State<Shared>, Query(q): Query<LiveQ>) -> Response {
    ws.on_upgrade(move |socket| session(state, socket, q.lang))
}

struct Seg {
    seq: usize,
    start_ms: i64,
    end_ms: i64,
    samples: Vec<f32>,
}

async fn session(state: Shared, socket: WebSocket, lang: String) {
    let (mut sink, mut stream) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Value>();
    let writer = tokio::spawn(async move {
        while let Some(v) = out_rx.recv().await {
            if sink.send(Message::Text(v.to_string().into())).await.is_err() {
                break;
            }
        }
    });

    let translate = !lang.is_empty() && mra_core::translate::target_name(&lang).is_some();
    if translate && state.llm_client().ok().flatten().is_none() {
        let _ = out_tx.send(json!({"type": "error", "message": "no AI key configured; captions only"}));
    }

    // VAD on its own thread (the detector is not Send); audio in, sentences out.
    let (audio_tx, audio_rx) = std::sync::mpsc::channel::<Option<Vec<f32>>>();
    let (seg_tx, mut seg_rx) = mpsc::channel::<Seg>(64);
    let vad_path = state.cfg.models_dir.join("silero_vad.onnx");
    let received_ms = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
    let vad_out = out_tx.clone();
    std::thread::spawn(move || {
        if let Err(e) = vad_loop(&vad_path, audio_rx, seg_tx) {
            let _ = vad_out.send(json!({"type": "error", "message": format!("live captions unavailable: {e:#}")}));
        }
    });

    // Recognition, then translation, each in order.
    let (tl_tx, mut tl_rx) = mpsc::unbounded_channel::<(usize, String)>();
    let st = state.clone();
    let out = out_tx.clone();
    let rx_ms = received_ms.clone();
    let asr_task = tokio::spawn(async move {
        #[cfg(feature = "local-asr")]
        let local = if st.cfg.asr == AsrMode::Local { crate::jobs::local_asr(&st).ok() } else { None };
        while let Some(seg) = seg_rx.recv().await {
            let now = rx_ms.load(std::sync::atomic::Ordering::Relaxed);
            if now - seg.end_ms > MAX_LAG_MS {
                let _ = out.send(json!({"type": "lag", "seq": seg.seq, "behind_ms": now - seg.end_ms}));
                continue;
            }
            let text = match st.cfg.asr {
                AsrMode::Cloud => crate::asr::transcribe_cloud(&st.cloud_asr_settings(), &seg.samples, &|_, _| {})
                    .await
                    .map(|u| u.into_iter().map(|x| x.text).collect::<Vec<_>>().join(" ")),
                AsrMode::Local => {
                    #[cfg(feature = "local-asr")]
                    {
                        match local.clone() {
                            Some(a) => {
                                let s = seg.samples;
                                tokio::task::spawn_blocking(move || a.recognize(&s).map(|r| r.0))
                                    .await
                                    .map_err(anyhow::Error::from)
                                    .and_then(|r| r)
                            }
                            None => Err(anyhow::anyhow!("speech models are not installed")),
                        }
                    }
                    #[cfg(not(feature = "local-asr"))]
                    {
                        Err(anyhow::anyhow!("this build has no local ASR"))
                    }
                }
            };
            match text {
                Ok(t) if !t.trim().is_empty() => {
                    let _ = out.send(json!({"type": "caption", "seq": seg.seq, "start_ms": seg.start_ms, "end_ms": seg.end_ms, "text": t}));
                    let _ = tl_tx.send((seg.seq, t));
                }
                Ok(_) => {}
                Err(e) => {
                    let _ = out.send(json!({"type": "error", "message": format!("{e:#}")}));
                }
            }
        }
    });

    let st = state.clone();
    let out = out_tx.clone();
    let tl_task = tokio::spawn(async move {
        let client = if translate { st.llm_recording("live", None).ok().flatten() } else { None };
        let model = st.llm_settings().summary_model;
        let mut ctx: Vec<mra_core::model::Segment> = Vec::new();
        while let Some((seq, text)) = tl_rx.recv().await {
            let Some(c) = &client else { continue };
            let seg = caption_segment(seq, &text);
            let mut got = String::new();
            let mut cb = |m: &std::collections::BTreeMap<i64, String>, _: usize, _: usize| -> anyhow::Result<()> {
                got = m.values().next().cloned().unwrap_or_default();
                Ok(())
            };
            let mut all = ctx.clone();
            all.push(seg.clone());
            match mra_core::translate::translate_segments(c, &model, &lang, &all, std::slice::from_ref(&seg), &mut cb).await {
                Ok(_) => {
                    let _ = out.send(json!({"type": "translation", "seq": seq, "text": got}));
                }
                Err(e) => {
                    let _ = out.send(json!({"type": "error", "seq": seq, "message": format!("translation failed: {e:#}")}));
                }
            }
            ctx.push(seg);
            if ctx.len() > 3 {
                ctx.remove(0);
            }
        }
    });

    // Audio in: binary Int16 LE frames; text {"type":"stop"} ends the session.
    let mut samples_in: i64 = 0;
    while let Some(Ok(msg)) = stream.next().await {
        match msg {
            Message::Binary(b) => {
                let pcm: Vec<f32> = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
                samples_in += pcm.len() as i64;
                received_ms.store(samples_in * 1000 / SR as i64, std::sync::atomic::Ordering::Relaxed);
                if audio_tx.send(Some(pcm)).is_err() {
                    break;
                }
            }
            Message::Text(t) if t.contains("\"stop\"") => break,
            Message::Close(_) => break,
            _ => {}
        }
    }
    let _ = audio_tx.send(None); // flush the VAD; its thread then ends
    let _ = asr_task.await;
    let _ = tl_task.await;
    let _ = out_tx.send(json!({"type": "done"}));
    drop(out_tx);
    let _ = writer.await;
}

fn caption_segment(seq: usize, text: &str) -> mra_core::model::Segment {
    mra_core::model::Segment {
        id: seq as i64,
        meeting_id: String::new(),
        line_no: seq as i64 + 1,
        track_kind: mra_core::model::TrackKind::Mic,
        speaker_id: None,
        start_ms: 0,
        end_ms: 0,
        lang: String::new(),
        text_raw: text.to_string(),
        text_final: text.to_string(),
        asr_engine: String::new(),
    }
}

#[cfg(feature = "local-asr")]
fn vad_loop(
    model: &std::path::Path,
    rx: std::sync::mpsc::Receiver<Option<Vec<f32>>>,
    tx: mpsc::Sender<Seg>,
) -> anyhow::Result<()> {
    use sherpa_onnx as so;
    if !model.is_file() {
        anyhow::bail!("silero_vad.onnx missing");
    }
    let cfg = so::VadModelConfig {
        silero_vad: so::SileroVadModelConfig {
            model: Some(model.to_string_lossy().into_owned()),
            threshold: 0.5,
            min_silence_duration: 0.5,
            min_speech_duration: 0.25,
            window_size: 512,
            // Short sentences keep captions moving during long monologues.
            max_speech_duration: 12.0,
        },
        sample_rate: SR as i32,
        num_threads: 1,
        provider: Some("cpu".into()),
        debug: false,
        ..Default::default()
    };
    let vad = so::VoiceActivityDetector::create(&cfg, 60.0).ok_or_else(|| anyhow::anyhow!("failed to load Silero VAD"))?;
    let mut pending: Vec<f32> = Vec::new();
    let mut seq = 0usize;
    let mut drain = |v: &so::VoiceActivityDetector| -> bool {
        while !v.is_empty() {
            if let Some(s) = v.front() {
                let start_ms = s.start().max(0) as i64 * 1000 / SR as i64;
                let samples = s.samples().to_vec();
                let end_ms = start_ms + samples.len() as i64 * 1000 / SR as i64;
                if tx.blocking_send(Seg { seq, start_ms, end_ms, samples }).is_err() {
                    return false;
                }
                seq += 1;
            }
            v.pop();
        }
        true
    };
    while let Ok(m) = rx.recv() {
        match m {
            Some(pcm) => {
                pending.extend_from_slice(&pcm);
                let whole = pending.len() / 512 * 512;
                // Exactly 512 samples per call: bigger buffers clip speech starts.
                for c in pending[..whole].chunks(512) {
                    vad.accept_waveform(c);
                    if !drain(&vad) {
                        return Ok(());
                    }
                }
                pending.drain(..whole);
            }
            None => break,
        }
    }
    vad.flush();
    drain(&vad);
    Ok(())
}

#[cfg(not(feature = "local-asr"))]
fn vad_loop(_: &std::path::Path, _: std::sync::mpsc::Receiver<Option<Vec<f32>>>, _: mpsc::Sender<Seg>) -> anyhow::Result<()> {
    anyhow::bail!("this build has no speech models")
}

/// One saved caption, as uploaded by the browser with the recording.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Caption {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    #[serde(default)]
    pub translation: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Upload {
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub captions: Vec<Caption>,
}

/// Stores the captions uploaded with a new meeting (bounded in size).
/// For a local-only meeting translations are dropped: they must not exist.
pub fn save(conn: &rusqlite::Connection, id: &str, json: &str, local_only: bool) -> anyhow::Result<usize> {
    let u: Upload = serde_json::from_str(json)?;
    let lang: String = u.lang.chars().take(16).collect();
    let mut n = 0;
    for (i, c) in u.captions.iter().take(20_000).enumerate() {
        conn.execute(
            "INSERT OR REPLACE INTO web_live_captions(meeting_id,seq,start_ms,end_ms,text,translation,lang) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                id,
                i as i64,
                c.start_ms.max(0),
                c.end_ms.max(0),
                c.text.chars().take(2000).collect::<String>(),
                if local_only { String::new() } else { c.translation.chars().take(4000).collect::<String>() },
                lang
            ],
        )?;
        n += 1;
    }
    Ok(n)
}

pub fn load(conn: &rusqlite::Connection, id: &str) -> rusqlite::Result<(String, Vec<Caption>)> {
    let mut st = conn.prepare("SELECT start_ms,end_ms,text,translation,lang FROM web_live_captions WHERE meeting_id=?1 ORDER BY seq")?;
    let mut lang = String::new();
    let rows = st
        .query_map([id], |r| {
            Ok((Caption { start_ms: r.get(0)?, end_ms: r.get(1)?, text: r.get(2)?, translation: r.get(3)? }, r.get::<_, String>(4)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let caps = rows
        .into_iter()
        .map(|(c, l)| {
            lang = l;
            c
        })
        .collect();
    Ok((lang, caps))
}

pub fn clear(conn: &rusqlite::Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM web_live_captions WHERE meeting_id=?1", [id]).map(|_| ())
}

pub fn size(conn: &rusqlite::Connection, id: &str) -> u64 {
    conn.query_row(
        "SELECT COALESCE(SUM(LENGTH(CAST(text AS BLOB))+LENGTH(CAST(translation AS BLOB))),0) FROM web_live_captions WHERE meeting_id=?1",
        [id],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0) as u64
}

fn fmt_ts(ms: i64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// GET /api/meetings/{id}/live-captions[?fmt=txt]
#[derive(Deserialize)]
pub struct CapQ {
    #[serde(default)]
    fmt: String,
}

/// Live captions as text (empty when there are none).
pub fn txt(state: &Shared, id: &str) -> anyhow::Result<String> {
    let (_, caps) = load(&state.db.lock().unwrap().conn, id)?;
    let mut s = String::new();
    for c in &caps {
        s.push_str(&format!("[{}] {}\n", fmt_ts(c.start_ms), c.text));
        if !c.translation.is_empty() {
            s.push_str(&format!("           ↳ {}\n", c.translation));
        }
    }
    Ok(s)
}

pub async fn get(State(state): State<Shared>, Path(id): Path<String>, Query(q): Query<CapQ>) -> R<Response> {
    let db = state.db.lock().unwrap();
    let m = db.get_meeting(&id)?.ok_or_else(not_found)?;
    let (lang, caps) = load(&db.conn, &id)?;
    drop(db);
    if q.fmt == "txt" {
        let s = txt(&state, &id)?;
        let name = format!("{}_live.txt", mra_core::export::archive_name(&m));
        let enc: String = name
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect();
        return Ok(Response::builder()
            .header(axum::http::header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .header(axum::http::header::CONTENT_DISPOSITION, format!("attachment; filename=\"live.txt\"; filename*=UTF-8''{enc}"))
            .body(axum::body::Body::from(s))?);
    }
    if q.fmt.is_empty() || q.fmt == "json" {
        return Ok(axum::response::IntoResponse::into_response(Json(json!({"lang": lang, "captions": caps}))));
    }
    Err(bad("fmt must be json or txt"))
}
