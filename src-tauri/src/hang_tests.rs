//! Commands must return: `state.db` is a plain mutex, so reading a setting
//! while holding it blocks forever and freezes the window (v0.2.0).

use crate::state::AppState;
use crate::{ai_cmds as a, commands as c};
use mra_core::model::*;
use std::sync::mpsc;
use std::time::Duration;
use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};
use tauri::{AppHandle, Manager};

const ID: &str = "m1";

struct Probe {
    app: AppHandle<MockRuntime>,
    dir: std::path::PathBuf,
}

impl Probe {
    /// An app with one finished, local-only meeting and no AI provider.
    fn new() -> (tauri::App<MockRuntime>, Self) {
        let dir = std::env::temp_dir().join(format!("mra-test-{}", uuid::Uuid::new_v4()));
        let st = AppState::init(dir.clone()).unwrap();
        let folder = dir.join("meetings").join(ID);
        std::fs::create_dir_all(&folder).unwrap();
        {
            let db = st.db.lock().unwrap();
            db.insert_meeting(&Meeting {
                id: ID.into(),
                title: "t".into(),
                started_at: 0,
                duration_ms: 0,
                domain_id: None,
                template_id: None,
                cloud_policy: CloudPolicy::LocalOnly,
                status: MeetingStatus::Done,
                folder: folder.to_string_lossy().into_owned(),
            })
            .unwrap();
            db.insert_segment(&Segment {
                id: 0,
                meeting_id: ID.into(),
                line_no: 0,
                track_kind: TrackKind::Mic,
                speaker_id: None,
                start_ms: 0,
                end_ms: 900,
                lang: "zh".into(),
                text_raw: "你好".into(),
                text_final: "你好".into(),
                asr_engine: "test".into(),
            })
            .unwrap();
            db.insert_summary(ID, "local", "rules", &Minutes { summary: "s".into(), ..Default::default() }).unwrap();
        }
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        app.manage(st);
        let h = app.handle().clone();
        (app, Self { app: h, dir })
    }

    fn returns<T: Send + 'static>(&self, name: &str, f: impl FnOnce(&AppHandle<MockRuntime>) -> T + Send + 'static) -> T {
        let (tx, rx) = mpsc::channel();
        let app = self.app.clone();
        std::thread::spawn(move || tx.send(f(&app)));
        rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|e| panic!("{name} did not return: {e}"))
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn check_all(p: &Probe) {
    let id = || ID.to_string();
    let out = |n: &str| p.dir.join(n).to_string_lossy().into_owned();
    p.returns("write_archive", |h| c::write_archive(&h.state::<AppState>(), ID));
    assert!(p.dir.join("meetings").join(ID).join("minutes.md").exists());
    p.returns("get_meeting", move |h| c::get_meeting(h.state(), id()).map(|_| ())).unwrap();
    p.returns("get_providers", |h| c::get_providers(h.state()).map(|_| ())).unwrap();
    for f in ["txt", "md", "docx"] {
        let path = out(f);
        p.returns("export_meeting", move |h| c::export_meeting(h.state(), id(), f.into(), path)).unwrap();
    }
    p.returns("minutes_markdown", move |h| c::minutes_markdown(h.state(), id())).unwrap();
    p.returns("preview_cloud_payload", move |h| c::preview_cloud_payload(h.state(), id())).unwrap();
    p.returns("ai_get", move |h| a::ai_get(h.state(), id())).unwrap();
    p.returns("ai_prices", |h| a::ai_prices(h.state())).unwrap();
    p.returns("usage_overview", |h| a::usage_overview(h.state(), None, None)).unwrap();
    p.returns("cross_get", move |h| a::cross_get(h.state(), String::new(), vec![id()])).unwrap();
    p.returns("translation_overview", move |h| a::translation_overview(h.state(), id())).unwrap();
    let path = out("tl.txt");
    p.returns("export_translation", move |h| a::export_translation(h.state(), id(), "en".into(), "both".into(), path)).unwrap();
    p.returns("storage_meeting", move |h| a::storage_meeting(h.state(), id())).unwrap();
    p.returns("storage_overview", |h| a::storage_overview(h.state())).unwrap();
    let path = out("all.zip");
    assert_eq!(p.returns("export_zip", move |h| a::export_zip(h.state(), vec![id()], path, Some("en".into()))).unwrap(), 1);
    p.returns("speakers_pack", |h| a::speakers_pack(h.state()));
    p.returns("qa_ask", move |h| {
        // Local-only and keyless meetings are refused, but the call returns.
        tauri::async_runtime::block_on(a::qa_ask(h.state(), id(), "?".into(), false)).map(|_| ())
    })
    .unwrap_err();
}

#[test]
fn commands_return_without_a_provider() {
    let (_app, p) = Probe::new();
    check_all(&p);
    p.returns("delete_meeting", |h| c::delete_meeting(h.state(), ID.into())).unwrap();
}

#[test]
fn commands_return_with_a_provider_selected() {
    let (_app, p) = Probe::new();
    {
        let st = p.app.state::<AppState>();
        let cfg = mra_core::llm::region_presets("cn").remove(0);
        let db = st.db.lock().unwrap();
        db.upsert_provider(&cfg, "provider:test-without-key").unwrap();
        db.set_setting("provider_active", &cfg.id).unwrap();
        let mut m = db.get_meeting(ID).unwrap().unwrap();
        m.cloud_policy = CloudPolicy::AllowCloud;
        db.update_meeting(&m).unwrap();
    }
    check_all(&p);
}

#[test]
fn zero_duration_is_filled_from_the_audio() {
    let (_app, p) = Probe::new();
    let wav = p.dir.join("mic.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    (0..40_000).for_each(|_| w.write_sample(0i16).unwrap());
    w.finalize().unwrap();
    let st = p.app.state::<AppState>();
    st.db.lock().unwrap().add_track(ID, TrackKind::Mic, &wav.to_string_lossy(), "wav_pcm16", 16_000).unwrap();
    c::fill_missing_durations(&st);
    assert_eq!(st.db.lock().unwrap().get_meeting(ID).unwrap().unwrap().duration_ms, 2_500);
}
