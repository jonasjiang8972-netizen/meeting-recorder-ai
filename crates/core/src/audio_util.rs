//! Small DSP helpers used by the capture path: resampling to 16 kHz mono,
//! level metering, and speaker-echo detection (F-06).

/// Down-mixes interleaved frames to mono.
pub fn to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks(channels)
        .map(|f| f.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Streaming linear resampler. Good enough for ASR input (16 kHz); the
/// archive keeps the device's native rate.
pub struct Resampler {
    from: f64,
    to: f64,
    pos: f64,
    last: f32,
}

impl Resampler {
    pub fn new(from_hz: u32, to_hz: u32) -> Self {
        Self { from: from_hz as f64, to: to_hz as f64, pos: 0.0, last: 0.0 }
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        if (self.from - self.to).abs() < f64::EPSILON {
            return input.to_vec();
        }
        let step = self.from / self.to;
        // Virtual buffer: [last, input...]; `pos` indexes it.
        let at = |k: usize| if k == 0 { self.last } else { input[k - 1] };
        let mut out = Vec::with_capacity((input.len() as f64 / step) as usize + 1);
        while self.pos < input.len() as f64 {
            let i = self.pos.floor() as usize;
            let frac = (self.pos - i as f64) as f32;
            let (a, b) = (at(i), at(i + 1));
            out.push(a + (b - a) * frac);
            self.pos += step;
        }
        self.pos -= input.len() as f64;
        if let Some(l) = input.last() {
            self.last = *l;
        }
        out
    }
}

/// RMS level in dBFS, clamped to [-90, 0].
pub fn level_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -90.0;
    }
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    (20.0 * rms.max(1e-9).log10()).clamp(-90.0, 0.0)
}

/// Maximum normalised cross-correlation of two equally sampled windows over
/// lags 0..=max_lag (system audio leaking into the mic arrives later).
/// > ~0.6 sustained over several windows means "playing through speakers".
pub fn echo_correlation(system: &[f32], mic: &[f32], max_lag: usize) -> f32 {
    let n = system.len().min(mic.len());
    if n < 256 {
        return 0.0;
    }
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>().sqrt();
    let es = energy(&system[..n]);
    if es < 1e-3 {
        return 0.0;
    }
    let mut best = 0.0f32;
    let step = (max_lag / 64).max(1);
    let mut lag = 0;
    while lag <= max_lag.min(n / 2) {
        let a = &system[..n - lag];
        let b = &mic[lag..n];
        let eb = energy(b);
        if eb > 1e-3 {
            let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            best = best.max(dot / (energy(a) * eb));
        }
        lag += step;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_length() {
        let mut r = Resampler::new(48_000, 16_000);
        let mut total = 0;
        for _ in 0..100 {
            total += r.process(&vec![0.5; 480]).len();
        }
        assert!((total as i64 - 16_000).abs() <= 2, "{total}");
    }

    #[test]
    fn resample_preserves_dc() {
        let mut r = Resampler::new(44_100, 16_000);
        let out = r.process(&vec![0.25; 4410]);
        assert!(out.iter().skip(1).all(|v| (v - 0.25).abs() < 1e-5));
    }

    #[test]
    fn mono() {
        assert_eq!(to_mono(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }

    #[test]
    fn echo_detection() {
        let sys: Vec<f32> = (0..16_000).map(|i| ((i as f32) * 0.013).sin() * ((i * 7 % 13) as f32 / 13.0)).collect();
        let mut mic = vec![0.0; 160];
        mic.extend(sys.iter().map(|v| v * 0.3));
        assert!(echo_correlation(&sys, &mic, 1600) > 0.8);
        let noise: Vec<f32> = (0..16_000).map(|i| ((i * 7919 % 1000) as f32 / 1000.0) - 0.5).collect();
        assert!(echo_correlation(&sys, &noise, 1600) < 0.3);
    }

    #[test]
    fn levels() {
        assert!(level_db(&[0.0; 100]) <= -89.0);
        assert!((level_db(&[1.0; 100])).abs() < 0.01);
    }
}
