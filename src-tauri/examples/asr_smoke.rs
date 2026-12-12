//! Smoke test of the local ASR path on real models:
//! VAD → language ID → per-language engine routing → DB.
//!
//!   cargo run -p meeting-recorder-ai --example asr_smoke -- <models_dir> <wav>...
//!
//! The models dir uses the same layout the app downloads to
//! (resources/langpacks.json).

use mra_asr::AsrHub;
use mra_app::recorder::{transcribe_wav, Emit};
use mra_core::db::Db;
use mra_core::model::*;
use std::sync::{Arc, Mutex};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let models = args.next().expect("models dir");
    let hub = AsrHub::new(models.into(), mra_core::langpack::catalog());
    println!("installed packs: {:?}", hub.installed_packs());
    let db = Mutex::new(Db::open_in_memory()?);
    let emit: Emit = Arc::new(|e| {
        if let mra_app::recorder::RecEvent::AsrError { message } = e {
            eprintln!("asr error: {message}");
        }
    });
    for (i, wav) in args.enumerate() {
        let id = format!("m{i}");
        db.lock().unwrap().insert_meeting(&Meeting {
            id: id.clone(),
            title: wav.clone(),
            started_at: 0,
            duration_ms: 0,
            domain_id: None,
            template_id: None,
            cloud_policy: CloudPolicy::LocalOnly,
            status: MeetingStatus::Transcribing,
            folder: String::new(),
        })?;
        let t = std::time::Instant::now();
        transcribe_wav(&hub, &db, &id, TrackKind::System, std::path::Path::new(&wav), 0, None, &emit)?;
        let name = std::path::Path::new(&wav).file_name().unwrap().to_string_lossy().into_owned();
        for s in db.lock().unwrap().segments(&id)? {
            println!("{name:<28} {:>5}ms lang={:<4} engine={:<22} {}", t.elapsed().as_millis(), s.lang, s.asr_engine, s.text_final);
        }
    }
    Ok(())
}
