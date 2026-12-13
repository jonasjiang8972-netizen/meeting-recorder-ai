//! Model / language-pack downloads (F-17, architecture PRD 10): resumable
//! HTTP Range downloads, SHA-256 verification, `.tar.bz2` extraction, mainland
//! China mirror, progress events. Packs can be deleted to free disk space.

use anyhow::{anyhow, bail, Result};
use futures::StreamExt;
use mra_core::langpack::Catalog;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub pack: String,
    pub file: String,
    pub done: u64,
    pub total: u64,
    pub stage: &'static str, // downloading | verifying | extracting | done | error
    pub message: Option<String>,
}

pub type ProgressFn = std::sync::Arc<dyn Fn(DownloadProgress) + Send + Sync>;

fn sha256_file(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}

/// Downloads `url` to `dest`, resuming from `dest.part` when present.
pub async fn download(url: &str, dest: &Path, sha256: &str, pack: &str, progress: &ProgressFn) -> Result<()> {
    let part = dest.with_extension(format!("{}part", dest.extension().map(|e| format!("{}.", e.to_string_lossy())).unwrap_or_default()));
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let client = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(15)).build()?;
    let mut req = client.get(url);
    if have > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
    }
    let resp = req.send().await?;
    let status = resp.status();
    if !(status.is_success() || status.as_u16() == 206) {
        bail!("HTTP {status} for {url}");
    }
    let resumed = status.as_u16() == 206;
    let total = resp.content_length().map(|l| if resumed { l + have } else { l }).unwrap_or(0);
    let mut file = std::fs::OpenOptions::new().create(true).append(resumed).write(true).truncate(!resumed).open(&part)?;
    let mut done = if resumed { have } else { 0 };
    let name = dest.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut stream = resp.bytes_stream();
    let mut last = std::time::Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk)?;
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 250 {
            progress(DownloadProgress { pack: pack.into(), file: name.clone(), done, total, stage: "downloading", message: None });
            last = std::time::Instant::now();
        }
    }
    file.flush()?;
    drop(file);
    if !sha256.is_empty() {
        progress(DownloadProgress { pack: pack.into(), file: name.clone(), done, total, stage: "verifying", message: None });
        let got = sha256_file(&part)?;
        if !got.eq_ignore_ascii_case(sha256) {
            std::fs::remove_file(&part)?;
            bail!("checksum mismatch for {name}");
        }
    }
    std::fs::rename(&part, dest)?;
    Ok(())
}

pub fn extract_tar_bz2(archive: &Path, into: &Path) -> Result<()> {
    let f = std::fs::File::open(archive)?;
    let dec = bzip2::read::BzDecoder::new(std::io::BufReader::new(f));
    let mut ar = tar::Archive::new(dec);
    // `unpack` refuses entries escaping `into`.
    ar.unpack(into)?;
    Ok(())
}

pub async fn install_pack(catalog: &Catalog, models_dir: &Path, pack_id: &str, cn_mirror: bool, progress: ProgressFn) -> Result<()> {
    std::fs::create_dir_all(models_dir)?;
    // Common files (VAD) first.
    for c in &catalog.common {
        let dest = models_dir.join(&c.file);
        if !dest.exists() {
            download(&catalog.url(&c.file, cn_mirror), &dest, &c.sha256, pack_id, &progress).await?;
        }
    }
    for id in catalog.with_dependencies(pack_id) {
        let p = catalog.pack(&id).ok_or_else(|| anyhow!("unknown pack {id}"))?;
        let dir = models_dir.join(&p.dir);
        if p.files.values().all(|f| dir.join(f).exists()) {
            continue;
        }
        let archive = models_dir.join(&p.archive);
        let res = download(&catalog.url(&p.archive, cn_mirror), &archive, &p.sha256, &id, &progress).await;
        if let Err(e) = res {
            if cn_mirror {
                // Mirror may lag behind; fall back to the primary source.
                download(&catalog.url(&p.archive, false), &archive, &p.sha256, &id, &progress).await.map_err(|e2| anyhow!("{e}; {e2}"))?;
            } else {
                return Err(e);
            }
        }
        progress(DownloadProgress { pack: id.clone(), file: p.archive.clone(), done: 0, total: 0, stage: "extracting", message: None });
        let (a, m) = (archive.clone(), models_dir.to_path_buf());
        tokio::task::spawn_blocking(move || extract_tar_bz2(&a, &m)).await??;
        let _ = std::fs::remove_file(&archive);
        progress(DownloadProgress { pack: id.clone(), file: p.archive.clone(), done: 1, total: 1, stage: "done", message: None });
    }
    Ok(())
}

pub fn remove_pack(catalog: &Catalog, models_dir: &Path, pack_id: &str) -> Result<()> {
    let p = catalog.pack(pack_id).ok_or_else(|| anyhow!("unknown pack"))?;
    if p.required {
        bail!("the core pack cannot be removed");
    }
    let dir: PathBuf = models_dir.join(&p.dir);
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}
