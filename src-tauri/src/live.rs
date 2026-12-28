//! Live captions and live translation during recording (PRD 5.8 T6, 5.11 D3).
//!
//! Desktop already shows each sentence as a draft line while recording. When
//! the person ticks "live captions" before recording, every sentence is also
//! saved as a caption; with a target language (and a cloud-allowed meeting)
//! each sentence is sent, as text only, to the AI model and the translation
//! is shown under the line and saved with the caption.

use crate::recorder::{Emit, RecEvent};
use crate::state::AppState;
use mra_core::model::Segment;
use mra_core::store::{self, Caption};
use serde::Serialize;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, Runtime};

#[derive(Serialize, Clone)]
pub struct CaptionTranslation {
    meeting_id: String,
    segment_id: i64,
    seq: i64,
    text: String,
    error: Option<String>,
}

/// Wraps the recorder's event sink so new sentences become captions.
/// `lang`: target language to translate into, None for captions only.
pub fn wrap<R: Runtime>(app: &AppHandle<R>, meeting_id: &str, lang: Option<String>, local_only: bool, inner: Emit) -> Emit {
    let lang = if local_only { None } else { lang.filter(|l| mra_core::translate::target_name(l).is_some()) };
    let seq = Arc::new(AtomicI64::new(0));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(i64, Segment)>();
    if let Some(lang) = lang.clone() {
        let app = app.clone();
        let id = meeting_id.to_string();
        tauri::async_runtime::spawn(async move {
            let st = app.state::<AppState>();
            let client = st.llm_recording("live", Some(&id));
            let model = st.summary_model();
            let mut ctx: Vec<Segment> = Vec::new();
            while let Some((seq, seg)) = rx.recv().await {
                let Some(c) = &client else { continue };
                let mut one = seg.clone();
                one.line_no = seq + 1;
                let mut got = String::new();
                let mut cb = |m: &std::collections::BTreeMap<i64, String>, _: usize, _: usize| -> anyhow::Result<()> {
                    got = m.values().next().cloned().unwrap_or_default();
                    Ok(())
                };
                let mut all = ctx.clone();
                all.push(one.clone());
                let r = mra_core::translate::translate_segments(c, &model, &lang, &all, std::slice::from_ref(&one), &mut cb).await;
                let error = r.err().map(|e| format!("{e:#}"));
                if error.is_none() {
                    let _ = store::set_caption_translation(&st.db.lock().unwrap().conn, &id, seq, &got);
                }
                let _ = app.emit("caption", CaptionTranslation { meeting_id: id.clone(), segment_id: seg.id, seq, text: got, error });
                ctx.push(one);
                if ctx.len() > 3 {
                    ctx.remove(0);
                }
            }
        });
    }
    let app = app.clone();
    let id = meeting_id.to_string();
    let lang_code = lang.clone().unwrap_or_default();
    let translate = lang.is_some();
    Arc::new(move |e: RecEvent| {
        if let RecEvent::Segment { segment, .. } = &e {
            let n = seq.fetch_add(1, Ordering::SeqCst);
            let cap = Caption { start_ms: segment.start_ms, end_ms: segment.end_ms, text: segment.text_final.clone(), translation: String::new() };
            let st = app.state::<AppState>();
            if let Err(err) = store::save_captions(&st.db.lock().unwrap().conn, &id, &lang_code, n, &[cap], local_only) {
                tracing::warn!("caption not saved: {err:#}");
            }
            if translate {
                let _ = tx.send((n, segment.clone()));
            }
        }
        inner(e)
    })
}
