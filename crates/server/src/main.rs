//! mra-server: self-hosted web version of the AI meeting recorder.
//!
//! `mra-server`               run the server (config from MRA_* env vars)
//! `mra-server model-list P`  print the model files for profile P (lite|full),
//!                            one `url<TAB>target` per line, for download-models.sh
//! `mra-server bench FILE`    time each processing step on this machine

mod api;
mod asr;
mod audio;
mod bench;
mod config;
#[cfg(not(feature = "local-asr"))]
mod diarize;
mod jobs;
mod ai;
mod insight;
mod live;
mod manage;
mod push;
mod secrets;
mod state;
mod sysinfo;
mod translate;
mod voices;
#[cfg(test)]
mod tests_api;

use anyhow::Result;
#[cfg(feature = "local-asr")]
use mra_asr::diarize;
use config::Config;
use mra_core::db::Db;
use state::AppState;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

fn model_list(profile: &str, cn_mirror: bool) -> Vec<(String, String)> {
    let c = mra_core::langpack::catalog();
    let packs: &[&str] = if profile == "full" { &["core", "lid", "asia", "south_asia"] } else { &["core"] };
    let mut v: Vec<(String, String)> = c.common.iter().map(|f| (c.url(&f.file, cn_mirror), f.file.clone())).collect();
    for id in packs {
        if let Some(p) = c.pack(id) {
            v.push((c.url(&p.archive, cn_mirror), p.archive.clone()));
        }
    }
    let base = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
    v.push((
        format!("{base}/speaker-segmentation-models/{}.tar.bz2", diarize::SEGMENTATION_DIR),
        format!("{}.tar.bz2", diarize::SEGMENTATION_DIR),
    ));
    v.push((format!("{base}/speaker-recongition-models/{}", diarize::EMBEDDING_FILE), diarize::EMBEDDING_FILE.to_string()));
    v.push((format!("{base}/audio-tagging-models/{}.tar.bz2", diarize::TAGGER_DIR), format!("{}.tar.bz2", diarize::TAGGER_DIR)));
    v
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("model-list") {
        let profile = args.get(2).cloned().unwrap_or_else(|| "lite".into());
        let cn = args.iter().any(|a| a == "--cn-mirror");
        for (url, target) in model_list(&profile, cn) {
            println!("{url}\t{target}");
        }
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("bench") {
        let f = args.get(2).ok_or_else(|| anyhow::anyhow!("usage: mra-server bench <audio file>"))?;
        return bench::run(f).await;
    }

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let cfg = Config::from_env();
    std::fs::create_dir_all(&cfg.data_dir)?;
    std::fs::create_dir_all(cfg.audio_dir())?;
    let db = Db::open(&cfg.db_path())?;
    state::init_server_tables(&db)?;
    let secret_key = secrets::key(&cfg.data_dir)?;
    mra_core::push::log_recover(&db)?;
    if cfg.password.is_empty() {
        tracing::warn!("MRA_PASSWORD is empty: anyone who can reach this server can use it");
    }
    tracing::info!(profile = ?cfg.profile, asr = ?cfg.asr, threads = cfg.threads, diarization = cfg.diarization, "starting");

    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let state = Arc::new(AppState {
        cfg: cfg.clone(),
        db: Arc::new(Mutex::new(db)),
        jobs: tx,
        secret_key,
        heavy: tokio::sync::Mutex::new(()),
        progress: Mutex::new(HashMap::new()),
        translating: Mutex::new(HashMap::new()),
        ai_running: Mutex::new(HashMap::new()),
        #[cfg(feature = "local-asr")]
        asr_cache: Mutex::new(None),
        #[cfg(feature = "local-asr")]
        diar_cache: Mutex::new(None),
    });
    let si = sysinfo::info();
    tracing::info!(arch = si.arch, cpu = %si.cpu_model, simd = ?si.simd, cpus = si.cpus, quota = ?si.cpu_quota, release = si.release_build, "system");
    for w in &si.warnings {
        tracing::warn!("{w}");
    }
    if cfg.profile == config::Profile::Full || cfg.keep_models {
        // Load models at start so the first meeting does not wait (PRD 6.1 P1).
        #[cfg(feature = "local-asr")]
        {
            let s = state.clone();
            tokio::task::spawn_blocking(move || {
                let t = std::time::Instant::now();
                if s.cfg.asr == config::AsrMode::Local {
                    match jobs::local_asr(&s) {
                        Ok(a) => {
                            a.warm_up();
                            tracing::info!(packs = ?a.installed(), secs = t.elapsed().as_secs_f32(), "ASR models loaded")
                        }
                        Err(e) => tracing::error!("ASR models: {e:#}"),
                    }
                }
                if s.cfg.diarization {
                    let t = std::time::Instant::now();
                    match jobs::diar_models(&s) {
                        Ok(_) => tracing::info!(secs = t.elapsed().as_secs_f32(), "speaker models loaded"),
                        Err(e) => tracing::warn!("speaker models: {e:#}"),
                    }
                }
            });
        }
    }
    {
        // Own thread + runtime: the pipeline future borrows across awaits in
        // ways that are not provably Send, and jobs run one at a time anyway.
        let s = state.clone();
        std::thread::Builder::new().name("jobs".into()).spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
            rt.block_on(jobs::worker(s, rx));
        })?;
    }
    jobs::resume_unfinished(&state)?;
    {
        // Audio cleanup (PRD 5.15 W6): now and once a day.
        let s = state.clone();
        tokio::spawn(async move {
            let mut day = tokio::time::interval(std::time::Duration::from_secs(86_400));
            loop {
                day.tick().await;
                let s = s.clone();
                match tokio::task::spawn_blocking(move || manage::auto_cleanup(&s)).await {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => tracing::warn!("audio cleanup: {e:#}"),
                    Err(e) => tracing::warn!("audio cleanup: {e}"),
                }
            }
        });
    }

    let app = api::router(state).layer(tower_http::trace::TraceLayer::new_for_http());
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("listening on http://{}", cfg.bind);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn lite_models_are_small() {
        let v = super::model_list("lite", false);
        assert!(v.iter().any(|x| x.1.contains("sense-voice")));
        assert!(!v.iter().any(|x| x.1.contains("qwen3")));
        assert_eq!(v.len(), 5);
    }
}
