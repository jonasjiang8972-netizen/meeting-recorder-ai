//! Commands must return: `state.db` is a plain mutex, so reading a setting
//! while holding it blocks forever and freezes the window (v0.2.0).

use crate::state::AppState;
use crate::{ai_cmds as a, cleanup as cl, commands as c, import, keychain, local_ai as l, push_cmds as pu, voices as v};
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
    for f in ["txt", "md", "docx", "pdf"] {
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
    p.returns("local_model_status", |h| l::local_model_status(h.state()));
    p.returns("voices_list", |h| v::voices_list(h.state())).unwrap();
    p.returns("voice_matches", move |h| v::voice_matches(h.state(), id())).unwrap();
    p.returns("voice_remember", move |h| v::voice_remember(h.state(), id(), "我".into(), "王".into(), true)).unwrap_err();
    p.returns("cleanup_preview", |h| cl::cleanup_preview(h.state(), 30)).map(|_| ()).unwrap();
    p.returns("cleanup_log", |h| cl::cleanup_log(h.state())).map(|_| ()).unwrap();
    p.returns("push_targets", |h| pu::push_targets(h.state()));
    p.returns("push_history", move |h| pu::push_history(h.state(), id())).map(|_| ()).unwrap();
    let _ = p.returns("push_preview", move |h| pu::push_preview(h.state(), id()));
    p.returns("speaker_merge", move |h| a::speaker_merge(h.state(), id(), "a".into(), "b".into())).unwrap_err();
    p.returns("term_origin", |h| c::term_origin(h.state(), "it".into())).unwrap();
    p.returns("is_import", |h| import::is_import(&h.state::<AppState>(), ID));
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

/// Live captions write to the database from the recorder's callback.
#[test]
fn live_captions_do_not_block_the_transcriber() {
    let (_app, p) = Probe::new();
    p.returns("store_segment", |h| {
        let st = h.state::<AppState>();
        let emit = crate::live::wrap(&h, ID, None, true, std::sync::Arc::new(|_| {}));
        let seg = st.db.lock().unwrap().segments(ID).unwrap().remove(0);
        crate::recorder::store_segment(&st.db, &seg, false, None, &emit);
    });
    let st = p.app.state::<AppState>();
    let db = st.db.lock().unwrap();
    assert_eq!(db.segments(ID).unwrap().len(), 2);
    assert_eq!(mra_core::store::captions(&db.conn, ID).unwrap().1.len(), 1);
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

/// v0.2.0 left finished meetings without files (issue #5).
#[test]
fn missing_archives_are_written_at_startup() {
    let (_app, p) = Probe::new();
    let st = p.app.state::<AppState>();
    let folder = p.dir.join("meetings").join(ID);
    let file = folder.join("transcript.txt");
    // Still being processed: left to the pipeline.
    st.processing.lock().unwrap().insert(ID.into());
    p.returns("busy", |h| c::write_missing_archives(&h.state::<AppState>()));
    assert!(!file.exists());
    st.processing.lock().unwrap().clear();
    p.returns("write_missing_archives", |h| c::write_missing_archives(&h.state::<AppState>()));
    assert!(std::fs::read_to_string(&file).unwrap().contains("你好"));
    // Files that exist are left alone, and deleted folders do not come back.
    std::fs::write(&file, "mine").unwrap();
    c::write_missing_archives(&st);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
    std::fs::remove_dir_all(&folder).unwrap();
    c::write_missing_archives(&st);
    assert!(!folder.exists());
}

/// Plain sync commands run on the window's thread, where waiting for a lock
/// freezes the window (S9).
#[test]
fn commands_with_state_run_off_the_window_thread() {
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("hang_tests.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        for item in src.split("#[tauri::command]").skip(1) {
            let sig = item.split('{').next().unwrap();
            assert!(sig.contains("async fn") || !sig.contains("State<"), "use #[tauri::command(async)] in {}:{sig}", path.display());
        }
    }
}

fn silent_wav(path: &std::path::Path) {
    let spec = hound::WavSpec { channels: 1, sample_rate: 16_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    (0..16_000).for_each(|_| w.write_sample(0i16).unwrap());
    w.finalize().unwrap();
}

#[test]
fn cleanup_deletes_only_old_audio_of_finished_meetings() {
    let (_app, p) = Probe::new();
    let st = p.app.state::<AppState>();
    let folder = p.dir.join("meetings").join(ID);
    let (own, outside) = (folder.join("mic.wav"), p.dir.join("outside.wav"));
    silent_wav(&own);
    silent_wav(&outside);
    {
        let db = st.db.lock().unwrap();
        db.add_track(ID, TrackKind::Mic, &own.to_string_lossy(), "wav_pcm16", 16_000).unwrap();
        db.add_track(ID, TrackKind::System, &outside.to_string_lossy(), "wav_pcm16", 16_000).unwrap();
    }
    // Off: nothing happens.
    assert_eq!(cl::run(&st).unwrap(), 0);
    // Being processed, or not finished: left alone.
    st.processing.lock().unwrap().insert(ID.into());
    assert_eq!(p.returns("cleanup_set", |h| cl::cleanup_set(h.state(), Some(30))).unwrap(), 0);
    st.processing.lock().unwrap().clear();
    st.db.lock().unwrap().update_meeting_status(ID, MeetingStatus::Failed).unwrap();
    assert_eq!(cl::run(&st).unwrap(), 0);
    st.db.lock().unwrap().update_meeting_status(ID, MeetingStatus::Done).unwrap();
    // Too recent.
    let started = |days: i64| {
        let at = chrono::Utc::now().timestamp_millis() - days * 86_400_000;
        st.db.lock().unwrap().conn.execute("UPDATE meetings SET started_at=?1", [at]).unwrap();
    };
    started(29);
    assert_eq!(cl::run(&st).unwrap(), 0);
    assert!(own.exists());
    started(31);
    assert_eq!(cl::run(&st).unwrap(), 1);
    assert!(!own.exists() && outside.exists());
    // Transcript and minutes stay, and the log says what went.
    assert_eq!(st.db.lock().unwrap().segments(ID).unwrap().len(), 1);
    assert!(st.db.lock().unwrap().latest_summary(ID).unwrap().is_some());
    assert_eq!(cl::cleanup_log(p.app.state()).unwrap().len(), 1);
    assert_eq!(cl::run(&st).unwrap(), 0);
    assert!(cl::cleanup_set(p.app.state(), Some(0)).is_err());
}

#[test]
fn edits_teach_the_glossary_and_can_be_undone() {
    let (_app, p) = Probe::new();
    let (seg, domain) = {
        let st = p.app.state::<AppState>();
        let db = st.db.lock().unwrap();
        db.conn.execute("UPDATE segments SET text_final='我们用酷伯内特斯部署'", []).unwrap();
        (db.segments(ID).unwrap()[0].id, db.domains().unwrap()[0].0.clone())
    };
    let edit = |text: &'static str| p.returns("edit_segment", move |h| c::edit_segment(h.state(), seg, text.into())).unwrap();
    let got = serde_json::to_value(edit("我们用Kubernetes部署")).unwrap();
    assert_eq!((got["from"].as_str(), got["to"].as_str()), (Some("酷伯内特斯"), Some("Kubernetes")));
    let d = domain.clone();
    let learned =
        p.returns("glossary_learn", move |h| c::glossary_learn(h.state(), ID.into(), d, "酷伯内特斯".into(), "新词K8X".into())).unwrap();
    let origin = c::term_origin(p.app.state(), domain.clone()).unwrap();
    assert_eq!(origin.values().next().unwrap().0, ID);
    c::glossary_unlearn(p.app.state(), domain.clone(), learned).unwrap();
    assert!(c::term_origin(p.app.state(), domain).unwrap().is_empty());
    // Switched off: no question.
    p.app.state::<AppState>().db.lock().unwrap().set_setting("glossary_learn", "0").unwrap();
    assert!(edit("我们用酷伯内特斯部署").is_none());
}

#[test]
fn push_refuses_local_only_and_keeps_secrets_out_of_the_database() {
    let (_app, p) = Probe::new();
    let hook = "https://open.feishu.cn/open-apis/bot/v2/hook/secret-token-1";
    p.returns("push_save_webhook", move |h| {
        pu::push_save_webhook(h.state(), "feishu".into(), "组群".into(), hook.into(), "sign-secret".into())
    })
    .unwrap();
    assert!(keychain::get("push:feishu").unwrap().unwrap().contains("secret-token-1"));
    let shown = pu::push_targets(p.app.state()).to_string();
    assert!(shown.contains("组群") && !shown.contains("secret-token") && !shown.contains("sign-secret"));
    let st = p.app.state::<AppState>();
    let stored = st.setting("push_feishu").or(st.setting("push:feishu")).unwrap();
    assert!(!stored.contains("secret"));
    // Local only: no preview, no send, no log entry.
    assert!(pu::push_preview(p.app.state(), ID.into()).unwrap_err().starts_with("local_only"));
    let sent = p.returns("push_send", |h| tauri::async_runtime::block_on(pu::push_send(h.state(), ID.into(), "feishu".into(), vec![])));
    assert!(sent.unwrap_err().starts_with("local_only"));
    assert!(pu::push_history(p.app.state(), ID.into()).unwrap().is_empty());
    // Allowed, but the text differs from what was confirmed: not sent either.
    {
        let db = st.db.lock().unwrap();
        let mut m = db.get_meeting(ID).unwrap().unwrap();
        m.cloud_policy = CloudPolicy::AllowCloud;
        db.update_meeting(&m).unwrap();
    }
    let sent =
        p.returns("push_send", |h| tauri::async_runtime::block_on(pu::push_send(h.state(), ID.into(), "feishu".into(), vec!["old".into()])));
    assert!(sent.unwrap_err().starts_with("changed"));
    assert!(pu::push_history(p.app.state(), ID.into()).unwrap().is_empty());
    pu::push_remove(p.app.state(), "feishu".into()).unwrap();
    assert!(keychain::get("push:feishu").unwrap().is_none());
}
