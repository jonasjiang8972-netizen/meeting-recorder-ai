//! Audio decoding (ffmpeg), WAV encoding for cloud ASR, chunking at quiet
//! points, and a pitch-based male/female voice estimate.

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

/// Median fundamental frequency (Hz) of voiced 40 ms frames, by
/// autocorrelation in the 70–350 Hz range. None if too little voiced audio.
pub fn median_pitch(samples: &[f32], sr: u32) -> Option<f32> {
    let frame = (sr as usize) * 40 / 1000;
    let min_lag = sr as usize / 350;
    let max_lag = sr as usize / 70;
    let mut pitches = Vec::new();
    let mut i = 0;
    while i + frame + max_lag <= samples.len() && pitches.len() < 2000 {
        let x = &samples[i..i + frame + max_lag];
        let energy: f32 = x[..frame].iter().map(|v| v * v).sum::<f32>() / frame as f32;
        if energy > 1e-4 {
            let r0: f32 = x[..frame].iter().map(|v| v * v).sum();
            let rs: Vec<f32> = (min_lag..=max_lag).map(|lag| (0..frame).map(|k| x[k] * x[k + lag]).sum::<f32>() / r0).collect();
            let peak = rs.iter().cloned().fold(0.0f32, f32::max);
            // Smallest lag that is a local peak close to the global one: avoids
            // picking a sub-harmonic (2x, 3x the period).
            let mut best = 0.0f32;
            let mut best_lag = 0;
            for i in 1..rs.len().saturating_sub(1) {
                if rs[i] >= 0.9 * peak && rs[i] >= rs[i - 1] && rs[i] >= rs[i + 1] {
                    best = rs[i];
                    best_lag = min_lag + i;
                    break;
                }
            }
            let r0 = 1.0;
            if best_lag > 0 && best / r0 > 0.5 {
                pitches.push(sr as f32 / best_lag as f32);
            }
        }
        i += frame;
    }
    if pitches.len() < 10 {
        return None;
    }
    pitches.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(pitches[pitches.len() / 2])
}

/// "male" / "female" / "" from median pitch. Typical adult male F0 is
/// 85–155 Hz and female 165–255 Hz; the gap in between stays unlabelled.
pub fn gender_from_pitch(f0: Option<f32>) -> &'static str {
    match f0 {
        Some(f) if f < 160.0 => "male",
        Some(f) if f > 170.0 => "female",
        _ => "",
    }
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
    fn pitch_and_gender() {
        let f = median_pitch(&tone(120.0, 2.0), SR).unwrap();
        assert!((f - 120.0).abs() < 5.0, "{f}");
        assert_eq!(gender_from_pitch(Some(f)), "male");
        let f = median_pitch(&tone(220.0, 2.0), SR).unwrap();
        assert!((f - 220.0).abs() < 8.0, "{f}");
        assert_eq!(gender_from_pitch(Some(f)), "female");
        assert_eq!(median_pitch(&vec![0.0; 32000], SR), None);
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

    #[test]
    fn wav_header() {
        let w = wav_bytes(&[0.0, 0.5, -0.5], 16000);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 6);
    }
}
