//! Import of existing recordings (product PRD 5.13 V5, F-07). Decoding and
//! writing go packet by packet, so memory does not grow with the length.

use anyhow::{anyhow, bail, Context, Result};
use mra_core::audio_util::{to_mono, Resampler};
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const SR: u32 = 16_000;

/// File extensions offered in the open dialog.
pub const EXTENSIONS: &[&str] = &["mp3", "m4a", "wav", "mp4", "mov", "aac", "flac", "ogg", "mkv", "webm", "aiff", "aif", "m4b"];

/// Decodes the first audio track of `src` into a 16 kHz mono 16-bit WAV at
/// `dest` and returns its length in ms. `progress` gets 0.0–1.0; returning
/// false stops the import.
pub fn to_wav_16k(src: &Path, dest: &Path, progress: &mut dyn FnMut(f32) -> bool) -> Result<i64> {
    let file = std::fs::File::open(src).with_context(|| format!("open {}", src.display()))?;
    let mut hint = Hint::new();
    if let Some(e) = src.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(&hint, stream, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
        .map_err(|e| anyhow!("unsupported file: {e}"))?
        .format;
    // Video tracks have no sample rate.
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some())
        .ok_or_else(|| anyhow!("no audio track that can be read"))?;
    let id = track.id;
    let frames = track.codec_params.n_frames;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| anyhow!("unsupported audio codec: {e}"))?;

    let spec = hound::WavSpec { channels: 1, sample_rate: SR, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut wav = hound::WavWriter::create(dest, spec)?;
    let mut resampler: Option<(u32, Resampler)> = None;
    let mut buf: Option<SampleBuffer<f32>> = None;
    let (mut read, mut written, mut bad) = (0u64, 0u64, 0u32);
    let mut last = std::time::Instant::now();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            // A recording cut off mid-write still gives what was read so far.
            Err(e) if written > 0 => {
                bad += 1;
                let _ = e;
                break;
            }
            Err(e) => bail!("read failed: {e}"),
        };
        if packet.track_id() != id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(a) => a,
            // One damaged packet is a short gap, not a failed import.
            Err(Error::DecodeError(_)) => {
                bad += 1;
                continue;
            }
            Err(e) => bail!("decode failed: {e}"),
        };
        let spec = *audio.spec();
        read += audio.frames() as u64;
        if buf.as_ref().is_none_or(|b| b.capacity() < audio.capacity() * spec.channels.count()) {
            buf = Some(SampleBuffer::new(audio.capacity() as u64, spec));
        }
        let b = buf.as_mut().expect("just set");
        b.copy_interleaved_ref(audio);
        if resampler.as_ref().is_none_or(|r| r.0 != spec.rate) {
            resampler = Some((spec.rate, Resampler::new(spec.rate, SR)));
        }
        let mono = to_mono(b.samples(), spec.channels.count().max(1));
        for s in resampler.as_mut().expect("just set").1.process(&mono) {
            wav.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
            written += 1;
        }
        if last.elapsed().as_millis() > 250 {
            last = std::time::Instant::now();
            let f = frames.filter(|f| *f > 0).map_or(0.0, |f| (read as f32 / f as f32).min(1.0));
            if !progress(f) {
                bail!("cancelled");
            }
        }
    }
    wav.finalize()?;
    if written == 0 {
        bail!("no audio could be read ({bad} damaged packets)");
    }
    progress(1.0);
    Ok(written as i64 * 1000 / SR as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV with a 440 Hz tone.
    fn tone(path: &Path, sr: u32, channels: u16, secs: u32) {
        let spec = hound::WavSpec { channels, sample_rate: sr, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..sr * secs {
            let v = (i as f32 * 440.0 * std::f32::consts::TAU / sr as f32).sin() * 12_000.0;
            (0..channels).for_each(|_| w.write_sample(v as i16).unwrap());
        }
        w.finalize().unwrap();
    }

    fn check(path: &Path, secs: i64) {
        let r = hound::WavReader::open(path).unwrap();
        assert_eq!((r.spec().channels, r.spec().sample_rate), (1, 16_000));
        let s: Vec<i16> = r.into_samples().map(|s| s.unwrap()).collect();
        assert!((s.len() as i64 - secs * 16_000).abs() < 3_200, "{} samples", s.len());
        // Still a 440 Hz tone: about 880 zero crossings a second.
        let mid = &s[8_000..24_000];
        let zc = mid.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
        assert!((860..900).contains(&zc), "{zc} zero crossings");
    }

    #[test]
    fn stereo_wav_is_mixed_and_resampled() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a.wav"), d.path().join("b.wav"));
        tone(&a, 44_100, 2, 3);
        let ms = to_wav_16k(&a, &b, &mut |_| true).unwrap();
        assert!((ms - 3_000).abs() < 100, "{ms}");
        check(&b, 3);
    }

    #[test]
    fn unreadable_files_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a.mp3"), d.path().join("b.wav"));
        std::fs::write(&a, b"this is not audio").unwrap();
        assert!(to_wav_16k(&a, &b, &mut |_| true).is_err());
        assert!(to_wav_16k(&d.path().join("none.mp3"), &b, &mut |_| true).is_err());
    }

    /// Compressed formats need ffmpeg to make the sample; skipped without it.
    #[test]
    fn compressed_audio_and_video_files() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.wav");
        tone(&a, 48_000, 2, 3);
        for (name, args) in [
            ("a.mp3", vec!["-c:a", "libmp3lame"]),
            ("a.m4a", vec!["-c:a", "aac"]),
            ("a.flac", vec![]),
            ("a.ogg", vec!["-c:a", "libvorbis"]),
            ("v.mp4", vec!["-f", "lavfi", "-i", "color=c=black:s=64x64:d=3", "-c:a", "aac", "-shortest"]),
        ] {
            let f = d.path().join(name);
            let ok = std::process::Command::new("ffmpeg").args(["-loglevel", "error", "-y", "-i"]).arg(&a).args(&args).arg(&f).status();
            if !ok.is_ok_and(|s| s.success()) {
                eprintln!("skipped {name}: ffmpeg not usable");
                continue;
            }
            let out = d.path().join(format!("{name}.wav"));
            to_wav_16k(&f, &out, &mut |_| true).unwrap_or_else(|e| panic!("{name}: {e:#}"));
            check(&out, 3);
        }
    }
}
