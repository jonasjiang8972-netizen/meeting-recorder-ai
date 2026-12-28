//! Voice matching on a real recording: diarizes it, takes one voiceprint per
//! speaker from each half of their speech, and prints the score matrix (the
//! diagonal is the same person, the rest are different people).
//!
//!   cargo run --release -p mra-asr --example voiceprint -- MODELS_DIR file.wav

use mra_asr::diarize::{self, Models};
use mra_core::voiceprint::cosine;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(a.len() == 2, "usage: voiceprint MODELS_DIR file.wav");
    let samples = mra_asr::read_wav_16k(Path::new(&a[1]))?;
    let models = Models::load(Path::new(&a[0]), 4, 0.5)?;
    let spans = models.diarize(&samples, -1)?;
    let at = |t: f32| ((t.max(0.0) * diarize::SR as f32) as usize).min(samples.len());
    let mut ids: Vec<i32> = spans.iter().map(|s| s.speaker).collect();
    ids.sort();
    ids.dedup();
    if std::env::var_os("SPANS").is_some() {
        for s in &spans {
            println!("{:6.2} {:6.2} speaker {}", s.start, s.end, s.speaker);
        }
        // Stretches long enough on their own, against each other.
        let v: Vec<_> = spans
            .iter()
            .filter(|s| s.end - s.start >= 1.5)
            .filter_map(|s| Some((s.speaker, models.voice(&[&samples[at(s.start)..at(s.end)].repeat(3)])?)))
            .collect();
        for (a, x) in &v {
            println!("{a}: {}", v.iter().map(|(b, y)| format!("{b}={:.2}", cosine(x, y))).collect::<Vec<_>>().join(" "));
        }
    }
    let halves: Vec<_> = ids
        .iter()
        .map(|&id| {
            let all: Vec<f32> =
                spans.iter().filter(|s| s.speaker == id).flat_map(|s| samples[at(s.start)..at(s.end)].iter().copied()).collect();
            let (x, y) = all.split_at(all.len() / 2);
            (all.len() as f32 / diarize::SR as f32, models.voice(&[x]), models.voice(&[y]))
        })
        .collect();
    for (id, (secs, x, _)) in ids.iter().zip(&halves) {
        print!("speaker {id} ({secs:5.1} s):");
        for (_, _, y) in &halves {
            match (x, y) {
                (Some(x), Some(y)) => print!(" {:6.3}", cosine(x, y)),
                _ => print!("   n/a "),
            }
        }
        println!();
    }
    Ok(())
}
