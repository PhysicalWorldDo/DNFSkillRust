use crate::{
    Pose,
    media::{AttackTable, Motion},
    rule::{Plan, Request, Stage, Strike},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, Clone, Copy)]
pub struct Origin {
    pub request: Request,
    pub cast: u64,
    pub entity: u64,
}

#[derive(Debug)]
pub struct Track {
    pub origin: Origin,
    pub index: usize,
    pub stage: Stage,
    pub conclusion: Option<&'static str>,
    pub(super) follow_up: Option<Box<Plan>>,
    pub rate: f64,
    pub motion: Motion,
    pub frame: i32,
    pub elapsed: f64,
    pub limit: f64,
    pub freeze: f64,
    pub from: Pose,
    pub pose: Pose,
    pub object: Option<u32>,
    pub hidden: bool,
    pub table: Option<AttackTable>,
    pub targets: BTreeSet<usize>,
    pub impact: [f64; 3],
    pub last_target: Option<usize>,
    pub held: f64,
    pub count: u32,
    /// Time outside hit stop, independent of animation speed. Actors
    /// start each stage at zero. Objects keep it across motion changes.
    pub active_ms: f64,
    /// Animation time per world millisecond after a body hand-off.
    pub(super) detached_speed: Option<f64>,
    pub(super) previous_step: f64,
    pub(super) defer: bool,
    pub fields: Option<Vec<[f64; 6]>>,
    pub first_contact: BTreeMap<usize, f64>,
    pub(super) contacts: BTreeMap<usize, u32>,
    pub vars: BTreeMap<&'static str, f64>,
    pub start: f64,
    pub scale: f64,
    /// Drawing only. The pose and hit boxes retain their original scale.
    pub draw_scale: [f64; 2],
    pub draw_flip: [bool; 2],
    pub draw_alpha: u8,
    /// Root draw rotation, independent of movement, facing and contact boxes.
    pub angle_rad: f64,
    pub(super) cue_index: usize,
    pub(super) triggered: BTreeSet<usize>,
    pub(super) flags: u8,
    pub(super) nesting: u8,
    pub(super) first_hit_window: Option<f64>,
    pub(super) pulse: u32,
    pub previous: Pose,
    pub(super) last_check: u64,
    pub(super) last_frame: i32,
    pub(super) skip_to: Option<usize>,
    pub(super) weapon_pause: f64,
}
pub(super) const STOP: u8 = 1;
pub(super) const NEXT: u8 = 2;
pub(super) const RELEASED: u8 = 4;
pub(super) const SWUNG: u8 = 8;
pub(super) const CHAIN_BASIC: u8 = 16;
impl Track {
    pub fn request(&self) -> Request {
        self.origin.request
    }
    pub fn has_swung(&self) -> bool {
        self.flags & SWUNG != 0
    }
    pub fn skill(&self) -> u32 {
        self.request().key.id
    }
    pub fn variant(&self) -> u32 {
        self.request().variant
    }
    pub fn strike(&self) -> Option<&Strike> {
        self.stage.strike.as_ref()
    }
    pub fn frame_start(&self, i: usize) -> f64 {
        self.motion.frame_start(i)
    }
    pub fn contacts(&self, i: usize) -> u32 {
        self.contacts.get(&i).copied().unwrap_or(0)
    }
    pub fn fraction(&self) -> f64 {
        (self.elapsed / self.limit.max(0.0001)).clamp(0., 1.)
    }
    pub fn marker(&self, frame: i32, tag: &str) -> Option<&[f64]> {
        self.motion
            .markers
            .iter()
            .find(|m| m.frame == frame && m.tag == tag)
            .map(|m| m.values.as_slice())
    }
    pub fn value(&self, key: &str) -> f64 {
        self.vars.get(key).copied().unwrap_or(0.)
    }
    pub(super) fn new(
        origin: Origin,
        index: usize,
        stage: Stage,
        motion: Motion,
        rate: f64,
        pose: Pose,
        start: f64,
    ) -> Self {
        let limit = stage.duration.unwrap_or(motion.clock.duration_ms);
        let scale = stage.scale;
        Self {
            origin,
            index,
            stage,
            conclusion: None,
            follow_up: None,
            rate,
            motion,
            from: pose,
            pose,
            previous: pose,
            start,
            scale,
            draw_scale: [1.; 2],
            draw_flip: [false; 2],
            draw_alpha: 255,
            angle_rad: 0.,
            limit,
            frame: -1,
            elapsed: 0.,
            freeze: 0.,
            object: None,
            hidden: false,
            table: None,
            targets: BTreeSet::new(),
            impact: [0.; 3],
            last_target: None,
            held: 0.,
            count: 0,
            active_ms: 0.,
            detached_speed: None,
            previous_step: 0.,
            defer: false,
            fields: None,
            first_contact: BTreeMap::new(),
            contacts: BTreeMap::new(),
            vars: BTreeMap::new(),
            cue_index: 0,
            triggered: BTreeSet::new(),
            flags: 0,
            nesting: 0,
            first_hit_window: None,
            pulse: 0,
            last_check: 0,
            last_frame: -1,
            skip_to: None,
            weapon_pause: 0.,
        }
    }
}

pub(super) struct Cast {
    pub plan: Arc<Plan>,
    pub track: Track,
    pub extra: usize,
    pub deferred_mp: i64,
}

pub struct Object {
    pub track: Track,
    pub ready: f64,
    pub hidden: bool,
    pub depth: i32,
    pub(super) velocity: [f64; 3],
    pub(super) waypoints: Vec<(f64, [f64; 3])>,
    pub(super) follow: bool,
    pub anchor: Option<usize>,
    pub(super) offset: [f64; 3],
}
pub struct Draw {
    pub(super) release_at: Option<f64>,
    pub(super) repeat_clip: bool,
    pub(super) face: Option<i32>,
    pub(super) glide: Option<(usize, f64)>,
    pub separate: Option<&'static str>,
    pub track: Track,
    pub depth: i32,
    pub(super) follow: bool,
    pub(super) bound: bool,
    pub(super) offset: [f64; 3],
    pub(super) owner: Origin,
    pub(super) target: Option<usize>,
}
