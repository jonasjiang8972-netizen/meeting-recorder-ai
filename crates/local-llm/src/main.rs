//! `mra-local-llm MODEL.gguf THREADS`: reads one `Job` line from stdin and
//! writes `Reply` lines to stdout. Quits when stdin closes, so it never
//! outlives the app.

use mra_core::local_minutes::{run, Job, Reply};
use std::io::{BufRead, Read, Write};

fn say(r: &Reply) {
    let mut out = std::io::stdout().lock();
    let line = serde_json::to_string(r).expect("plain data");
    if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
        std::process::exit(1);
    }
}

fn work() -> anyhow::Result<mra_core::model::Minutes> {
    let a: Vec<String> = std::env::args().collect();
    anyhow::ensure!(a.len() == 3, "usage: mra-local-llm MODEL.gguf THREADS");
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let job: Job = serde_json::from_str(&line)?;
    std::thread::spawn(|| {
        let _ = std::io::stdin().lock().read_to_end(&mut Vec::new());
        std::process::exit(1);
    });
    let mut model = mra_local_llm::LocalLlm::load(std::path::Path::new(&a[1]), a[2].parse()?, Default::default())?;
    run(&mut model, &job.segments, job.ui, &|done, total| say(&Reply::Progress(done, total)), &|| false)
}

fn main() {
    let r = work();
    let ok = r.is_ok();
    say(&r.map_or_else(|e| Reply::Error(format!("{e:#}")), Reply::Minutes));
    // Not a normal return: the stdin thread is still blocked in a read.
    std::process::exit(if ok { 0 } else { 1 });
}
