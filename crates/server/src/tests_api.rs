//! The V1 features on the web (PRD 5.15), tested through the HTTP router.

use crate::state::{self, Shared};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use mra_core::model::*;
use mra_core::store::{self, Speaker};
use mra_core::voiceprint as vp;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn call_raw(s: &Shared, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Vec<u8>) {
    let b = Request::builder().method(method).uri(uri).header("content-type", "application/json");
    let req = b.body(body.map_or(Body::empty(), |v| Body::from(v.to_string()))).unwrap();
    let res = crate::api::router(s.clone()).oneshot(req).await.unwrap();
    let status = res.status();
    (status, axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec())
}

async fn call(s: &Shared, method: &str, uri: &str, body: Option<Value>) -> (u16, Value) {
    let (st, b) = call_raw(s, method, uri, body).await;
    (st.as_u16(), serde_json::from_slice(&b).unwrap_or(Value::Null))
}

fn speaker(idx: i64, name: &str, talk_ms: i64) -> Speaker {
    Speaker { track: "mic".into(), idx, name: name.into(), gender: String::new(), pitch_hz: None, talk_ms }
}

/// A finished meeting "m1" with two speakers, three lines, minutes and audio.
fn seed(s: &Shared, policy: CloudPolicy) {
    let folder = s.cfg.audio_dir().join("m1");
    std::fs::create_dir_all(&folder).unwrap();
    let audio = folder.join("mic.opus.ogg");
    std::fs::write(&audio, [0u8; 1000]).unwrap();
    let db = s.db.lock().unwrap();
    db.insert_meeting(&Meeting {
        id: "m1".into(),
        title: "周会".into(),
        started_at: 1_700_000_000_000,
        duration_ms: 60_000,
        domain_id: None,
        template_id: None,
        cloud_policy: policy,
        status: MeetingStatus::Done,
        folder: folder.to_string_lossy().into(),
    })
    .unwrap();
    db.add_track("m1", TrackKind::Mic, &audio.to_string_lossy(), "opus", 16000).unwrap();
    for (n, who, text) in [(1, "说话人1", "我们用库伯内提斯部署"), (2, "说话人2", "预算是120万元"), (3, "说话人1", "电话 13812345678")] {
        db.conn
            .execute(
                "INSERT INTO segments(meeting_id,line_no,track_kind,speaker_id,start_ms,end_ms,lang,text_raw,text_final,asr_engine)
                 VALUES('m1',?1,'mic',?2,?3,?4,'zh',?5,?5,'t')",
                rusqlite::params![n, who, n * 1000, n * 1000 + 900, text],
            )
            .unwrap();
    }
    store::save_speakers(&db, "m1", "mic", &[speaker(0, "说话人1", 1800), speaker(1, "说话人2", 900)]).unwrap();
    let mins = Minutes { summary: "讨论了部署。".into(), ..Default::default() };
    db.insert_summary("m1", "p", "m", &mins).unwrap();
}

