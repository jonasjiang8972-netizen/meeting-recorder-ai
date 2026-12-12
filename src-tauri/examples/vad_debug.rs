use mra_asr::{read_wav_16k, vad_segments, AsrHub};
fn main() -> anyhow::Result<()> {
    let mut a = std::env::args().skip(1);
    let hub = AsrHub::new(a.next().unwrap().into(), mra_core::langpack::catalog());
    for w in a {
        let s = read_wav_16k(std::path::Path::new(&w))?;
        println!("{w}: {} samples", s.len());
        for c in vad_segments(&hub, &s)? {
            let r = hub.transcribe(&c.samples, None);
            println!("  {}-{}ms {:?}", c.start_ms, c.end_ms, r.map(|r| (r.lang, r.engine, r.text)));
        }
    }
    Ok(())
}
