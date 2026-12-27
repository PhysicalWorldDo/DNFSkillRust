//! Exact runtime clip clock rules from legacy `web/engine.mjs::clipAtRate` and
//! `frameAt`.
//!
//! Time stays in floating-point milliseconds. The legacy controller subdivides
//! a 19.5 ms world step into e.g. 4.875 ms collision slices, which the older
//! half-millisecond `Tick` type cannot represent.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipFrame {
    /// Original frame index; scaling preserves it.
    pub frame: i32,
    pub start_ms: f64,
    pub end_ms: f64,
    #[serde(default)]
    pub attack_boxes: Vec<[f32; 6]>,
    #[serde(default)]
    pub has_screen_events: bool,
}

impl ClipFrame {
    pub fn duration_ms(&self) -> f64 {
        self.end_ms - self.start_ms
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub path: String,
    pub duration_ms: f64,
    pub frames: Vec<ClipFrame>,
    #[serde(default)]
    pub looped: bool,
}

impl Clip {
    /// Build an unscaled clip from frames that already carry absolute
    /// `start_ms` / `end_ms`. The last frame end defines the duration.
    pub fn new(path: impl Into<String>, frames: Vec<ClipFrame>, looped: bool) -> Option<Self> {
        if frames.is_empty() {
            return None;
        }
        let mut previous = None;
        for frame in &frames {
            if !frame.start_ms.is_finite()
                || !frame.end_ms.is_finite()
                || frame.start_ms < 0.0
                || frame.end_ms < frame.start_ms
            {
                return None;
            }
            if previous.is_some_and(|start| frame.start_ms < start) {
                return None;
            }
            previous = Some(frame.start_ms);
        }
        let duration_ms = frames.last()?.end_ms;
        Some(Self {
            path: path.into(),
            duration_ms,
            frames,
            looped,
        })
    }

    /// Port of legacy `clipAtRate(clip, rate)`:
    /// `percent = fround(rate * 100)`, and each frame duration is
    /// `trunc(fround((endMs-startMs) * 100) / percent)` accumulated in order.
    ///
    /// The division is performed on the exact f32 numerator/denominator as JS
    /// Numbers, then truncated. `rate == 1` returns the unchanged clip.
    pub fn at_rate(&self, rate: f64) -> Option<Self> {
        self.at_rate_until(rate, None)
    }

    /// A measured end time can keep the terminal pose of a fast-forwarded
    /// motion on screen when every per-frame delay truncates to zero. The
    /// duration already uses world time and never changes normal frame rates.
    pub fn at_rate_until(&self, rate: f64, life_ms: Option<f64>) -> Option<Self> {
        if !rate.is_finite() || rate <= 0.0 {
            return None;
        }
        if rate == 1.0 {
            return Some(self.clone());
        }
        let percent = (rate * 100.0) as f32;
        if !percent.is_finite() || percent <= 0.0 {
            return None;
        }
        let percent = f64::from(percent);
        let mut end = 0.0f64;
        let mut frames = Vec::with_capacity(self.frames.len());
        for frame in &self.frames {
            let start_ms = end;
            let numerator = f64::from(((frame.end_ms - frame.start_ms) * 100.0) as f32);
            end += (numerator / percent).trunc();
            frames.push(ClipFrame {
                start_ms,
                end_ms: end,
                ..frame.clone()
            });
        }
        if end == 0. && self.duration_ms > 0. {
            end = life_ms.filter(|ms| ms.is_finite() && *ms > 0. && *ms <= MAX_SAFE_INTEGER)?;
            frames.last_mut()?.end_ms = end;
        } else if !end.is_finite() || end <= 0.0 || end > MAX_SAFE_INTEGER || end.fract() != 0.0 {
            return None;
        }
        Some(Self {
            path: self.path.clone(),
            duration_ms: end,
            frames,
            looped: self.looped,
        })
    }

