use super::actor::{edge, lane, pause_left};
use crate::Pose;
use std::collections::BTreeMap;

#[path = "target_doll.rs"]
mod doll;
#[path = "target_training.rs"]
mod training;

pub const BAG_HULL: [f64; 6] = [-53., -18., -1., 107., 36., 159.];

#[derive(Debug, Clone)]
pub struct Target {
    pub id: String,
    pub pose: Pose,
    pub previous: Pose,
    pub hull: [f64; 6],
    training: Option<training::Training>,
    pub start_hp: i64,
    pub hp: i64,
    pub mode: String,
    pub fixed: bool,
    pub control_immune: bool,
    pub evasion: f64,
    pub defence: Option<f32>,
    pub state: &'static str,
    pub since: f64,
    pub freeze: f64,
    pub stun: f64,
    pub velocity: [f64; 3],
    pub external: bool,
    pub marks: BTreeMap<&'static str, (u32, f64, super::Origin, &'static str)>,
    pub statuses: BTreeMap<&'static str, f64>,
    pub(super) strikes: (f64, u32),
    /// The source can outlive the caster's current action.
    pub last_contact: Option<(f64, crate::rule::Request)>,
    /// True when this contact has its own script animation instead of
    /// the practice room's fallback burst.
    pub has_hit_effect: bool,
}
impl Target {
    pub fn new(id: String, pose: Pose, hp: i64, mode: String) -> Self {
        Self {
            id,
            pose,
            previous: pose,
            hull: BAG_HULL,
            training: None,
            start_hp: hp,
            hp,
            fixed: !matches!(mode.as_str(), "mobile" | "armor" | "ungrabbable"),
            mode,
            control_immune: false,
            evasion: 0.,
            defence: None,
            state: "idle",
            since: 0.,
            freeze: 0.,
            stun: 0.,
            velocity: [0.; 3],
            external: false,
            marks: BTreeMap::new(),
            statuses: BTreeMap::new(),
            strikes: (0., 0),
            last_contact: None,
            has_hit_effect: false,
        }
    }
    pub fn grabbable(&self) -> bool {
        self.hp > 0 && !self.fixed && !self.control_immune && self.mode != "ungrabbable"
    }
    pub fn hurt(&self) -> [f64; 6] {
        let mut b = self.hull;
        if !self.fixed {
            let r = match self.state {
                "down" => 0.28,
                "rising" => 0.7,
                _ => 1.,
            };
            b[5] = (b[5] * r).round().max(1.);
        }
        b
    }
    pub(super) fn update(&mut self, now: f64, dt: f64) {
        self.previous = self.pose;
        self.statuses.retain(|_, until| *until > now && self.hp > 0);
        if self.hp <= 0 {
            return;
        }
        if self.state == "held"
            && !self.statuses.contains_key("grab")
            && !self.statuses.contains_key("overpower")
        {
            self.state = if self.pose.z > 0. { "air" } else { "idle" };
            self.since = now;
            self.stun = 0.;
        }
        if self.freeze > 0. {
            self.doll_pull(dt);
            self.freeze = pause_left(self.freeze, dt);
            return;
        }
        if self.doll_step(now, dt) {
            return;
        }
        self.advance_fixture(dt);
        if !self.fixed || self.external {
            let u = dt / 1000.;
            let stopped = ["grab", "overpower", "stun", "immobile", "freeze"]
                .iter()
                .any(|s| self.statuses.contains_key(s));
            if !stopped {
                self.pose.x = edge(self.pose.x + self.velocity[0] * u);
                self.pose.y = lane(self.pose.y + self.velocity[1] * u);
            }
            if self.state == "air" && !self.statuses.contains_key("freeze") {
                self.pose.z = (self.pose.z + self.velocity[2] * u - 490. * u * u).max(0.);
                self.velocity[2] -= 980. * u;
                if self.pose.z == 0. && self.velocity[2] <= 0. {
                    self.velocity = [0.; 3];
                    self.state = "down";
                    self.since = now;
                }
            }
        }
        match self.state {
            "stun" | "impact" => {
                self.stun = (self.stun - dt).max(0.);
                if self.stun == 0. {
                    self.state = "idle";
                    if !self.external {
                        self.velocity = [0.; 3];
                    }
                }
            }
            "down" if now - self.since >= 400. => {
                self.state = "rising";
                self.since = now;
            }
            "rising" if now - self.since >= 220. => self.state = "idle",
            _ => {}
        }
    }
}
