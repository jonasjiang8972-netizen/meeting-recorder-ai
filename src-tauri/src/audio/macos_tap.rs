//! Rust side of the Core Audio Process Tap bridge (`macos/ProcessTap.swift`).

use super::rebind::Output;
use super::Sink;
use anyhow::{bail, Result};
use mra_core::audio_util::to_mono;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Arc, Mutex};

type Callback = extern "C" fn(*mut c_void, *const f32, i32, i32, f64);

extern "C" {
    fn mra_tap_start(cb: Callback, ctx: *mut c_void) -> i32;
    fn mra_tap_stop();
    fn mra_ask_mic_permission() -> bool;
    fn mra_output_device(uid: *mut c_char, name: *mut c_char, len: i32) -> f64;
}

/// The default output device, None while there is none.
pub fn output() -> Option<Output> {
    let (mut uid, mut name) = ([0 as c_char; 512], [0 as c_char; 512]);
    let rate = unsafe { mra_output_device(uid.as_mut_ptr(), name.as_mut_ptr(), 512) };
    // SAFETY: both buffers start zeroed and the bridge always terminates them.
    let text = |b: &[c_char; 512]| unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned();
    (rate > 0.0).then(|| Output { uid: text(&uid), rate: rate as u32, name: text(&name) })
}

/// Blocks while the permission prompt is open.
pub fn ask_mic_permission() -> bool {
    unsafe { mra_ask_mic_permission() }
}

struct Ctx {
    sink: Arc<Mutex<Sink>>,
}

extern "C" fn on_audio(ctx: *mut c_void, data: *const f32, frames: i32, channels: i32, rate: f64) {
    if ctx.is_null() || data.is_null() || frames <= 0 {
        return;
    }
    // SAFETY: ctx is the Box<Ctx> leaked in `Tap::start` and freed only after
    // `mra_tap_stop` has returned (no more callbacks).
    let ctx = unsafe { &*(ctx as *const Ctx) };
    let n = (frames * channels.max(1)) as usize;
    let samples = unsafe { std::slice::from_raw_parts(data, n) };
    let mono = to_mono(samples, channels.max(1) as usize);
    if let Ok(mut s) = ctx.sink.lock() {
        s(&mono, rate as u32);
    }
}

pub struct Tap {
    ctx: *mut Ctx,
}

// The raw pointer is only dereferenced by the audio callback.
unsafe impl Send for Tap {}

impl Tap {
    /// One tap at a time: drop the previous one first.
    pub fn start(sink: Arc<Mutex<Sink>>) -> Result<Self> {
        let ctx = Box::into_raw(Box::new(Ctx { sink }));
        let st = unsafe { mra_tap_start(on_audio, ctx as *mut c_void) };
        if st != 0 {
            unsafe { drop(Box::from_raw(ctx)) };
            bail!("system audio capture failed (OSStatus {st}). Check Privacy & Security → Audio Capture permission.");
        }
        Ok(Self { ctx })
    }

    pub fn stop(&mut self) {
        if self.ctx.is_null() {
            return;
        }
        unsafe {
            mra_tap_stop();
            drop(Box::from_raw(self.ctx));
        }
        self.ctx = std::ptr::null_mut();
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.stop();
    }
}
