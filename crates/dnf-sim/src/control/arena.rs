//! Minimal Rust control Arena for migrating real legacy skill controllers.
//!
//! This slice covers deterministic input/pending stepping, one active motion
//! track, 19.5 ms world updates with collision sub-steps, timers/casts,
//! targets and frame-box hit registration, hit pause and stage travel. It is
//! still a subset of the legacy Arena: objects, buffs, real damage inputs and
//! the remaining hook surface are later migration work.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use thiserror::Error;

use super::rng::DEFAULT_SEED;
use super::{
    Clip, EventLog, EventOrigin, RandomDomains, VolumeOrigin, bounds, collision_substeps, overlaps,
    scale_box,
};

pub const DEFAULT_STEP_MS: f64 = 19.5;
const PENDING_EPSILON: f64 = 1e-8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActorState {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: i32,
    pub state: String,
    pub hp: i64,
    pub mp: i64,
    pub cubes: i64,
    pub speed: f64,
    pub level: u32,
    pub variant: u32,
    pub moving: bool,
    pub previous: Option<Pose>,
}

impl ActorState {
    pub fn pose(&self) -> Pose {
        Pose {
            x: self.x,
            y: self.y,
            z: self.z,
            dir: self.dir,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArenaOptions {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: i32,
    pub state: String,
    pub hp: i64,
    pub mp: i64,
    pub cubes: i64,
    pub speed: f64,
    pub level: u32,
    pub variant: u32,
    pub base_step_ms: f64,
    pub seed: u32,
    pub targets: Vec<TargetOption>,
}

impl Default for ArenaOptions {
    fn default() -> Self {
        Self {
            x: 613.0,
            y: 255.0,
            z: 0.0,
            dir: 1,
            state: "stand".to_owned(),
            hp: 10_000,
            mp: 10_000,
            cubes: 100,
            speed: 148.5,
            level: 5,
            variant: 0,
            base_step_ms: DEFAULT_STEP_MS,
            seed: DEFAULT_SEED,
            targets: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetOption {
    pub id: String,
    pub dx: f64,
    pub dy: f64,
    pub mode: String,
    pub hp: i64,
}

impl TargetOption {
    /// The legacy training sandbag at `dx` relative to the actor.
    pub fn bag_at_dx(dx: f64) -> Self {
        Self {
            id: "1".to_owned(),
            dx,
            dy: 0.0,
            mode: "bag".to_owned(),
            hp: 4_736_410_111,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetState {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: i32,
    pub hp: i64,
    pub start_hp: i64,
    pub max_hp: i64,
    pub mode: String,
    pub fixed: bool,
    pub state: String,
    /// Local hurt volume `[x, y, z, width, depth, height]`.
    pub box6: [f64; 6],
}

#[derive(Clone, Debug, PartialEq)]
pub struct CastRecord {
    pub id: u32,
    pub skill: u32,
    pub title: String,
    pub action: Option<i32>,
    pub level: u32,
    pub variant: u32,
    pub rate: f64,
    pub start: Pose,
    pub end_ms: Option<f64>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ActiveTrack {
    pub cast_id: u32,
    pub skill: u32,
    pub phase: String,
    pub path: String,
    pub slot: u32,
    pub action: Option<i32>,
    pub rate: f64,
    pub clock: Clip,
    pub elapsed_ms: f64,
    pub limit_ms: f64,
    pub frame: i32,
    pub armor: bool,
    pub contact_interval_ms: Option<f64>,
    pub from: Pose,
    pub dx: Option<f64>,
    pub dy: Option<f64>,
    pub arc: Option<f64>,
    pub end_z: Option<f64>,
    pub linear: bool,
    pub slide: Option<SlideMotion>,
    pub freeze_ms: f64,
    pub seen: BTreeSet<String>,
    pub epoch: u64,
    pub attack_key: Option<String>,
    pub attack_slot: Option<Value>,
    pub attack_table: Option<String>,
    pub contact_pause_ms: f64,
    pub contact_voice: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideMotion {
    pub speed: f64,
    pub accel: f64,
    pub cap: f64,
}

#[derive(Clone, Debug)]
pub struct ObjectTrack {
    pub entity_id: u64,
    pub object_id: u32,
    pub cast_id: u32,
    pub skill: u32,
    pub path: String,
    pub clock: Clip,
    pub scale: f64,
    pub position: Pose,
    pub elapsed_ms: f64,
    pub frame: i32,
    pub ready_at_ms: f64,
    pub started: bool,
    pub attack_key: Option<String>,
    pub attack_slot: Option<String>,
    pub attack_table: Option<String>,
    pub contact_pause_ms: f64,
    pub contact_voice: Option<String>,
    pub seen: BTreeSet<String>,
    pub epoch: u64,
    pub freeze_ms: f64,
    pub requested_removal: bool,
}

#[derive(Debug, Error, PartialEq)]
pub enum ArenaError {
    #[error("world step must be finite and in 1..=25 ms, got {0}")]
    InvalidStep(f64),
    #[error("advance time must be finite and non-negative, got {0}")]
    InvalidAdvance(f64),
    #[error("invalid history {0}")]
    InvalidHistory(&'static str),
}

/// Per-cast control hooks. A script is installed once and can be restarted by
/// a later A press; unlike the JS closures, state lives in the Rust script
/// object and is borrowed only while a hook runs.
pub trait ControlScript {
    fn start(&mut self, arena: &mut ControlArena, variant: u32) -> bool;

    fn on_input(&mut self, _arena: &mut ControlArena, _key: &str, _down: bool) -> Option<bool> {
        None
    }

    fn on_step(&mut self, _arena: &mut ControlArena, _advanced: bool) {}

    fn on_tick(&mut self, _arena: &mut ControlArena) {}
}

pub struct ControlArena {
    pub now_ms: f64,
    pub pending_ms: f64,
    pub dt_ms: f64,
    pub base_step_ms: f64,
    /// Legacy `nextWorldUpdate`: due time of the following whole 19.5 ms
    /// world update, used by objects created with `nextWorldUpdate:true`.
    pub next_world_update_ms: f64,
    pub step_index: u64,
    pub collision_step: u64,
    pub keys: BTreeSet<String>,
    pub actor: ActorState,
    pub targets: Vec<TargetState>,
    pub objects: Vec<ObjectTrack>,
    /// Pose at the beginning of the current 19.5 ms world step, used by
    /// `previousPose` controllers such as Ground Wave for spawn anchors.
    pub tick_origin: Option<Pose>,
    /// Active elapsed time at the beginning of the current world step.
    pub tick_origin_elapsed_ms: Option<f64>,
    pub active: Option<ActiveTrack>,
    pub casts: Vec<CastRecord>,
    pub events: EventLog,
    pub timers: BTreeMap<u32, f64>,
    pub rng: RandomDomains,
    pub serial: u64,
    script: Option<Box<dyn ControlScript>>,
}

impl ControlArena {
    pub fn new(options: ArenaOptions) -> Result<Self, ArenaError> {
        if !options.base_step_ms.is_finite() || !(1.0..=25.0).contains(&options.base_step_ms) {
            return Err(ArenaError::InvalidStep(options.base_step_ms));
        }
        let targets = options
            .targets
            .iter()
            .map(|target| TargetState {
                id: target.id.clone(),
                x: options.x + f64::from(options.dir) * target.dx,
                y: options.y + target.dy,
                z: 0.0,
                dir: -1,
                hp: target.hp,
                start_hp: target.hp,
                max_hp: target.hp,
                mode: target.mode.clone(),
                fixed: !matches!(target.mode.as_str(), "mobile" | "armor" | "ungrabbable"),
                state: "idle".to_owned(),
                box6: [-53.0, -18.0, -1.0, 107.0, 36.0, 159.0],
            })
            .collect();
        Ok(Self {
            now_ms: 0.0,
            pending_ms: 0.0,
            dt_ms: options.base_step_ms,
            base_step_ms: options.base_step_ms,
            next_world_update_ms: options.base_step_ms,
            step_index: 0,
            collision_step: 0,
            keys: BTreeSet::new(),
            actor: ActorState {
                x: options.x,
                y: options.y,
                z: options.z,
                dir: options.dir,
                state: options.state,
                hp: options.hp,
                mp: options.mp,
                cubes: options.cubes,
                speed: options.speed,
                level: options.level,
                variant: options.variant,
                moving: false,
                previous: None,
            },
            targets,
            objects: Vec::new(),
            tick_origin: None,
            tick_origin_elapsed_ms: None,
            active: None,
            casts: Vec::new(),
            events: EventLog::new(),
            timers: BTreeMap::new(),
            rng: RandomDomains::new(options.seed),
            serial: 0,
            script: None,
        })
    }

    pub fn install_script(&mut self, script: Box<dyn ControlScript>) {
        self.script = Some(script);
    }

    pub fn start_script(&mut self, variant: u32) -> bool {
        let Some(mut script) = self.script.take() else {
            return false;
        };
        let started = script.start(self, variant);
        self.script = Some(script);
        started
    }

    pub fn active_phase(&self) -> Option<&str> {
        self.active.as_ref().map(|track| track.phase.as_str())
    }

    pub fn record_kv(
        &mut self,
        kind: &str,
        cast: Option<u32>,
        skill: u32,
        entity: u64,
        phase: &str,
        frame: Option<i32>,
        fields: Vec<(&str, Value)>,
    ) -> u64 {
        self.events.record(
            self.now_ms,
            kind,
            EventOrigin {
                cast,
                skill,
                entity,
                parent: None,
                phase,
                frame,
            },
            fields,
        )
    }

    pub fn record_cast(
        &mut self,
        kind: &str,
        cast_id: u32,
        phase: &str,
        frame: Option<i32>,
        fields: Vec<(&str, Value)>,
    ) -> u64 {
        let skill = self
            .casts
            .iter()
            .find(|cast| cast.id == cast_id)
            .map_or(0, |cast| cast.skill);
        self.record_kv(kind, Some(cast_id), skill, 0, phase, frame, fields)
    }

    pub fn reject(&mut self, reason: &str, key: &str) -> bool {
        let (cast, skill, phase, frame) = self
            .active
            .as_ref()
            .map(|track| {
                (
                    Some(track.cast_id),
                    track.skill,
                    track.phase.clone(),
                    Some(track.frame),
                )
            })
            .unwrap_or((None, 0, "idle".to_owned(), None));
        self.record_kv(
            "rejectCast",
            cast,
            skill,
            0,
            &phase,
            frame,
            vec![("reason", json!(reason)), ("key", json!(key))],
        );
        false
    }

    pub fn begin_cast(
        &mut self,
        skill: u32,
        title: &str,
        action: Option<i32>,
        level: u32,
        variant: u32,
        rate: f64,
    ) -> u32 {
        let id = u32::try_from(self.casts.len()).unwrap_or(u32::MAX - 1) + 1;
        let start = self.actor.pose();
        self.casts.push(CastRecord {
            id,
            skill,
            title: title.to_owned(),
            action,
            level,
            variant,
            rate,
            start,
            end_ms: None,
            reason: None,
        });
        self.record_kv(
            "begin",
            Some(id),
            skill,
            0,
            "input",
            None,
            vec![
                ("skill", json!(skill)),
                ("dir", json!(self.actor.dir)),
                ("level", json!(level)),
                ("variant", json!(variant)),
            ],
        );
        id
    }

    /// Install and visit frame 0 for a new actor track. `raw_clock` is the
    /// unscaled source clip; `rate` uses the same legacy single-precision
    /// per-frame rule as `Clip::at_rate`.
    #[allow(clippy::too_many_arguments)]
    pub fn play_active(
        &mut self,
        cast_id: u32,
        skill: u32,
        phase: &str,
        path: &str,
        slot: u32,
        action: Option<i32>,
        rate: f64,
        raw_clock: &Clip,
        limit_ms: f64,
        armor: bool,
        contact_interval_ms: Option<f64>,
    ) -> bool {
        let Some(clock) = raw_clock.at_rate(rate) else {
            return false;
        };
        self.active = Some(ActiveTrack {
            cast_id,
            skill,
            phase: phase.to_owned(),
            path: path.to_owned(),
            slot,
            action,
            rate,
            clock,
            elapsed_ms: 0.0,
            limit_ms,
            frame: -1,
            armor,
            contact_interval_ms,
            from: self.actor.pose(),
            dx: None,
            dy: None,
            arc: None,
            end_z: None,
            linear: false,
            slide: None,
            freeze_ms: 0.0,
            seen: BTreeSet::new(),
            epoch: 0,
            attack_key: None,
            attack_slot: None,
            attack_table: None,
            contact_pause_ms: 0.0,
            contact_voice: None,
        });
        self.actor.state = phase.to_owned();
        self.record_kv(
            "motion",
            Some(cast_id),
            skill,
            0,
            phase,
            None,
            vec![
                ("path", json!(path)),
                ("rate", json!(rate)),
                ("slot", json!(slot)),
                ("motion", json!(slot)),
                ("custom", json!(0)),
                ("action", json!(action)),
            ],
        );
        self.visit_active_frames_to(0.0);
        true
    }

    pub fn voice(&mut self, cast_id: u32, key: &str, reason: &str) -> u64 {
        let phase = self
            .active
            .as_ref()
            .filter(|track| track.cast_id == cast_id)
            .map(|track| track.phase.clone())
            .or_else(|| {
                self.casts
                    .iter()
                    .find(|cast| cast.id == cast_id)
                    .map(|cast| cast.title.clone())
            })
            .unwrap_or_else(|| "idle".to_owned());
        self.record_cast(
            "voice",
            cast_id,
            &phase,
            None,
            vec![
                ("key", json!(key)),
                ("actual", json!(key)),
                ("reason", json!(reason)),
            ],
        )
    }

    /// Attach the old `step()` movement fields to the active phase. The
    /// default (all `None`) is used by stationary controllers such as Guard.
    pub fn configure_motion(
        &mut self,
        dx: Option<f64>,
        dy: Option<f64>,
        arc: Option<f64>,
        end_z: Option<f64>,
        linear: bool,
    ) {
        if let Some(track) = self.active.as_mut() {
            track.dx = dx;
            track.dy = dy;
            track.arc = arc;
            track.end_z = end_z;
            track.linear = linear;
        }
    }

    pub fn configure_slide(&mut self, speed: f64, accel: f64, cap: f64) {
        if let Some(track) = self.active.as_mut() {
            track.slide = Some(SlideMotion { speed, accel, cap });
        }
    }

    /// Re-open the active attack window for another multi-hit epoch without
    /// disposing of the motion track (legacy `s.clear(a,"multi")`).
    pub fn clear_active_attack(&mut self, reason: &str) -> bool {
        let Some(track) = self.active.as_mut() else {
            return false;
        };
        track.seen.clear();
        track.epoch += 1;
        let (cast, skill, phase, frame, epoch, slot) = (
            track.cast_id,
            track.skill,
            track.phase.clone(),
            track.frame,
            track.epoch,
            track.attack_slot.clone(),
        );
        self.record_kv(
            "clear",
            Some(cast),
            skill,
            0,
            &phase,
            Some(frame),
            vec![
                ("slot", json!(slot)),
                ("reason", json!(reason)),
                ("epoch", json!(epoch)),
            ],
        );
        true
    }

    /// Install the active phase's attack table after its motion track exists.
    /// This is the compact form used by the first attacking Rust controller.
    /// `pause_ms` is the legacy sandbag hit stop fallback (70 ms for katana).
    pub fn install_active_attack(
        &mut self,
        key: &str,
        slot: u32,
        table_path: &str,
        pause_ms: f64,
        contact_voice: Option<&str>,
    ) {
        self.install_active_attack_value(key, json!(slot), table_path, pause_ms, contact_voice);
    }

    pub fn install_active_attack_value(
        &mut self,
        key: &str,
        slot: Value,
        table_path: &str,
        pause_ms: f64,
        contact_voice: Option<&str>,
    ) {
        let Some(track) = self.active.as_mut() else {
            return;
        };
        track.attack_key = Some(key.to_owned());
        track.attack_slot = Some(slot.clone());
        track.attack_table = Some(table_path.to_owned());
        track.contact_pause_ms = pause_ms;
        track.contact_voice = contact_voice.map(str::to_owned);
        track.seen.clear();
        track.epoch += 1;
        let (cast, skill, phase, frame, epoch) = (
            track.cast_id,
            track.skill,
            track.phase.clone(),
            track.frame,
            track.epoch,
        );
        self.record_kv(
            "install",
            Some(cast),
            skill,
            0,
            &phase,
            Some(frame),
            vec![
                ("slot", slot.clone()),
                ("key", json!(key)),
                ("path", json!(table_path)),
            ],
        );
        self.record_kv(
            "clear",
            Some(cast),
            skill,
            0,
            &phase,
            Some(frame),
            vec![
                ("slot", slot),
                ("reason", json!("install")),
                ("epoch", json!(epoch)),
            ],
        );
    }

    /// Spawn a child passive-object track. The object's first update is due
    /// `now + dt`, matching legacy `readyAt=s.now+s.dt`, and its own clock is
    /// intentionally unscaled (rate 1) unless a caller installs a different
    /// raw clock.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_object(
        &mut self,
        cast_id: u32,
        skill: u32,
        object_id: u32,
        path: &str,
        raw_clock: &Clip,
        scale: f64,
        position: Pose,
    ) -> usize {
        self.serial += 1;
        let entity = self.serial;
        let ready_at_ms = self.now_ms + self.dt_ms;
        self.record_kv(
            "submit",
            Some(cast_id),
            skill,
            entity,
            "object",
            Some(-1),
            vec![
                ("object", json!(object_id)),
                ("x", json!(0)),
                ("y", json!(0)),
                ("z", json!(0)),
            ],
        );
        self.record_kv(
            "construct",
            Some(cast_id),
            skill,
            entity,
            "object",
            Some(-1),
            vec![("object", json!(object_id))],
        );
        self.record_kv(
            "clear",
            Some(cast_id),
            skill,
            entity,
            "object",
            Some(-1),
            vec![("reason", json!("construct")), ("epoch", json!(1))],
        );
        self.record_kv(
            "register",
            Some(cast_id),
            skill,
            entity,
            "object",
            Some(-1),
            vec![
                ("object", json!(object_id)),
                ("path", json!(path)),
                ("rate", json!(1)),
                ("scale", json!(scale)),
                ("x", json!(position.x)),
                ("y", json!(position.y)),
                ("z", json!(position.z)),
                ("dir", json!(position.dir)),
            ],
        );
        let index = self.objects.len();
        self.objects.push(ObjectTrack {
            entity_id: entity,
            object_id,
            cast_id,
            skill,
            path: path.to_owned(),
            clock: raw_clock.clone(),
            scale,
            position,
            elapsed_ms: 0.0,
            frame: -1,
            ready_at_ms,
            started: false,
            attack_key: None,
            attack_slot: None,
            attack_table: None,
            contact_pause_ms: 0.0,
            contact_voice: None,
            seen: BTreeSet::new(),
            epoch: 1,
            freeze_ms: 0.0,
            requested_removal: false,
        });
        index
    }

    pub fn install_object_attack(
        &mut self,
        index: usize,
        key: &str,
        table_path: &str,
        slot_label: &str,
        pause_ms: f64,
        contact_voice: Option<&str>,
    ) {
        let Some(object) = self.objects.get_mut(index) else {
            return;
        };
        object.attack_key = Some(key.to_owned());
        object.attack_table = Some(table_path.to_owned());
        object.attack_slot = Some(slot_label.to_owned());
        object.contact_pause_ms = pause_ms;
        object.contact_voice = contact_voice.map(str::to_owned);
        let (entity, cast, skill, frame, epoch) = (
            object.entity_id,
            object.cast_id,
            object.skill,
            object.frame,
            object.epoch,
        );
        self.record_kv(
            "install",
            Some(cast),
            skill,
            entity,
            "object",
            Some(frame),
            vec![
                ("slot", json!(slot_label)),
                ("key", json!(key)),
                ("path", json!(table_path)),
            ],
        );
        self.record_kv(
            "clear",
            Some(cast),
            skill,
            entity,
            "object",
            Some(frame),
            vec![
                ("slot", json!(slot_label)),
                ("reason", json!("install")),
                ("epoch", json!(epoch)),
            ],
        );
    }

    fn visit_object_frames_to(&mut self, index: usize, until_ms: f64) {
        let mut arrived = Vec::new();
        let mut envelope = None;
        if let Some(object) = self.objects.get_mut(index) {
            while ((object.frame + 1) as usize) < object.clock.frames.len() {
                let next_index = (object.frame + 1) as usize;
                let next = &object.clock.frames[next_index];
                if next.start_ms > until_ms {
                    break;
                }
                object.frame += 1;
                arrived.push((object.frame, next.start_ms));
            }
            if !arrived.is_empty() {
                envelope = Some((
                    object.entity_id,
                    object.cast_id,
                    object.skill,
                    object.path.clone(),
                ));
            }
        }
        if let Some((entity, cast, skill, path)) = envelope {
            for (frame, clock) in arrived {
                self.record_kv(
                    "frame",
                    Some(cast),
                    skill,
                    entity,
                    "object",
                    Some(frame),
                    vec![
                        ("path", json!(path)),
                        ("clock", json!(clock)),
                        ("cycle", json!(0)),
                    ],
                );
            }
        }
    }

    fn advance_object(&mut self, index: usize) -> bool {
        let Some(object) = self.objects.get_mut(index) else {
            return false;
        };
        if object.freeze_ms > 0.0 {
            let left = object.freeze_ms - self.dt_ms;
            object.freeze_ms = if left < 0.5 { 0.0 } else { left };
            return false;
        }
        let mut elapsed = object.elapsed_ms + self.dt_ms;
        if (elapsed - elapsed.round()).abs() < PENDING_EPSILON {
            elapsed = elapsed.round();
        }
        object.elapsed_ms = elapsed;
        self.visit_object_frames_to(index, elapsed);
        true
    }

    fn contact_object(&mut self, index: usize) -> usize {
        let Some(object) = self.objects.get(index) else {
            return 0;
        };
        if object.attack_key.is_none() || object.frame < 0 {
            return 0;
        }
        let Some(frame) = object.clock.frames.get(object.frame as usize) else {
            return 0;
        };
        if frame.attack_boxes.is_empty() {
            return 0;
        }
        let origin = VolumeOrigin::new(
            object.position.x,
            object.position.y,
            object.position.z,
            object.position.dir,
        );
        let boxes: Vec<[f64; 6]> = frame
            .attack_boxes
            .iter()
            .map(|attack| bounds(scale_box(attack.map(f64::from), object.scale), origin))
            .collect();
        let mut pending = Vec::new();
        for (target_index, target) in self.targets.iter().enumerate() {
            if object.seen.contains(&target.id) {
                continue;
            }
            let hurt = bounds(
                target.box6,
                VolumeOrigin::new(target.x, target.y, target.z, 1),
            );
            if let Some(found) = boxes.iter().find(|attack| overlaps(**attack, hurt)) {
                pending.push((target_index, *found, hurt));
            }
        }
        let mut hits = 0;
        for (target_index, found, hurt) in pending {
            let Some(object) = self.objects.get(index) else {
                break;
            };
            let target_id = self.targets[target_index].id.clone();
            if object.seen.contains(&target_id) {
                continue;
            }
            let key = object.attack_key.clone().unwrap_or_default();
            let slot = object.attack_slot.clone().unwrap_or_default();
            let epoch = object.epoch;
            let frame_index = object.frame;
            let pause_ms = object.contact_pause_ms;
            let contact_voice = object.contact_voice.clone();
            let (entity, cast, skill, object_id) = (
                object.entity_id,
                object.cast_id,
                object.skill,
                object.object_id,
            );
            let point = [
                (found[0].max(hurt[0]) + found[3].min(hurt[3])) / 2.0,
                (found[1].max(hurt[1]) + found[4].min(hurt[4])) / 2.0,
                (found[2].max(hurt[2]) + found[5].min(hurt[5])) / 2.0,
            ];
            if let Some(object) = self.objects.get_mut(index) {
                object.seen.insert(target_id.clone());
            }
            let before = self.targets[target_index].hp;
            let after = (before - 1).max(0);
            self.targets[target_index].hp = after;
            self.record_kv(
                "accept",
                Some(cast),
                skill,
                entity,
                "object",
                Some(frame_index),
                vec![
                    ("target", json!(target_id)),
                    ("slot", json!(slot)),
                    ("key", json!(key)),
                    ("epoch", json!(epoch)),
                    ("point", json!(point)),
                    ("object", json!(object_id)),
                ],
            );
            self.record_kv(
                "write",
                Some(cast),
                skill,
                entity,
                "object",
                Some(frame_index),
                vec![
                    ("target", json!(target_id)),
                    ("slot", json!(slot)),
                    ("key", json!(key)),
                    ("object", json!(object_id)),
                    ("before", json!(before)),
                    ("after", json!(after)),
                    ("net", json!(before - after)),
                    ("point", json!(point)),
                ],
            );
            if let Some(voice_key) = contact_voice {
                self.record_kv(
                    "voice",
                    Some(cast),
                    skill,
                    entity,
                    "object",
                    Some(frame_index),
                    vec![
                        ("key", json!(voice_key)),
                        ("actual", json!(voice_key)),
                        ("reason", json!("contact")),
                        ("target", json!(target_id)),
                    ],
                );
            }
            if pause_ms > 0.0 {
                if let Some(object) = self.objects.get_mut(index) {
                    object.freeze_ms = object.freeze_ms.max(pause_ms);
                }
                self.record_kv(
                    "pause",
                    Some(cast),
                    skill,
                    entity,
                    "object",
                    Some(frame_index),
                    vec![("target", json!(target_id)), ("duration", json!(pause_ms))],
                );
            }
            hits += 1;
        }
        hits
    }

    fn destroy_object(&mut self, index: usize) {
        let Some(object) = self.objects.get(index) else {
            return;
        };
        if object.requested_removal {
            return;
        }
        let (entity, cast, skill, object_id, frame) = (
            object.entity_id,
            object.cast_id,
            object.skill,
            object.object_id,
            object.frame,
        );
        self.objects[index].requested_removal = true;
        self.record_kv(
            "destroy",
            Some(cast),
            skill,
            entity,
            "object",
            Some(frame),
            vec![("object", json!(object_id))],
        );
    }

    fn update_objects(&mut self) {
        let mut removed = Vec::new();
        let mut removal_events = Vec::new();
        for (index, object) in self.objects.iter().enumerate() {
            if object.requested_removal {
                removal_events.push((
                    index,
                    object.cast_id,
                    object.skill,
                    object.entity_id,
                    object.frame,
                    object.object_id,
                ));
            }
        }
        for (index, cast, skill, entity, frame, object_id) in removal_events {
            self.record_kv(
                "remove",
                Some(cast),
                skill,
                entity,
                "object",
                Some(frame),
                vec![("object", json!(object_id))],
            );
            removed.push(index);
        }
        for index in removed.into_iter().rev() {
            self.objects.remove(index);
        }

        let count = self.objects.len();
        for index in 0..count {
            if self.objects[index].requested_removal
                || self.objects[index].ready_at_ms > self.now_ms
            {
                continue;
            }
            if !self.objects[index].started {
                self.objects[index].started = true;
                let object = &self.objects[index];
                let (entity, cast, skill, object_id) = (
                    object.entity_id,
                    object.cast_id,
                    object.skill,
                    object.object_id,
                );
                self.record_kv(
                    "firstUpdate",
                    Some(cast),
                    skill,
                    entity,
                    "object",
                    Some(-1),
                    vec![("object", json!(object_id))],
                );
                self.visit_object_frames_to(index, 0.0);
            } else if !self.advance_object(index) {
                continue;
            }
            if self.objects[index].elapsed_ms >= self.objects[index].clock.duration_ms {
                self.destroy_object(index);
                continue;
            }
            self.contact_object(index);
        }
    }

    fn visit_active_frames_to(&mut self, until_ms: f64) {
        let mut arrived = Vec::new();
        let mut envelope = None;
        if let Some(track) = self.active.as_mut() {
            while ((track.frame + 1) as usize) < track.clock.frames.len() {
                let next_index = (track.frame + 1) as usize;
                let next = &track.clock.frames[next_index];
                if next.start_ms > until_ms {
                    break;
                }
                track.frame += 1;
                arrived.push((track.frame, next.start_ms));
            }
            if !arrived.is_empty() {
                envelope = Some((
                    track.cast_id,
                    track.skill,
                    track.phase.clone(),
                    track.path.clone(),
                ));
            }
        }
        if let Some((cast_id, skill, phase, path)) = envelope {
            for (frame, clock) in arrived {
                self.record_kv(
                    "frame",
                    Some(cast_id),
                    skill,
                    0,
                    &phase,
                    Some(frame),
                    vec![
                        ("path", json!(path)),
                        ("clock", json!(clock)),
                        ("cycle", json!(0)),
                    ],
                );
            }
        }
    }

    fn advance_active(&mut self) -> bool {
        if self
            .active
            .as_ref()
            .is_some_and(|track| track.freeze_ms > 0.0)
        {
            let left = {
                let track = self.active.as_mut().expect("active track checked above");
                let left = track.freeze_ms - self.dt_ms;
                track.freeze_ms = if left < 0.5 { 0.0 } else { left };
                track.freeze_ms
            };
            if left == 0.0 {
                let track = self.active.as_ref().expect("frozen track still active");
                let (cast, skill, phase, frame) =
                    (track.cast_id, track.skill, track.phase.clone(), track.frame);
                self.record_kv(
                    "resume",
                    Some(cast),
                    skill,
                    0,
                    &phase,
                    Some(frame),
                    Vec::new(),
                );
            }
            return false;
        }
        let Some(track) = self.active.as_mut() else {
            return false;
        };
        let mut elapsed = track.elapsed_ms + self.dt_ms;
        if (elapsed - elapsed.round()).abs() < PENDING_EPSILON {
            elapsed = elapsed.round();
        }
        track.elapsed_ms = elapsed;
        self.visit_active_frames_to(elapsed);
        let (from, dx, dy, arc, end_z, linear, limit, rate, slide) = {
            let track = self.active.as_ref().expect("active track checked above");
            (
                track.from,
                track.dx,
                track.dy,
                track.arc,
                track.end_z,
                track.linear,
                track.limit_ms,
                track.rate,
                track.slide,
            )
        };
        let u = if limit > 0.0 {
            (elapsed / limit).min(1.0)
        } else {
            1.0
        };
        if let Some(dx) = dx {
            let eased = if linear { u } else { 1.0 - (1.0 - u).powi(2) };
            self.actor.x = (from.x + f64::from(self.actor.dir) * dx * eased).clamp(196.0, 1371.0);
        }
        if let Some(dy) = dy {
            self.actor.y = (from.y + dy * u).clamp(143.0, 368.0);
        }
        if let Some(arc) = arc {
            self.actor.z =
                (from.z * (1.0 - u) + end_z.unwrap_or(0.0) * u + 4.0 * arc * u * (1.0 - u))
                    .max(0.0);
        }
        if let Some(slide) = slide {
            let stop = if slide.speed * slide.accel < 0.0 {
                -slide.speed / slide.accel
            } else {
                f64::INFINITY
            };
            let t = elapsed.min(limit) * 0.001;
            let t = t.min(stop);
            let distance =
                ((slide.speed + 0.5 * slide.accel * t) * t * rate).clamp(-slide.cap, slide.cap);
            self.actor.x =
                (from.x + f64::from(self.actor.dir) * distance.round()).clamp(196.0, 1371.0);
        }
        true
    }

    /// Test the current frame's attack boxes against live targets. The first
    /// hit per target in one epoch records a normalized one-point write,
    /// marks the target seen, and applies the legacy hit pause. Real damage
    /// coefficients and target reactions remain later migration slices.
    pub fn contact_active(&mut self) -> usize {
        let Some(track) = self.active.as_ref() else {
            return 0;
        };
        if track.attack_key.is_none() || track.frame < 0 {
            return 0;
        }
        let Some(frame) = track.clock.frames.get(track.frame as usize) else {
            return 0;
        };
        if frame.attack_boxes.is_empty() {
            return 0;
        }
        let origin = VolumeOrigin::new(self.actor.x, self.actor.y, self.actor.z, self.actor.dir);
        let boxes: Vec<[f64; 6]> = frame
            .attack_boxes
            .iter()
            .map(|attack| bounds(scale_box(attack.map(f64::from), 1.0), origin))
            .collect();
        let mut pending = Vec::new();
        for (index, target) in self.targets.iter().enumerate() {
            if track.seen.contains(&target.id) {
                continue;
            }
            let hurt = bounds(
                target.box6,
                VolumeOrigin::new(target.x, target.y, target.z, 1),
            );
            if let Some(found) = boxes.iter().find(|attack| overlaps(**attack, hurt)) {
                pending.push((index, *found, hurt));
            }
        }

        let mut hits = 0;
        for (index, found, hurt) in pending {
            let Some(track) = self.active.as_ref() else {
                break;
            };
            let target_id = self.targets[index].id.clone();
            if track.seen.contains(&target_id) {
                continue;
            }
            let key = track.attack_key.clone().unwrap_or_default();
            let slot = track.attack_slot.clone();
            let epoch = track.epoch;
            let table_path = track.attack_table.clone().unwrap_or_default();
            let frame_index = track.frame;
            let pause_ms = track.contact_pause_ms;
            let contact_voice = track.contact_voice.clone();
            let (cast, skill, phase) = (track.cast_id, track.skill, track.phase.clone());
            let point = [
                (found[0].max(hurt[0]) + found[3].min(hurt[3])) / 2.0,
                (found[1].max(hurt[1]) + found[4].min(hurt[4])) / 2.0,
                (found[2].max(hurt[2]) + found[5].min(hurt[5])) / 2.0,
            ];
            if let Some(track) = self.active.as_mut() {
                track.seen.insert(target_id.clone());
            }
            let before = self.targets[index].hp;
            let after = (before - 1).max(0);
            let net = before - after;
            self.targets[index].hp = after;
            self.record_kv(
                "accept",
                Some(cast),
                skill,
                0,
                &phase,
                Some(frame_index),
                vec![
                    ("target", json!(target_id)),
                    ("slot", json!(slot.clone())),
                    ("key", json!(key)),
                    ("epoch", json!(epoch)),
                    ("point", json!(point)),
                    ("atk", json!(table_path)),
                ],
            );
            self.record_kv(
                "write",
                Some(cast),
                skill,
                0,
                &phase,
                Some(frame_index),
                vec![
                    ("target", json!(target_id)),
                    ("slot", json!(slot)),
                    ("key", json!(key)),
                    ("before", json!(before)),
                    ("after", json!(after)),
                    ("net", json!(net)),
                    ("point", json!(point)),
                ],
            );
            if let Some(voice) = contact_voice {
                self.voice(cast, &voice, "contact");
            }
            if pause_ms > 0.0 {
                if let Some(track) = self.active.as_mut() {
                    track.freeze_ms = track.freeze_ms.max(pause_ms);
                }
                self.record_kv(
                    "pause",
                    Some(cast),
                    skill,
                    0,
                    &phase,
                    Some(frame_index),
                    vec![("target", json!(target_id)), ("duration", json!(pause_ms))],
                );
            }
            hits += 1;
        }
        hits
    }

    pub fn finish_active(&mut self, reason: &str) -> bool {
        let Some(track) = self.active.take() else {
            return false;
        };
        let phase = track.phase.clone();
        self.record_kv(
            "end",
            Some(track.cast_id),
            track.skill,
            0,
            &phase,
            None,
            vec![("reason", json!(reason))],
        );
        if let Some(cast) = self.casts.iter_mut().find(|cast| cast.id == track.cast_id) {
            cast.end_ms = Some(self.now_ms);
            cast.reason = Some(reason.to_owned());
        }
        self.actor.state = if self.actor.hp > 0 {
            "stand".to_owned()
        } else {
            "dead".to_owned()
        };
        self.actor.z = 0.0;
        true
    }

    pub fn input(&mut self, key: &str, down: bool) -> bool {
        let (cast, skill, phase, frame) = self
            .active
            .as_ref()
            .map(|track| {
                (
                    Some(track.cast_id),
                    track.skill,
                    track.phase.clone(),
                    Some(track.frame),
                )
            })
            .unwrap_or((None, 0, "idle".to_owned(), None));
        self.record_kv(
            "input",
            cast,
            skill,
            0,
            &phase,
            frame,
            vec![("key", json!(key)), ("down", json!(down))],
        );
        if down {
            self.keys.insert(key.to_owned());
        } else {
            self.keys.remove(key);
        }

        let mut script = self.script.take();
        let handled = script
            .as_mut()
            .and_then(|script| script.on_input(self, key, down));
        self.script = script;
        if let Some(result) = handled {
            return result;
        }
        if !down {
            return true;
        }
        if matches!(key, "left" | "right" | "up" | "down") {
            if self.active.is_none() {
                let axis = self.axis("x");
                if axis != 0 {
                    self.actor.dir = axis;
                }
            }
            return true;
        }
        if key == "A" {
            return self.start_script(self.actor.variant);
        }
        false
    }

    pub fn axis(&self, axis: &str) -> i32 {
        if axis == "x" {
            i32::from(self.keys.contains("right")) - i32::from(self.keys.contains("left"))
        } else {
            i32::from(self.keys.contains("down")) - i32::from(self.keys.contains("up"))
        }
    }

    pub fn advance(&mut self, ms: f64) -> Result<(), ArenaError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(ArenaError::InvalidAdvance(ms));
        }
        self.pending_ms += ms;
        while self.pending_ms + PENDING_EPSILON >= self.dt_ms {
            self.pending_ms = (self.pending_ms - self.dt_ms).max(0.0);
            self.step();
        }
        Ok(())
    }

    fn step(&mut self) {
        let dt = self.dt_ms;
        let next = self.base_step_ms;
        self.next_world_update_ms = self.now_ms + dt + next;
        self.tick_origin = Some(self.actor.pose());
        self.tick_origin_elapsed_ms = self.active.as_ref().map(|track| track.elapsed_ms);
        let interval = self
            .active
            .as_ref()
            .and_then(|track| track.contact_interval_ms);
        let substeps = collision_substeps(dt, interval);
        if substeps.len() > 1 {
            let sub = dt / substeps.len() as f64;
            self.dt_ms = sub;
            for _ in 0..substeps.len() {
                self.update_scene();
            }
        } else {
            self.update_scene();
        }
        self.dt_ms = next;
        self.step_index += 1;
        self.now_ms = self.step_index as f64 * self.base_step_ms;
    }

    fn update_scene(&mut self) {
        self.collision_step += 1;
        self.now_ms += self.dt_ms;
        self.actor.previous = Some(self.actor.pose());
        self.tick_origin.get_or_insert(self.actor.pose());
        self.update_objects();
        let advanced = self.advance_active();
        let active_before_script = self
            .active
            .as_ref()
            .map(|track| (track.cast_id, track.skill, track.phase.clone(), track.frame));

        let mut script = self.script.take();
        if let Some(script) = script.as_mut() {
            script.on_step(self, advanced);
        }
        self.script = script;

        let same_active = active_before_script.is_some()
            && self
                .active
                .as_ref()
                .map(|track| (track.cast_id, track.skill, track.phase.clone(), track.frame))
                == active_before_script;
        if advanced && same_active {
            self.contact_active();
        }

        let mut script = self.script.take();
        if let Some(script) = script.as_mut() {
            script.on_tick(self);
        }
        self.script = script;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoopScript;
    impl ControlScript for NoopScript {
        fn start(&mut self, _arena: &mut ControlArena, _variant: u32) -> bool {
            false
        }
    }

    #[test]
    fn pending_advance_and_substeps_reproduce_old_world_time() {
        let mut arena = ControlArena::new(ArenaOptions::default()).unwrap();
        arena.install_script(Box::new(NoopScript));
        arena.advance(130.0).unwrap();
        assert_eq!(arena.now_ms, 117.0);
        assert_eq!(arena.pending_ms, 13.0);
        arena.advance(39.0).unwrap();
        assert_eq!(arena.now_ms, 156.0);
        assert_eq!(arena.pending_ms, 13.0);
        arena.advance(181.0).unwrap();
        assert_eq!(arena.now_ms, 331.5);
        assert_eq!(arena.pending_ms, 18.5);
        arena.advance(6650.0).unwrap();
        assert_eq!(arena.now_ms, 6981.0);
        assert_eq!(arena.pending_ms, 19.0);
    }

    #[test]
    fn invalid_step_and_negative_advance_are_rejected() {
        let mut options = ArenaOptions::default();
        options.base_step_ms = 0.0;
        assert_eq!(
            ControlArena::new(options).err(),
            Some(ArenaError::InvalidStep(0.0))
        );
        let mut arena = ControlArena::new(ArenaOptions::default()).unwrap();
        assert_eq!(
            arena.advance(-1.0).err(),
            Some(ArenaError::InvalidAdvance(-1.0))
        );
    }
}
