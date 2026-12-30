use crate::media::Marker;
use dnf_script::BlendMode;

use super::World;

pub(super) struct ScreenShake {
    at: f64,
    duration: f64,
    power: f64,
}

impl ScreenShake {
    // StageBoard looks back 1100 ms in raw simulation time. The screen
    // command itself starts at the nearest integer millisecond.
    pub(super) fn active_until(&self, now: f64) -> bool {
        now - self.at <= 1100. && now < self.at.round() + self.duration
    }
}

pub(super) struct ScreenFlash {
    at: f64,
    fade_in: f64,
    hold: f64,
    fade_out: f64,
    color: [u8; 4],
    top: bool,
    blend: BlendMode,
}

impl ScreenFlash {
    pub(super) fn end(&self) -> f64 {
        self.at + self.fade_in + self.hold + self.fade_out
    }

    fn sample(&self, now: f64) -> Option<[u8; 4]> {
        if now < self.at || now >= self.end() {
            return None;
        }
        let elapsed = now - self.at;
        let peak = f32::from(self.color[3]);
        let last = self.fade_in + self.hold;
        let alpha = if elapsed < self.fade_in {
            peak * elapsed as f32 / self.fade_in as f32
        } else if elapsed < last {
            peak
        } else {
            peak + (-peak * (elapsed - last) as f32 / self.fade_out as f32)
        };
        let alpha = alpha as u8;
        (alpha != 0).then_some([self.color[0], self.color[1], self.color[2], alpha])
    }
}

impl World {
    pub(super) fn add_shake(&mut self, duration: f64, power: f64) {
        if !(1.0..=f64::from(i32::MAX)).contains(&duration)
            || duration.fract() != 0.
            || !power.is_finite()
            || power <= 0.
        {
            return;
        }
        self.shakes.push(ScreenShake {
            at: self.now,
            duration,
            power: power.min(4.),
        });
    }

    /// Stage translation in logical pixels, positive right and down.
    /// Sampling the simulation clock keeps paused and replayed poses stable.
    pub fn screen_shake(&self) -> [f32; 2] {
        let now = self.time();
        let mut power = 0.;
        let mut phase = 0.;
        for shake in &self.shakes {
            let elapsed = now - shake.at.round();
            if elapsed < 0. || !shake.active_until(now) {
                continue;
            }
            let strength = shake.power * (1. - elapsed / shake.duration);
            if strength > power {
                power = strength;
                phase = elapsed;
            }
        }
        [
            (power * (phase * 0.037 + 0.84).sin()) as f32,
            (power * 0.52 * (phase * 0.046).cos()) as f32,
        ]
    }

    pub(super) fn dim_room(&mut self, alpha: u8, fade_in: u32, hold: u32, fade_out: u32) {
        self.flashes.push(ScreenFlash {
            at: self.now,
            fade_in: f64::from(fade_in),
            hold: f64::from(hold),
            fade_out: f64::from(fade_out),
            color: [0, 0, 0, alpha],
            top: false,
            blend: BlendMode::Normal,
        });
    }

    pub(super) fn add_flash(&mut self, marker: &Marker, rate: f64) {
        let &[
            fade_in,
            hold,
            fade_out,
            alpha,
            r,
            g,
            b,
            top,
            effect,
            owner_speed,
        ] = marker.values.as_slice()
        else {
            return;
        };
        let Some(blend) = [BlendMode::Normal, BlendMode::Dodge, BlendMode::Additive]
            .into_iter()
            .find(|&mode| f64::from(mode as u8) == effect)
        else {
            return;
        };
        let rate = if owner_speed != 0. {
            (rate * 100.) as f32
        } else {
            100.
        };
        if rate <= 0. || !rate.is_finite() {
            return;
        }
        let duration = |ms: f64| f64::from((ms as f32 * 100. / rate).trunc());
        self.flashes.push(ScreenFlash {
            at: self.now,
            fade_in: duration(fade_in),
            hold: duration(hold),
            fade_out: duration(fade_out),
            color: [r as u8, g as u8, b as u8, alpha as u8],
            top: top != 0.,
            blend,
        });
    }

    pub fn screen_flashes(&self, top: bool) -> impl Iterator<Item = ([u8; 4], BlendMode)> + '_ {
        self.flashes
            .iter()
            .filter(move |flash| flash.top == top)
            .filter_map(|flash| flash.sample(self.time()).map(|color| (color, flash.blend)))
    }
}
