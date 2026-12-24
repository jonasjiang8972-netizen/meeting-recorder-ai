//! Audio self-check (PRD 5.14): decides from measured levels whether a track
//! is usable, and watches for tracks that go silent during a recording.
//!
//! The web version has the same rules in crates/server/web/selfcheck.js; both
//! run the cases in resources/selfcheck_cases.json.

use crate::model::TrackKind;
use serde::{Deserialize, Serialize};

/// The person gets both results within this time, counted from capture start.
pub const LIMIT_MS: u64 = 15_000;
/// Levels are measured over windows of this length.
pub const WINDOW_MS: u64 = 100;

const MIC_PASS_DB: f32 = -45.0;
const MIC_PASS_WINDOWS: usize = 5;
/// Speech stands out from the room; a fan does not.
const MIC_ABOVE_ROOM_DB: f32 = 8.0;
const MIC_WEAK_DB: f32 = -70.0;
const SYSTEM_PASS_DB: f32 = -50.0;
const SYSTEM_WEAK_DB: f32 = -75.0;
const MIN_WINDOWS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    TooQuiet,
    NoSignal,
    DeviceUnavailable,
    PermissionDenied,
    /// Nobody spoke, or nothing was played: not a failure.
    Pending,
    Unsupported,
}

/// What was captured on one track so far.
#[derive(Debug, Clone, Default)]
pub struct Observed {
    /// Level of each window, dBFS.
    pub levels: Vec<f32>,
    /// Any sample other than exactly zero.
    pub nonzero: bool,
    /// Something that must be audible on this track has been played.
    pub prompted: bool,
}

/// Sound level of the room: the 20th percentile window.
fn room(levels: &[f32]) -> f32 {
    let mut v = levels.to_vec();
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 5).copied().unwrap_or(-90.0)
}

pub fn classify(track: TrackKind, o: &Observed) -> Verdict {
    let over = |db: f32| o.levels.iter().filter(|l| **l > db).count();
    match track {
        TrackKind::Mic => {
            if !o.nonzero {
                return Verdict::NoSignal;
            }
            let speech = room(&o.levels) + MIC_ABOVE_ROOM_DB;
            if over(speech.max(MIC_PASS_DB)) >= MIC_PASS_WINDOWS {
                Verdict::Pass
            } else if over(speech.max(MIC_WEAK_DB)) >= MIN_WINDOWS {
                Verdict::TooQuiet
            } else {
                Verdict::Pending
            }
        }
        TrackKind::System => {
            if over(SYSTEM_PASS_DB) >= MIN_WINDOWS {
                Verdict::Pass
            } else if over(SYSTEM_WEAK_DB) >= MIN_WINDOWS {
                Verdict::TooQuiet
            } else if o.prompted {
                Verdict::NoSignal
            } else {
                Verdict::Pending
            }
        }
    }
}

/// A track that was never heard is reported after this time (PRD 9).
const NEVER_HEARD_MS: u64 = 10_000;
const SILENT_MS: u64 = 60_000;
/// Sound this recent means a track is in use.
const RECENT_MS: u64 = 10_000;

/// Silence alarm while recording (C7). Times are recording time, so a pause
/// does not count. Driven by a timer: Windows delivers no audio at all while
/// nothing plays, so waiting for data would never report it.
#[derive(Debug, Default)]
pub struct SilenceWatch {
    alarmed: [bool; 2],
}

const TRACKS: [TrackKind; 2] = [TrackKind::Mic, TrackKind::System];

impl SilenceWatch {
    /// `heard`: when mic and system were last above the noise level.
    /// Returns changes: `true` = went silent, `false` = sound is back.
    pub fn check(&mut self, now: u64, heard: [Option<u64>; 2]) -> Vec<(TrackKind, bool)> {
        let mut out = Vec::new();
        for i in 0..2 {
            let quiet_for = |k: usize| now.saturating_sub(heard[k].unwrap_or(0));
            if self.alarmed[i] {
                if heard[i].is_some() && quiet_for(i) < RECENT_MS {
                    self.alarmed[i] = false;
                    out.push((TRACKS[i], false));
                }
                continue;
            }
            let silent = match heard[i] {
                None => now >= NEVER_HEARD_MS,
                // Both silent is just a quiet meeting.
                Some(_) => quiet_for(i) >= SILENT_MS && heard[1 - i].is_some() && quiet_for(1 - i) < RECENT_MS,
            };
            if silent {
                self.alarmed[i] = true;
                out.push((TRACKS[i], true));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn cases(key: &str) -> Vec<Value> {
        let v: Value = serde_json::from_str(include_str!("../../../resources/selfcheck_cases.json")).unwrap();
        v[key].as_array().unwrap().clone()
    }

    fn kind(v: &Value) -> TrackKind {
        serde_json::from_value(v.clone()).unwrap()
    }

    #[test]
    fn classify_cases() {
        for c in cases("classify") {
            let levels = c["levels"].as_array().unwrap().iter();
            let levels = levels.flat_map(|p| vec![p[0].as_f64().unwrap() as f32; p[1].as_u64().unwrap() as usize]).collect();
            let o = Observed { levels, nonzero: c["nonzero"].as_bool().unwrap(), prompted: c["prompted"].as_bool().unwrap() };
            let want: Verdict = serde_json::from_value(c["want"].clone()).unwrap();
            assert_eq!(classify(kind(&c["track"]), &o), want, "{}", c["name"]);
        }
    }

    #[test]
    fn watch_cases() {
        for c in cases("watch") {
            let mut w = SilenceWatch::default();
            let mut heard = [None; 2];
            let mut got = Vec::new();
            for s in 0..=c["until"].as_u64().unwrap() {
                for (i, t) in ["mic", "system"].iter().enumerate() {
                    let loud = c["loud"][t].as_array().unwrap().iter().any(|r| (r[0].as_u64().unwrap()..=r[1].as_u64().unwrap()).contains(&s));
                    if loud {
                        heard[i] = Some(s * 1000);
                    }
                }
                got.extend(w.check(s * 1000, heard).into_iter().map(|(t, on)| (s, t, on)));
            }
            let want: Vec<_> =
                c["want"].as_array().unwrap().iter().map(|x| (x[0].as_u64().unwrap(), kind(&x[1]), x[2].as_bool().unwrap())).collect();
            assert_eq!(got, want, "{}", c["name"]);
        }
    }
}
