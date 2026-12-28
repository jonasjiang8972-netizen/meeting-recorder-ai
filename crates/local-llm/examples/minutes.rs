//! Local minutes of a transcript, with timing:
//! `cargo run --release -p mra-local-llm --example minutes -- MODEL.gguf lines.txt [threads]`
//! `lines.txt` has one sentence per line.

use mra_core::model::{Segment, TrackKind, UiLang};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&a[2])?;
    let segs: Vec<Segment> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| Segment {
            id: i as i64,
            meeting_id: "m".into(),
            line_no: i as i64 + 1,
            track_kind: TrackKind::Mic,
            speaker_id: l.split_once('：').map(|x| x.0.to_string()),
            start_ms: i as i64 * 5000,
            end_ms: i as i64 * 5000 + 4000,
            lang: String::new(),
            text_raw: l.into(),
            text_final: l.split_once('：').map_or(l, |x| x.1).into(),
            asr_engine: String::new(),
        })
        .collect();
    let threads = a.get(3).and_then(|t| t.parse().ok()).unwrap_or(3);
    let t = std::time::Instant::now();
    let mut m = mra_local_llm::LocalLlm::load(std::path::Path::new(&a[1]), threads, Default::default())?;
    println!("load {:.1}s", t.elapsed().as_secs_f32());
    let r = mra_core::local_minutes::run(&mut m, &segs, UiLang::Zh, &|d, n| eprintln!("{d}/{n} {:.0}s", t.elapsed().as_secs_f32()), &|| false)?;
    println!("{}", serde_json::to_string_pretty(&r)?);
    println!("total {:.1}s", t.elapsed().as_secs_f32());
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        s.lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("RssAnon")).for_each(|l| println!("{l}"));
    }
    Ok(())
}
