//! Actor displacement is measured from entry into the current stage.
//! Motion speed changes the initial horizontal velocity, not the stage clock.
use super::schema::Phase;
use dnf_sim::{
    rule::{Stage, Travel},
    world::Track,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Axis {
    at: f64,
    speed: f64,
    accel: f64,
    stop_ms: f64,
    run_ms: Option<f64>,
}

impl Axis {
    fn valid(&self, ms: f64) -> bool {
        self.at >= 0.
            && self.at < ms
            && self.speed.is_finite()
            && self.accel.is_finite()
            && self.stop_ms.is_finite()
            && self.stop_ms > 0.
            && self.run_ms.is_none_or(|n| n.is_finite() && n > 0.)
    }

    fn displacement(&self, elapsed: f64, ms: f64, rate: f64) -> f64 {
        // axis_step advances in integer milliseconds. A measured cumulative
        // run may end before the nominal automatic stop or stage boundary.
        let run = self.run_ms.unwrap_or_else(|| (ms - self.at).floor());
        let seconds = (elapsed.min(ms) - self.at).clamp(0., self.stop_ms.min(run)) * 0.001;
        // axis_set_return already supplies the adjusted acceleration.
        ((self.speed * rate + 0.5 * self.accel * seconds) * seconds).round()
    }
}

pub(super) fn valid_path(points: &[(f64, [f64; 3])], life: Option<f64>) -> bool {
    if points.is_empty() {
        return true;
    }
    let Some(life) = life else {
        return false;
    };
    points.len() >= 2
        && points[0] == (0., [0.; 3])
        && points
            .iter()
            .all(|(at, point)| at.is_finite() && *at <= life && point.iter().all(|v| v.is_finite()))
        && points.windows(2).all(|pair| pair[0].0 < pair[1].0)
}

impl Phase {
    pub(super) fn valid_travel(&self) -> bool {
        if let Some(axis) = &self.axis {
            return self.travel.is_empty() && self.ms.is_some_and(|ms| axis.valid(ms));
        }
        // Actor paths include the exact handoff point to the next action.
        // Objects may instead hold their last observed pose until removal.
        valid_path(&self.travel, self.ms)
            && self
                .travel
                .last()
                .is_none_or(|(at, _)| Some(*at) == self.ms)
    }

    pub(super) fn configure_travel(&self, stage: &mut Stage) {
        if self.frame != 0 || self.axis.is_some() || !self.travel.is_empty() {
            // Stay suppresses built-in displacement. Signal::Travel then
            // applies the recorded position before frame cues and collision.
            stage.travel = Travel::Stay;
            return;
        }
        stage.travel = Travel::Linear(self.dx);
        stage.dy = self.dy;
        if self.z.is_some() || self.arc != 0. {
            stage.arc = Some((self.arc, self.z.unwrap_or(0.)));
        }
    }

    pub(super) fn position(&self, t: &Track) -> [f64; 3] {
        self.position_at(t, t.elapsed)
    }

    pub(super) fn position_at(&self, t: &Track, elapsed: f64) -> [f64; 3] {
        // Starting at a later ANI frame must not advance displacement.
        let offset = if self.frame == 0 {
            0.
        } else {
            t.frame_start(self.frame)
        };
        let ms = self.ms.unwrap_or(t.limit - offset);
        let at = if elapsed >= t.limit {
            ms
        } else {
            (elapsed - offset).clamp(0., ms)
        };
        let p = t.from;
        let [dx, dy, dz] = if self.travel.is_empty() {
            let u = at / ms;
            let dx = self
                .axis
                .as_ref()
                .map_or(self.dx * u, |axis| axis.displacement(at, ms, t.rate));
            let z = self.z.unwrap_or(if self.arc == 0. { p.z } else { 0. });
            [
                dx,
                self.dy * u,
                (z - p.z) * u + 4. * self.arc * u * (1. - u),
            ]
        } else {
            // A grab can snap to its caught pose at the stage boundary.
            // Do not use that jump to manufacture the collision it needs.
            let at = if self.hit_handoff && t.count == 0 {
                at.min(self.travel[self.travel.len() - 2].0)
            } else {
                at
            };
            let i = self.travel.partition_point(|(time, _)| *time < at).max(1);
            let (start, from) = self.travel[i - 1];
            let (end, to) = self.travel[i];
            let u = (at - start) / (end - start);
            std::array::from_fn(|j| from[j] + (to[j] - from[j]) * u)
        };
        [p.x + f64::from(p.dir) * dx, p.y + dy, p.z + dz]
    }
}
