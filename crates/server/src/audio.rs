//! Audio decoding (ffmpeg), WAV encoding for cloud ASR, chunking at quiet points.

use anyhow::{bail, Context, Result};
use std::path::Path;

pub const SR: u32 = 16_000;

/// Decodes any format ffmpeg understands (webm/opus from the browser, m4a,
/// mp3, wav…) to 16 kHz mono f32.
pub async fn decode_16k_mono(path: &Path) -> Result<Vec<f32>> {
    let out = tokio::process::Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-"])
        .output()
        .await
        .context("ffmpeg not found: install ffmpeg")?;
    if !out.status.success() {
        bail!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(out.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

/// Decodes only the given stretches (sample positions at 16 kHz, in order), so
/// taking one speaker out of a 2-hour recording needs little memory.
pub async fn decode_spans(path: &Path, spans: &[(usize, usize)]) -> Result<Vec<Vec<f32>>> {
    use tokio::io::AsyncReadExt;
    let mut child = tokio::process::Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .context("ffmpeg not found: install ffmpeg")?;
    let mut pipe = child.stdout.take().context("ffmpeg output")?;
    let end = spans.iter().map(|s| s.1).max().unwrap_or(0);
    let mut out: Vec<Vec<f32>> = vec![Vec::new(); spans.len()];
    // `at`: position of the first sample in `buf`; `buf` may end inside a sample.
    let (mut buf, mut have, mut at) = (vec![0u8; 256 * 1024], 0usize, 0usize);
    while at < end {
        let n = pipe.read(&mut buf[have..]).await?;
        if n == 0 {
            break;
        }
        have += n;
        let whole = have / 4;
        let sample = |i: usize| f32::from_le_bytes([buf[4 * i], buf[4 * i + 1], buf[4 * i + 2], buf[4 * i + 3]]);
        for (o, (a, b)) in out.iter_mut().zip(spans) {
            o.extend(((*a).max(at)..(*b).min(at + whole)).map(|i| sample(i - at)));
        }
        buf.copy_within(whole * 4..have, 0);
        have -= whole * 4;
        at += whole;
    }
    if at == 0 {
        bail!("ffmpeg could not read the audio");
    }
    Ok(out)
}

/// Re-encodes to mono Opus in Ogg (speech-tuned, ~11 MB per hour at 24 kbps).
pub async fn to_opus(input: &Path, output: &Path, kbps: u32) -> Result<()> {
    let tmp = output.with_extension("part");
    let out = tokio::process::Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(input)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "libopus", "-application", "voip", "-b:a"])
        .arg(format!("{}k", kbps.clamp(8, 64)))
        .args(["-f", "ogg"])
        .arg(&tmp)
        .output()
        .await
        .context("ffmpeg not found")?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&tmp);
        bail!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    std::fs::rename(&tmp, output)?;
    Ok(())
}

/// 16-bit PCM WAV, the most widely accepted upload format for cloud ASR.
pub fn wav_bytes(samples: &[f32], sr: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&sr.to_le_bytes());
    v.extend_from_slice(&(sr * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    v
}

/// Splits audio into pieces of at most `max_s` seconds, cutting at the
/// quietest 100 ms window in the last 20 % of each piece so words are not
/// cut in half. Returns (start_sample, end_sample).
pub fn split_at_quiet(samples: &[f32], sr: u32, max_s: f32) -> Vec<(usize, usize)> {
    let max = (max_s * sr as f32) as usize;
    let win = (sr / 10) as usize;
    let mut out = Vec::new();
    let mut start = 0;
    while samples.len() - start > max {
        let search_from = start + max * 4 / 5;
        let search_to = start + max;
        let mut best = search_to;
        let mut best_e = f32::MAX;
        let mut i = search_from;
        while i + win <= search_to {
            let e: f32 = samples[i..i + win].iter().map(|x| x * x).sum();
            if e < best_e {
                best_e = e;
                best = i + win / 2;
            }
            i += win / 2;
        }
        out.push((start, best));
        start = best;
    }
    if start < samples.len() {
        out.push((start, samples.len()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, secs: f32) -> Vec<f32> {
        (0..(secs * SR as f32) as usize)
            .map(|i| {
                let t = i as f32 / SR as f32;
                0.3 * (2.0 * std::f32::consts::PI * hz * t).sin() + 0.1 * (4.0 * std::f32::consts::PI * hz * t).sin()
            })
            .collect()
    }

    #[test]
    fn split_cuts_at_silence() {
        let mut s = tone(200.0, 9.0);
        // Silence at 8.5 s .. 8.7 s
        for v in &mut s[(8.5 * 16000.0) as usize..(8.7 * 16000.0) as usize] {
            *v = 0.0;
        }
        let parts = split_at_quiet(&s, SR, 10.0 * 0.9);
        assert_eq!(parts.len(), 1 + usize::from(s.len() > 144000));
        let parts = split_at_quiet(&s, SR, 8.8);
        assert_eq!(parts.len(), 2);
        let cut = parts[0].1 as f32 / 16000.0;
        assert!((8.5..=8.7).contains(&cut), "{cut}");
        assert_eq!(parts[1].1, s.len());
    }

    #[tokio::test]
    async fn spans_match_a_full_decode() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.wav");
        std::fs::write(&p, wav_bytes(&tone(200.0, 12.0), SR)).unwrap();
        let all = decode_16k_mono(&p).await.unwrap();
        let spans = [(100, 9_000), (70_001, 140_003), (all.len() - 5, all.len() + 50), (900_000, 900_010)];
        let got = decode_spans(&p, &spans).await.unwrap();
        for (g, (a, b)) in got.iter().zip(spans) {
            assert_eq!(g[..], all[a.min(all.len())..b.min(all.len())]);
        }
    }

    #[test]
    fn wav_header() {
        let w = wav_bytes(&[0.0, 0.5, -0.5], 16000);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 6);
    }
}
