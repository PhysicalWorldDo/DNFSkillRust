use crate::Pose;
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    #[default]
    Idle,
    Walk,
    Run,
}

impl Gait {
    pub fn moving(self) -> bool {
        self != Self::Idle
    }
}

#[derive(Debug, Clone)]
pub struct Actor {
    pub pose: Pose,
    pub stats: crate::damage::TrialStats,
    pub previous: Pose,
    pub gait: Gait,
    pub max_hp: i64,
    pub max_mp: i64,
    pub hp: i64,
    pub mp: i64,
    pub cubes: i64,
    pub speed: f64,
    pub weapon: String,
    pub passives: BTreeMap<u32, u32>,
    /// Equipped variants that also affect skills other than their owner.
    pub variants: BTreeMap<u32, u32>,
    /// Up to three equipped skill breakthroughs, keyed by skill ID. Values
    /// are one-based columns of each skill's own intensions table.
    pub intensions: BTreeMap<u32, u32>,
    /// World time at which the current ground animation started.
    pub pose_since: f64,
}

impl Default for Actor {
    fn default() -> Self {
        let pose = Pose {
            x: 613.,
            y: 255.,
            z: 0.,
            dir: 1,
        };
        Self {
            pose,
            previous: pose,
            stats: Default::default(),
            gait: Gait::Idle,
            max_hp: 10000,
            max_mp: 10000,
            hp: 10000,
            mp: 10000,
            cubes: 100,
            speed: 100.,
            weapon: String::new(),
            passives: BTreeMap::new(),
            variants: BTreeMap::new(),
            intensions: BTreeMap::new(),
            pose_since: 0.,
        }
    }
}

pub fn edge(x: f64) -> f64 {
    x.clamp(196., 1371.)
}
pub fn lane(y: f64) -> f64 {
    y.clamp(143., 368.)
}
pub(super) fn offset(mut p: Pose, d: [f64; 3]) -> Pose {
    p.x += d[0] * p.dir as f64;
    p.y += d[1];
    p.z += d[2];
    p
}

pub(super) fn pause_left(left: f64, dt: f64) -> f64 {
    if left - dt < 0.5 { 0. } else { left - dt }
}