#[tokio::test]
async fn push_needs_a_preview_and_never_shows_secrets() {
    let mut s = state::tests::state();
    seed(&s, CloudPolicy::LocalOnly);
    let (c, v) = call(&s, "GET", "/api/meetings/m1/push", None).await;
    assert!(c == 400 && v["error"].as_str().unwrap().starts_with("local_only"));
    call(&s, "PATCH", "/api/meetings/m1", Some(json!({"cloud_policy": "allow_cloud"}))).await;

    let hook = "https://hooks.slack.com/services/T/B/very-secret";
    let put = |url: &str| Some(json!({"name": "产品组群", "url": url, "secret": "sig-secret"}));
    assert_eq!(call(&s, "PUT", "/api/push/targets/slack", put("https://evil.example/services/x")).await.0, 400);
    assert_eq!(call(&s, "PUT", "/api/push/targets/slack", put(hook)).await.0, 200);
    // Renaming keeps the address.
    assert_eq!(call(&s, "PUT", "/api/push/targets/slack", Some(json!({"name": "新名字"}))).await.0, 200);
    let mail = json!({"mail": {"host": "smtp.example.com", "port": 465, "user": "u", "from": "a@example.com", "to": "b@example.com"}, "password": "mail-pass"});
    assert_eq!(call(&s, "PUT", "/api/push/targets/email", Some(mail.clone())).await.0, 200);
    // The stored password is not sent to another server.
    let mut other = mail;
    other["password"] = json!("");
    other["mail"]["host"] = json!("smtp.evil.example");
    assert_eq!(call(&s, "PUT", "/api/push/targets/email", Some(other)).await.0, 400);
    for uri in ["/api/push/targets", "/api/meetings/m1/push", "/api/settings"] {
        let t = String::from_utf8(call_raw(&s, "GET", uri, None).await.1).unwrap();
        assert!(!t.contains("very-secret") && !t.contains("sig-secret") && !t.contains("mail-pass"), "{uri}");
    }
    let (_, p) = call(&s, "GET", "/api/meetings/m1/push", None).await;
    assert_eq!(p["targets"]["slack"], json!({"name": "新名字", "signed": true, "mail": null}));
    assert!(p["text"].as_str().unwrap().contains("讨论了部署"));

    let send = |parts: Value| Some(json!({"channel": "slack", "parts": parts}));
    let (c, v) = call(&s, "POST", "/api/meetings/m1/push", send(json!(["something else"]))).await;
    assert!(c == 400 && v["error"].as_str().unwrap().starts_with("changed"));
    // The server's key was replaced: the push fails with a hint and can be retried.
    std::sync::Arc::get_mut(&mut s).unwrap().secret_key = mra_core::sealed::new_key();
    let (c, v) = call(&s, "POST", "/api/meetings/m1/push", send(p["parts"].clone())).await;
    assert!(c == 200 && v["error"].as_str().unwrap().starts_with("secret_key"), "{v}");
    let (_, h) = call(&s, "GET", "/api/meetings/m1/push/history", None).await;
    assert_eq!((h.as_array().unwrap().len(), h[0]["status"].as_str()), (1, Some("failed")));
    call(&s, "PATCH", "/api/meetings/m1", Some(json!({"cloud_policy": "local_only"}))).await;
    assert_eq!(call(&s, "POST", &format!("/api/push/{}/retry", h[0]["id"]), None).await.0, 400);
    assert_eq!(call(&s, "DELETE", "/api/push/targets/slack", None).await.0, 200);
    assert!(call(&s, "GET", "/api/push/targets", None).await.1["slack"].is_null());
}