    /// Port of `frameAt(clip, t, cycle)` with half-open frame boundaries.
    pub fn frame_at(&self, mut time_ms: f64, cycle: bool) -> Option<&ClipFrame> {
        if self.frames.is_empty() || !time_ms.is_finite() || time_ms < 0.0 {
            return None;
        }
        if self.duration_ms > 0.0 && time_ms >= self.duration_ms {
            if !cycle {
                return None;
            }
            time_ms %= self.duration_ms;
        }
        let mut lo = 0usize;
        let mut hi = self.frames.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            let start = self.frames[mid].start_ms;
            if start <= time_ms {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let frame = self.frames.get(lo.checked_sub(1)?)?;
        let ordering = time_ms.partial_cmp(&frame.end_ms).unwrap_or(Ordering::Less);
        (ordering == Ordering::Less || self.duration_ms <= 0.0).then_some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Clip {
        Clip::new(
            "character/test/example.ani",
            vec![
                ClipFrame {
                    frame: 0,
                    start_ms: 0.0,
                    end_ms: 40.0,
                    attack_boxes: vec![[0.0, 0.0, 0.0, 10.0, 10.0, 10.0]],
                    has_screen_events: false,
                },
                ClipFrame {
                    frame: 1,
                    start_ms: 40.0,
                    end_ms: 100.0,
                    attack_boxes: vec![],
                    has_screen_events: true,
                },
                ClipFrame {
                    frame: 2,
                    start_ms: 100.0,
                    end_ms: 100.0,
                    attack_boxes: vec![],
                    has_screen_events: false,
                },
            ],
            false,
        )
        .unwrap()
    }

    #[test]
    fn hold_only_when_all_scaled_delays_collapse_and_the_end_is_known() {
        let c = clip();
        assert!(c.at_rate(901.76).is_none());
        let held = c.at_rate_until(901.76, Some(6.237)).unwrap();
        assert_eq!(held.frame_at(0., false).unwrap().frame, 2);
        assert_eq!(held.frame_at(6.23, false).unwrap().frame, 2);
        assert!(held.frame_at(6.237, false).is_none());
        assert!(held.frames.iter().all(|frame| frame.start_ms == 0.));
        assert_eq!(c.at_rate_until(2., Some(6.237)).unwrap().duration_ms, 50.);
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            assert!(c.at_rate_until(901.76, Some(invalid)).is_none());
        }
    }

    #[test]
    fn scaling_matches_the_legacy_f32_then_truncate_per_frame_rule() {
        // Legacy clipAtRate([40,60,0] ms, 1.695):
        // percent=f32(169.5)=169.5; 40*100=4000 -> trunc(4000/169.5)=23;
        // 60*100=6000 -> trunc(6000/169.5)=35; zero frame stays zero.
        let scaled = clip().at_rate(1.695).unwrap();
        assert_eq!(
            scaled
                .frames
                .iter()
                .map(|frame| (frame.start_ms, frame.end_ms))
                .collect::<Vec<_>>(),
            vec![(0.0, 23.0), (23.0, 58.0), (58.0, 58.0)]
        );
        assert_eq!(scaled.duration_ms, 58.0);
        assert_eq!(scaled.frames[0].frame, 0);
        assert_eq!(scaled.frames[0].attack_boxes.len(), 1);
        assert!(scaled.frames[1].has_screen_events);
    }

    #[test]
    fn rate_one_is_lossless_and_invalid_rates_are_rejected() {
        let source = clip();
        assert_eq!(source.at_rate(1.0).unwrap(), source);
        assert!(source.at_rate(0.0).is_none());
        assert!(source.at_rate(-1.0).is_none());
        assert!(source.at_rate(f64::NAN).is_none());
        assert!(source.at_rate(f64::INFINITY).is_none());
    }

    #[test]
    fn frame_lookup_is_half_open_and_cycles_only_when_requested() {
        let scaled = clip().at_rate(1.695).unwrap();
        assert_eq!(scaled.frame_at(0.0, false).unwrap().frame, 0);
        assert_eq!(scaled.frame_at(22.999, false).unwrap().frame, 0);
        assert_eq!(scaled.frame_at(23.0, false).unwrap().frame, 1);
        assert_eq!(scaled.frame_at(57.999, false).unwrap().frame, 1);
        // Frame 2 is zero length and cannot be observed as a current frame.
        assert!(scaled.frame_at(58.0, false).is_none());
        assert!(scaled.frame_at(-0.001, false).is_none());
        // Cycling wraps a full duration, landing again on frame zero.
        assert_eq!(scaled.frame_at(58.0, true).unwrap().frame, 0);
        assert_eq!(scaled.frame_at(80.5, true).unwrap().frame, 0);
        assert_eq!(scaled.frame_at(58.0 + 23.0, true).unwrap().frame, 1);
        assert_eq!(scaled.frame_at(116.0, true).unwrap().frame, 0);
    }

    #[test]
    fn f32_boundary_for_near_one_rate_keeps_legacy_truncation() {
        // f32 rounding of rate*100 is observable: 1.00000001 -> 100.00000(f32)
        // while 1.0001 -> 100.01; both must use the f32 percent, not an f64 one.
        let at = clip().at_rate(1.0001).unwrap();
        // Legacy `clipAtRate` gives [0,39], [39,98], [98,98] here.
        assert_eq!(at.duration_ms, 98.0);
        assert_eq!(at.frames[0].end_ms, 39.0);
        assert_eq!(at.frames[1].end_ms, 98.0);
    }
}
