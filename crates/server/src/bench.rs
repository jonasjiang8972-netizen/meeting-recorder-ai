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
    let si = crate::sysinfo::info();
    println!("cpu              {} ({})", si.cpu_model, si.arch);
    println!("simd             {}", if si.simd.is_empty() { "-".to_string() } else { si.simd.join(" ") });
    println!("cpus             {:>7}   quota {}   threads {}", si.cpus, si.cpu_quota.map(|q| format!("{q:.2}")).unwrap_or("none".into()), cfg.threads);
    println!("build            {}", if si.release_build { "release" } else { "DEBUG" });
    for w in &si.warnings {
        println!("WARNING          {w}");
    }
    let g = cpu_gflops();
    println!("cpu speed        {g:>7.1} GFLOPS (single thread, plain Rust; reference 1 core Xeon 2.1 GHz ~ {REF_GFLOPS})");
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

/// Measured on the reference machine (1 core of a 2.1 GHz Xeon).
const REF_GFLOPS: &str = "17";

/// Raw single-thread float speed, independent of the speech libraries: a
/// slow result means a slow or throttled CPU, a normal one with slow model
/// steps points at how the speech libraries were built or linked.
fn cpu_gflops() -> f64 {
    let n = 256usize;
    let a: Vec<f32> = (0..n * n).map(|i| (i % 7) as f32 * 0.1).collect();
    let b: Vec<f32> = (0..n * n).map(|i| (i % 5) as f32 * 0.1).collect();
    let mut best = f64::MAX;
    for _ in 0..5 {
        let mut c = vec![0f32; n * n];
        let t = Instant::now();
        for i in 0..n {
            for k in 0..n {
                let aik = a[i * n + k];
                let (row, brow) = (&mut c[i * n..(i + 1) * n], &b[k * n..(k + 1) * n]);
                for (x, y) in row.iter_mut().zip(brow) {
                    *x += aik * y;
                }
            }
        }
        std::hint::black_box(&c);
        best = best.min(t.elapsed().as_secs_f64());
    }
    2.0 * (n * n * n) as f64 / best / 1e9
}

fn line(name: &str, t: Instant) {
    println!("{name:<16} {:>7.2} s", t.elapsed().as_secs_f32());
}
