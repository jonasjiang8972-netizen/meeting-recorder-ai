//! `mra-server bench <audio>`: times each processing step on this machine
//! (model load and compute separately) without touching the database, so a
//! slow VPS can be diagnosed with `docker compose exec app mra-server bench f`.

use crate::{audio, config::Config};
use anyhow::Result;
use std::time::Instant;

pub async fn run(path: &str) -> Result<()> {
    let cfg = Config::from_env();
    let t = Instant::now();
    let s = audio::decode_16k_mono(std::path::Path::new(path)).await?;
    let secs = s.len() as f32 / audio::SR as f32;
    println!("audio            {secs:>7.1} s");
    println!("cpus             {:>7}   threads {}", std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), cfg.threads);
    line("decode", t);
    #[cfg(feature = "local-asr")]
    {
        let dir = &cfg.models_dir;
        let emb = crate::diarize::embedding_file(dir);
        println!("embedding model  {}", emb.as_ref().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or("-".into()));
        let t = Instant::now();
        let r = crate::diarize::single_speaker(dir, cfg.threads, &s);
        line(&format!("1-speaker check  {:?}", r.ok().flatten()), t);
        let t = Instant::now();
        let sd = crate::diarize::load(dir, cfg.threads, 0, cfg.diarization_shift)?;
        line("diarize load", t);
        let t = Instant::now();
        let spans = crate::diarize::process(&sd, &s)?;
        let n = spans.iter().map(|x| x.speaker).collect::<std::collections::BTreeSet<_>>().len();
        line(&format!("diarize ({n} spk)"), t);
        if std::env::var("MRA_BENCH_SPANS").is_ok() {
            for x in &spans {
                println!("  {:>6.1}-{:>6.1}  spk{}", x.start, x.end, x.speaker);
            }
        }
        drop(sd);
        let t = Instant::now();
        let cls = crate::diarize::gender_classifier(dir, cfg.threads);
        line("tagger load", t);
        let t = Instant::now();
        let cr = cls.as_ref().map(|c| c as &dyn Fn(&[f32]) -> Option<&'static str>);
        let _ = crate::diarize::speaker_infos(&s, &spans, cr);
        line("gender", t);
        let t = Instant::now();
        let a = crate::asr::local::LocalAsr::load(dir, cfg.threads)?;
        line("asr load", t);
        let t = Instant::now();
        let u = a.transcribe(&s, &|_, _| {})?;
        line(&format!("asr ({} lines)", u.len()), t);
    }
    Ok(())
}

fn line(name: &str, t: Instant) {
    println!("{name:<16} {:>7.2} s", t.elapsed().as_secs_f32());
}
