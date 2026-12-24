//! Test sound for the audio self-check (PRD 5.14), played on the default output.

use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const NOTES: [f32; 3] = [523.25, 659.25, 783.99];
const NOTE_SECS: f32 = 0.55;
const AMPLITUDE: f32 = 0.25;

/// Three rising notes with soft edges.
fn samples(rate: u32) -> Vec<f32> {
    let n = (NOTE_SECS * rate as f32) as usize;
    let fade = (rate / 50) as f32;
    NOTES
        .iter()
        .flat_map(|hz| {
            (0..n).map(move |i| {
                let edge = (i.min(n - i) as f32 / fade).min(1.0);
                AMPLITUDE * edge * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin()
            })
        })
        .collect()
}

fn wait(stop: &AtomicBool, mut done: impl FnMut() -> Result<bool>, limit: Duration) -> Result<()> {
    let t0 = Instant::now();
    while !stop.load(Ordering::SeqCst) && t0.elapsed() < limit {
        if done()? {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    anyhow::bail!("test sound did not finish")
}

const LIMIT: Duration = Duration::from_secs(5);

/// Plays the sound; returns when it has finished, or early on `stop`.
///
/// The process tap leaves out this app's own sound, so a separate system
/// program has to play it.
#[cfg(target_os = "macos")]
pub fn play(stop: &AtomicBool) -> Result<()> {
    let path = std::env::temp_dir().join(format!("mra-test-sound-{}.wav", std::process::id()));
    let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&path, spec)?;
    for s in samples(48_000) {
        w.write_sample((s * 32767.0) as i16)?;
    }
    w.finalize()?;
    let mut child = std::process::Command::new("/usr/bin/afplay").arg(&path).spawn()?;
    let r = wait(
        stop,
        || match child.try_wait()? {
            Some(s) if s.success() => Ok(true),
            Some(s) => anyhow::bail!("afplay: {s}"),
            None => Ok(false),
        },
        LIMIT,
    );
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(&path);
    r
}

#[cfg(not(target_os = "macos"))]
pub fn play(stop: &AtomicBool) -> Result<()> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use std::sync::Arc;

    fn stream<T: SizedSample + FromSample<f32>>(
        dev: &cpal::Device,
        cfg: cpal::StreamConfig,
        finished: Arc<AtomicBool>,
        failed: Arc<AtomicBool>,
    ) -> Result<cpal::Stream> {
        let ch = cfg.channels.max(1) as usize;
        let mut sound = samples(cfg.sample_rate).into_iter();
        Ok(dev.build_output_stream::<T, _, _>(
            cfg,
            move |out: &mut [T], _| {
                for frame in out.chunks_mut(ch) {
                    let s = sound.next().unwrap_or_else(|| {
                        finished.store(true, Ordering::SeqCst);
                        0.0
                    });
                    frame.fill(T::from_sample(s));
                }
            },
            move |e| {
                tracing::warn!("test sound: {e}");
                failed.store(true, Ordering::SeqCst);
            },
            Some(Duration::from_secs(3)),
        )?)
    }

    let dev = cpal::default_host().default_output_device().ok_or_else(|| anyhow::anyhow!("no output device"))?;
    let cfg = dev.default_output_config()?;
    let (finished, failed) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (f, e) = (finished.clone(), failed.clone());
    let s = match cfg.sample_format() {
        SampleFormat::F32 => stream::<f32>(&dev, cfg.config(), f, e)?,
        SampleFormat::I16 => stream::<i16>(&dev, cfg.config(), f, e)?,
        SampleFormat::I32 => stream::<i32>(&dev, cfg.config(), f, e)?,
        SampleFormat::U16 => stream::<u16>(&dev, cfg.config(), f, e)?,
        other => anyhow::bail!("unsupported sample format {other:?}"),
    };
    s.play()?;
    let r = wait(
        stop,
        || {
            anyhow::ensure!(!failed.load(Ordering::SeqCst), "output device failed");
            Ok(finished.load(Ordering::SeqCst))
        },
        LIMIT,
    );
    if r.is_ok() {
        // The last buffer is still being played.
        std::thread::sleep(Duration::from_millis(100));
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use mra_core::audio_util::level_db;

    #[test]
    fn loud_enough_to_pass_and_never_clips() {
        let s = samples(48_000);
        assert!(s.iter().all(|x| x.abs() <= AMPLITUDE));
        let loud = s.chunks(4_800).filter(|w| level_db(w) > -30.0).count();
        assert!(loud >= 10, "{loud}");
    }
}
