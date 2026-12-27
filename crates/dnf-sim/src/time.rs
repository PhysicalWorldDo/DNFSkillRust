use dnf_core::Tick;
use dnf_script::MotionScript;

/// The first compatibility clock uses half-millisecond ticks.
///
/// The legacy laboratory advances its world every 19.5 ms and records event
/// times on a half-millisecond grid. The unit is a clock-profile choice, not
/// a property of `Tick` itself.
pub const TICKS_PER_MS: u64 = 2;
pub const WORLD_STEP_TICKS: u64 = 39; // 19.5 ms

pub fn ms_to_ticks(ms: f64) -> Tick {
    Tick((ms * TICKS_PER_MS as f64).round() as u64)
}

pub fn ticks_to_ms(tick: Tick) -> f64 {
    tick.0 as f64 / TICKS_PER_MS as f64
}

/// Frame boundaries after the original per-frame single-precision rate formula.
///
/// Each source frame duration is scaled independently:
/// `trunc(f32(f32(duration_ms * 100) / rate_percent))`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameClock {
    frames: Vec<(Tick, Tick)>,
    duration: Tick,
}

impl FrameClock {
    /// `rate_schedule` contains `(first_frame_index, percent)` entries.
    /// Entries apply from their frame onward until another entry takes over.
    pub fn new(motion: &MotionScript, rate_schedule: &[(u32, f32)]) -> Self {
        let mut schedule = rate_schedule.to_vec();
        schedule.sort_by_key(|(from, _)| *from);
        let mut elapsed_ms = 0u64;
        let mut frames = Vec::with_capacity(motion.frames.len());
        for (index, frame) in motion.frames.iter().enumerate() {
            let percent = schedule
                .iter()
                .rev()
                .find(|(from, _)| *from <= index as u32)
                .map(|(_, percent)| *percent)
                .unwrap_or(100.0);
            debug_assert!(percent > 0.0 && percent.is_finite());
            let scaled = ((frame.duration_ms * 100.0) / percent).trunc() as u64;
            let start = Tick(elapsed_ms * TICKS_PER_MS);
            elapsed_ms += scaled;
            let end = Tick(elapsed_ms * TICKS_PER_MS);
            frames.push((start, end));
        }
        Self {
            frames,
            duration: Tick(elapsed_ms * TICKS_PER_MS),
        }
    }

    pub fn duration(&self) -> Tick {
        self.duration
    }

    pub fn frame_at(&self, local: Tick) -> Option<usize> {
        if local >= self.duration {
            return None;
        }
        let next = self.frames.partition_point(|(start, _)| *start <= local);
        next.checked_sub(1).filter(|i| local < self.frames[*i].1)
    }

    pub fn starts(&self) -> &[(Tick, Tick)] {
        &self.frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_script::{FrameScript, MotionScript};

    fn motion(durations: &[f32]) -> MotionScript {
        MotionScript {
            id: "test".into(),
            schema: 1,
            frames: durations
                .iter()
                .enumerate()
                .map(|(i, duration)| FrameScript {
                    index: i as u32,
                    duration_ms: *duration,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn scales_each_frame_with_single_precision_and_truncation() {
        let clock = FrameClock::new(&motion(&[60.0, 60.0, 100.0]), &[(0, 169.5)]);
        assert_eq!(clock.starts()[0], (Tick(0), Tick(70)));
        assert_eq!(clock.starts()[1], (Tick(70), Tick(140)));
        assert_eq!(clock.starts()[2], (Tick(140), Tick(256)));
        assert_eq!(clock.duration(), Tick(256));
    }

    #[test]
    fn supports_a_rate_switch_inside_one_animation() {
        let m = motion(&[24.0; 17]);
        let clock = FrameClock::new(&m, &[(0, 250.0), (15, 169.5)]);
        assert_eq!(clock.starts()[8].0, Tick(144)); // 72 ms
        assert_eq!(clock.starts()[15].0, Tick(270)); // 135 ms
        assert_eq!(clock.duration(), Tick(326)); // 163 ms for this synthetic sample
        assert_eq!(clock.frame_at(Tick(326)), None);
    }
}
