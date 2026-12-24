//! Run log in the data folder (PRD 5.12 S10): installed builds have no
//! console, so a freeze left no trace. Never log transcripts or secrets.

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Window, WindowEvent};
use tracing_subscriber::fmt::writer::MakeWriterExt;
use tracing_subscriber::EnvFilter;

const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Opens logs/app.log; a large one from earlier runs becomes app.old.log.
fn open(data_dir: &Path) -> std::io::Result<File> {
    let dir = data_dir.join("logs");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("app.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        std::fs::rename(&path, dir.join("app.old.log"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

pub fn init(data_dir: &Path) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    let log = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false);
    match open(data_dir) {
        Ok(f) => log.with_writer(std::io::stdout.and(Mutex::new(f))).init(),
        Err(e) => {
            log.init();
            tracing::warn!("no log file: {e}");
        }
    }
}

/// Logs when the main window is minimized and restored, which on Windows comes
/// as a resize (the size itself is the web view's and stays the same).
pub fn window_event(window: &Window, event: &WindowEvent) {
    static MINIMIZED: AtomicBool = AtomicBool::new(false);
    if !matches!(event, WindowEvent::Resized(_)) || window.label() != "main" {
        return;
    }
    let now = window.is_minimized().unwrap_or(false);
    if MINIMIZED.swap(now, Ordering::Relaxed) != now {
        tracing::info!("window {}", if now { "minimized" } else { "restored" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn appends_and_rotates() {
        let dir = std::env::temp_dir().join(format!("mra-log-{}", uuid::Uuid::new_v4()));
        let size = |n: &str| std::fs::metadata(dir.join("logs").join(n)).map(|m| m.len()).ok();
        open(&dir).unwrap().write_all(b"one").unwrap();
        open(&dir).unwrap().write_all(b"two").unwrap();
        assert_eq!((size("app.log"), size("app.old.log")), (Some(6), None));
        open(&dir).unwrap().set_len(MAX_BYTES + 1).unwrap();
        open(&dir).unwrap();
        assert_eq!((size("app.log"), size("app.old.log")), (Some(0), Some(MAX_BYTES + 1)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