#[tokio::test]
async fn speakers_merge_and_lose_the_automatic_mark_when_renamed() {
    let s = state::tests::state();
    seed(&s, CloudPolicy::AllowCloud);
    {
        let db = s.db.lock().unwrap();
        let v = vec![1.0f32, 0.0, 0.0];
        let k = vp::save(&db, &s.secret_key, "张伟", "m", &v, 9000).unwrap();
        assert_eq!(vp::apply(&db, "m1", &[(k, v.clone())], &[(speaker(0, "说话人1", 1800), v)]).unwrap(), 1);
    }
    let (_, m) = call(&s, "GET", "/api/meetings/m1", None).await;
    assert!(m["voice_matches"]["张伟"].as_f64().unwrap() > 0.9);
    assert_eq!(m["segments"][0]["speaker_id"], "张伟");
    assert_eq!(call(&s, "PUT", "/api/meetings/m1/speakers", Some(json!({"old": "张伟", "new": "说话人2"}))).await.0, 400);
    assert_eq!(call(&s, "PUT", "/api/meetings/m1/speakers", Some(json!({"old": "张伟", "new": "李工"}))).await.0, 200);
    assert_eq!(call(&s, "GET", "/api/meetings/m1", None).await.1["voice_matches"], json!({}));
    assert_eq!(call(&s, "POST", "/api/meetings/m1/speakers/merge", Some(json!({"from": "说话人2", "into": "李工"}))).await.0, 200);
    let (_, m) = call(&s, "GET", "/api/meetings/m1", None).await;
    assert_eq!((m["speakers"].as_array().unwrap().len(), m["speakers"][0]["talk_ms"].as_i64()), (1, Some(2700)));
    assert!(m["segments"].as_array().unwrap().iter().all(|x| x["speaker_id"] == "李工"));

    // Enrolment needs consent; the list never carries the voiceprint.
    assert_eq!(call(&s, "POST", "/api/meetings/m1/speakers/remember", Some(json!({"speaker": "李工", "name": "李工"}))).await.0, 400);
    let (_, l) = call(&s, "GET", "/api/voices", None).await;
    assert!(l["enabled"] == false && l["voices"].as_array().unwrap().len() == 1 && !l.to_string().contains("sealed"));
    let id = l["voices"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(call(&s, "DELETE", &format!("/api/voices/{id}"), None).await.0, 200);
    assert_eq!(call(&s, "DELETE", &format!("/api/voices/{id}"), None).await.0, 404);
}

#[tokio::test]
async fn glossary_learns_from_an_edit_and_forgets_on_undo() {
    let s = state::tests::state();
    seed(&s, CloudPolicy::AllowCloud);
    let seg = call(&s, "GET", "/api/meetings/m1", None).await.1["segments"][0]["id"].as_i64().unwrap();
    let edit = |t: &str| (format!("/api/meetings/m1/segments/{seg}"), Some(json!({"text": t})));
    let (uri, body) = edit("我们用Kubernetes部署");
    let (_, v) = call(&s, "PUT", &uri, body.clone()).await;
    assert_eq!(v["learn"], json!({"from": "库伯内提斯", "to": "Kubernetes"}));
    let (c, learned) = call(&s, "POST", "/api/meetings/m1/learn", Some(v["learn"].clone())).await;
    assert_eq!(c, 200);
    let (_, g) = call(&s, "GET", "/api/glossary", None).await;
    let id = g["terms"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(g["origins"][&id], json!(["m1", "周会"]));
    // Editing a learned term keeps where it came from.
    let t = json!({"term": "Kubernetes", "aliases": ["库伯内提斯"], "note": "K8s"});
    assert_eq!(call(&s, "PUT", &format!("/api/glossary/{id}"), Some(t)).await.0, 200);
    let (_, g) = call(&s, "GET", "/api/glossary", None).await;
    assert!(g["terms"][0]["source"] == "learned" && g["origins"][&id][0] == "m1");
    // Known now: the same correction is not offered again.
    let (u, b) = edit("我们用库伯内提斯部署");
    call(&s, "PUT", &u, b).await;
    assert!(call(&s, "PUT", &uri, body).await.1["learn"].is_null());
    assert_eq!(call(&s, "POST", "/api/glossary/unlearn", Some(learned)).await.0, 200);
    assert!(call(&s, "GET", "/api/glossary", None).await.1["terms"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn audio_goes_after_n_days_and_settings_keep_each_other() {
    let s = state::tests::state();
    seed(&s, CloudPolicy::AllowCloud);
    assert_eq!(call(&s, "PUT", "/api/prefs", Some(json!({"redact_words": [" 华为 ", "华为", ""], "redact": false}))).await.0, 200);
    // The storage page sends only its own two fields.
    call(&s, "PUT", "/api/prefs", Some(json!({"keep_audio": true, "audio_kbps": 32}))).await;
    let p = call(&s, "GET", "/api/settings", None).await.1["prefs"].clone();
    assert_eq!((&p["redact"], &p["redact_words"], &p["audio_kbps"]), (&json!(false), &json!(["华为"]), &json!(32)));
    assert!(p["audio_keep_days"].is_null());

    let file = s.cfg.audio_dir().join("m1/mic.opus.ogg");
    assert_eq!(call(&s, "GET", "/api/storage/auto-cleanup?days=30", None).await.1, json!({"meetings": 1, "bytes": 1000}));
    assert!(file.is_file());
    assert_eq!(call(&s, "GET", "/api/storage/auto-cleanup?days=0", None).await.0, 400);
    // A meeting being processed keeps its audio.
    s.set_progress("m1", "asr:mic", 0, 1);
    assert_eq!(call(&s, "PUT", "/api/storage/auto-cleanup", Some(json!({"days": 30}))).await.1["meetings"], 0);
    s.progress.lock().unwrap().clear();
    assert_eq!(call(&s, "PUT", "/api/storage/auto-cleanup", Some(json!({"days": 30}))).await.1["meetings"], 1);
    assert!(!file.exists());
    let (_, l) = call(&s, "GET", "/api/storage/cleanup-log", None).await;
    assert_eq!((l[0]["title"].as_str(), l[0]["bytes"].as_i64()), (Some("周会"), Some(1000)));
    let (_, m) = call(&s, "GET", "/api/meetings/m1", None).await;
    assert_eq!(m["segments"].as_array().unwrap().len(), 3);
}

/// A machine without Chinese fonts says so instead of making a broken file.
#[tokio::test]
async fn pdf_alone_and_in_a_zip() {
    let s = state::tests::state();
    seed(&s, CloudPolicy::AllowCloud);
    let (c, b) = call_raw(&s, "GET", "/api/meetings/m1/export/pdf", None).await;
    let (zc, zip) = call_raw(&s, "GET", "/api/export.zip?ids=m1&fmt=md,pdf", None).await;
    if c == 200 {
        assert!(b.starts_with(b"%PDF") && zc == 200);
        let z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let names: Vec<&str> = z.file_names().collect();
        assert!(names.len() == 2 && names.iter().any(|n| n.ends_with(".pdf")));
    } else {
        assert!(c == 400 && zc == 400 && String::from_utf8_lossy(&b).contains("no_font"));
    }
}

#[tokio::test]
async fn ai_provider_sees_placeholders_only() {
    use mra_core::llm::{ChatRequest, LlmClient};
    // An OpenAI-compatible server that keeps and repeats what it was sent.
    let got = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let keep = got.clone();
    let app = axum::Router::new().route(
        "/v1/chat/completions",
        axum::routing::post(move |b: String| async move {
            let v: Value = serde_json::from_str(&b).unwrap();
            let content = json!({"saw": v["messages"].as_array().unwrap().last().unwrap()["content"]}).to_string();
            *keep.lock().unwrap() = b;
            axum::Json(json!({"choices": [{"message": {"content": content}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 1, "completion_tokens": 1}}))
        }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await });
    let s = state::tests::state();
    let llm = json!({"llm": {"provider_id": "openai_compat", "base_url": base, "summary_model": "m", "api_key": "k"}});
    call(&s, "PUT", "/api/settings", Some(llm)).await;
    call(&s, "PUT", "/api/prefs", Some(json!({"redact_words": ["华为"]}))).await;
    let user = "华为报价120万元，电话 13812345678";
    let req = ChatRequest { model: "m".into(), system: "json".into(), user: user.into(), temperature: 0.0, disable_thinking: false };
    let answer = |c: String| serde_json::from_str::<Value>(&c).unwrap()["saw"].clone();
    let c = s.llm_recording("qa", None).unwrap().unwrap();
    assert_eq!(answer(c.chat_json(&req).await.unwrap().0), user);
    let sent = got.lock().unwrap().clone();
    assert!(sent.contains('⟦') && !sent.contains("华为") && !sent.contains("138") && !sent.contains("120"), "{sent}");
    // Switched off, the text goes out as it is.
    call(&s, "PUT", "/api/prefs", Some(json!({"redact": false}))).await;
    let c = s.llm_recording("qa", None).unwrap().unwrap();
    assert_eq!(answer(c.chat_json(&req).await.unwrap().0), user);
    assert!(got.lock().unwrap().contains("华为"));
}

#[tokio::test]
async fn local_only_meetings_stay_out_of_cross_summaries() {
    let s = state::tests::state();
    seed(&s, CloudPolicy::AllowCloud);
    call(&s, "PUT", "/api/meetings/m1/ai/actions", Some(json!({"items": [{"task": "a"}]}))).await;
    let has_ai = |v: Value| v["members"][0]["has_ai"].clone();
    assert_eq!(has_ai(call(&s, "GET", "/api/cross?ids=m1", None).await.1), true);
    call(&s, "PATCH", "/api/meetings/m1", Some(json!({"cloud_policy": "local_only"}))).await;
    assert_eq!(has_ai(call(&s, "GET", "/api/cross?ids=m1", None).await.1), false);
}

#[tokio::test]
async fn retranscribing_drops_old_ai_results() {
    let s = state::tests::state();
    seed(&s, CloudPolicy::AllowCloud);
    call(&s, "PUT", "/api/meetings/m1/ai/actions", Some(json!({"items": [{"task": "a"}]}))).await;
    assert!(!mra_core::ai::sections(&s.db.lock().unwrap(), "m1").unwrap().is_empty());
    let _ = crate::manage::retranscribe(&s, "m1"); // no worker takes the job here
    let db = s.db.lock().unwrap();
    assert!(db.segments("m1").unwrap().is_empty());
    assert!(mra_core::ai::sections(&db, "m1").unwrap().is_empty());
}
