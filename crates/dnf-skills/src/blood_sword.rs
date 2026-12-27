//! Berserker 0:103 Blood Sword first slice.
//!
//! This models the observed normal, single-target hit path at level 38 and
//! heavy-weapon speed 169.5%: make -> thrust -> independent object 20066 ->
//! explosion pose, including the two-stage normal-hit glide and the
//! normalized 500ms bleed ledger. Real final damage numbers, the no-hit F13
//! branch, passives and other branches are not yet part of this slice.

use dnf_core::{Box6, Tick};
use dnf_script::{FrameScript, MotionScript, ScriptSet};
use dnf_sim::{
    Entity, FrameClock, SimEvent, SimEventKind, TICKS_PER_MS, WORLD_STEP_TICKS, ticks_to_ms,
};
use thiserror::Error;

const SKILL_ID: u32 = 103;
const OBJECT_ID: u32 = 20066;
const MAKE_PATH: &str = "character/swordman/animation/bloodswordmake.ani";
const CHARGE_PATH: &str = "character/swordman/animation/bloodswordcharge.ani";
const EXPLOSION_POSE_PATH: &str = "character/swordman/animation/bloodswordexplosion.ani";
const EXPLOSION_OBJECT_PATH: &str =
    "passiveobject/character/swordman/animation/bloodswordexplosion/explosion_28.ani";
const FX_SWORD_EXPLOSION_PATH: &str =
    "character/swordman/effect/animation/bloodsword/bloodsword_swordexplosion01.ani";
const DUST_PATH: &str = "character/swordman/effect/animation/bloodsword/dust.ani";
const VP2_OBJECT_PATH: &str = "passiveobject/character/swordman/animation/bloodswordexplosion/bloodybeads/bsenhancedexplosion_16.ani";
const ACTOR_MAX_HP: f32 = 10_000.0;
const TARGET_HURTBOX: Box6 = Box6::new(-19.0, -13.0, 0.0, 38.0, 26.0, 108.0);
const GLIDE_SPEED: f32 = 400.0;
const GLIDE_ACCEL: f32 = -1000.0;
const GLIDE_RATE: f32 = 1.695;
const EXPLOSION_GLIDE_SPEED: f32 = 420.0;
const EXPLOSION_GLIDE_ACCEL: f32 = -840.0;
const OBJECT_HEIGHT: f32 = 60.0;

#[derive(Debug, Error)]
pub enum TrialError {
    #[error("missing motion script: {0}")]
    MissingMotion(String),
    #[error("facing must be 1 or -1, got {0}")]
    InvalidFacing(i32),
    #[error("0:103 variant {0} is not implemented")]
    UnsupportedVariant(u8),
    #[error("initial HP must be finite and in 0..=10000, got {0}")]
    InvalidHp(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhaseKind {
    Make,
    Charge,
    ExplosionPose,
}

#[derive(Clone, Debug)]
struct ActivePhase {
    kind: PhaseKind,
    started: Tick,
    last_frame: Option<usize>,
    limit: Option<Tick>,
}

#[derive(Clone, Debug)]
struct ExplosionObject {
    id: u32,
    active_tick: Tick,
    active: bool,
    last_frame: Option<usize>,
    hit: bool,
}

pub struct BloodSwordTrial {
    make_motion: MotionScript,
    charge_motion: MotionScript,
    explosion_pose_motion: MotionScript,
    explosion_object_motion: MotionScript,
    vp2_object_motion: MotionScript,
    make_clock: FrameClock,
    charge_clock: FrameClock,
    explosion_pose_clock: FrameClock,
    explosion_object_clock: FrameClock,
    vp2_object_clock: FrameClock,
    dust_motion: MotionScript,
    dust_clock: FrameClock,
    sword_fx_motion: MotionScript,
    sword_fx_clock: FrameClock,
    actor_layer_motions: Vec<MotionScript>,
    object_layer_motions: Vec<MotionScript>,
    vp2_object_layer_motions: Vec<MotionScript>,
    now: Tick,
    next_update: Tick,
    actor_phase: Option<ActivePhase>,
    pending_phase: Option<PhaseKind>,
    explosion_object: Option<ExplosionObject>,
    rearm_thrust_at: Option<Tick>,
    effect_spawn_at: Option<Tick>,
    dust_started: Option<Tick>,
    sword_fx_started: Option<Tick>,
    contact_actor_x: Option<f32>,
    bleed_until: Option<Tick>,
    bleed_next_due: Option<Tick>,
    actor_x: f32,
    charge_distance: f32,
    charge_moving_from: Option<Tick>,
    glide_carry: f32,
    explosion_from_x: f32,
    object_origin: Option<[f32; 3]>,
    thrust_hit: bool,
    target_x: f32,
    target_y: f32,
    facing: i32,
    variant: u8,
    cooldown_ready_at: Tick,
    vp1_whiff_cooldown_applied: bool,
    actor_hp: f32,
    still: bool,
    events: Vec<SimEvent>,
    ended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrialView<'a> {
    pub motion_id: &'a str,
    pub frame_index: usize,
}

impl BloodSwordTrial {
    pub fn from_scripts(
        scripts: &ScriptSet,
        target_x: f32,
        facing: i32,
    ) -> Result<Self, TrialError> {
        Self::from_scripts_with_variant(scripts, target_x, facing, 0)
    }

    pub fn from_scripts_with_variant(
        scripts: &ScriptSet,
        target_x: f32,
        facing: i32,
        variant: u8,
    ) -> Result<Self, TrialError> {
        Self::from_scripts_with_variant_hp(scripts, target_x, facing, variant, ACTOR_MAX_HP)
    }

    pub fn from_scripts_with_variant_hp(
        scripts: &ScriptSet,
        target_x: f32,
        facing: i32,
        variant: u8,
        initial_hp: f32,
    ) -> Result<Self, TrialError> {
        if facing != 1 && facing != -1 {
            return Err(TrialError::InvalidFacing(facing));
        }
        if variant > 2 {
            return Err(TrialError::UnsupportedVariant(variant));
        }
        if !initial_hp.is_finite() || !(0.0..=ACTOR_MAX_HP).contains(&initial_hp) {
            return Err(TrialError::InvalidHp(initial_hp));
        }
        let get = |path: &str| {
            scripts
                .motion(path)
                .cloned()
                .ok_or_else(|| TrialError::MissingMotion(path.to_string()))
        };
        let make_motion = get(MAKE_PATH)?;
        let charge_motion = get(CHARGE_PATH)?;
        let explosion_pose_motion = get(EXPLOSION_POSE_PATH)?;
        let explosion_object_motion = get(EXPLOSION_OBJECT_PATH)?;
        let vp2_object_motion = get(VP2_OBJECT_PATH)?;
        // Make uses 250% then returns to the normal attack channel at F15.
        let make_clock = FrameClock::new(&make_motion, &[(0, 250.0), (15, 169.5)]);
        let charge_clock = FrameClock::new(&charge_motion, &[(0, 169.5)]);
        let explosion_pose_clock = FrameClock::new(&explosion_pose_motion, &[(0, 100.0)]);
        let explosion_object_clock = FrameClock::new(&explosion_object_motion, &[(0, 100.0)]);
        let vp2_object_clock = FrameClock::new(&vp2_object_motion, &[(0, 100.0)]);
        let dust_motion = get(DUST_PATH)?;
        let dust_clock = FrameClock::new(&dust_motion, &[(0, 169.5)]);
        let sword_fx_motion = get(FX_SWORD_EXPLOSION_PATH)?;
        let sword_fx_clock = FrameClock::new(&sword_fx_motion, &[(0, 100.0)]);
        let mut actor_layer_motions: Vec<MotionScript> = Vec::new();
        for motion in [&make_motion, &charge_motion, &explosion_pose_motion] {
            for layer in &motion.layers {
                if layer.kind == "add"
                    && !actor_layer_motions
                        .iter()
                        .any(|existing| existing.id == layer.clip)
                {
                    actor_layer_motions.push(get(&layer.clip)?);
                }
            }
        }
        let mut object_layer_motions: Vec<MotionScript> = Vec::new();
        for layer in &explosion_object_motion.layers {
            if layer.kind != "create-draw-only-object" {
                object_layer_motions.push(get(&layer.clip)?);
            }
        }
        let mut vp2_object_layer_motions: Vec<MotionScript> = Vec::new();
        for layer in &vp2_object_motion.layers {
            if layer.kind != "create-draw-only-object" {
                vp2_object_layer_motions.push(get(&layer.clip)?);
            }
        }
        let mut trial = Self {
            make_motion,
            charge_motion,
            explosion_pose_motion,
            explosion_object_motion,
            vp2_object_motion,
            make_clock,
            charge_clock,
            explosion_pose_clock,
            explosion_object_clock,
            vp2_object_clock,
            dust_motion,
            dust_clock,
            sword_fx_motion,
            sword_fx_clock,
            actor_layer_motions,
            object_layer_motions,
            vp2_object_layer_motions,
            now: Tick::ZERO,
            next_update: Tick(WORLD_STEP_TICKS),
            actor_phase: None,
            pending_phase: None,
            explosion_object: None,
            rearm_thrust_at: None,
            effect_spawn_at: None,
            dust_started: None,
            sword_fx_started: None,
            contact_actor_x: None,
            bleed_until: None,
            bleed_next_due: None,
            actor_x: 0.0,
            charge_distance: 0.0,
            charge_moving_from: None,
            glide_carry: 0.0,
            explosion_from_x: 0.0,
            object_origin: None,
            thrust_hit: false,
            target_x,
            target_y: 0.0,
            facing,
            variant,
            cooldown_ready_at: Tick(18_000 * TICKS_PER_MS),
            vp1_whiff_cooldown_applied: false,
            actor_hp: if variant == 2 {
                initial_hp * 0.97
            } else {
                initial_hp
            },
            still: false,
            events: Vec::new(),
            ended: false,
        };
        trial.emit(Tick::ZERO, SimEventKind::CastBegin { skill: SKILL_ID });
        trial.start_phase(PhaseKind::Make, Tick::ZERO);
        Ok(trial)
    }

    pub fn now(&self) -> Tick {
        self.now
    }

    pub fn events(&self) -> &[SimEvent] {
        &self.events
    }

    pub fn is_ended(&self) -> bool {
        self.ended
    }

    pub fn elapsed_ms(&self) -> f64 {
        ticks_to_ms(self.now)
    }

    pub fn target_x(&self) -> f32 {
        self.target_x
    }

    pub fn variant(&self) -> u8 {
        self.variant
    }

    pub fn object_scale(&self) -> f32 {
        match self.variant {
            1 => 1.5,
            2 => 1.2,
            _ => 1.0,
        }
    }

    pub fn actor_hp(&self) -> f32 {
        self.actor_hp
    }

    /// Hold the back key: thrust and ExplosionPose glides are suppressed,
    /// while frame6 contact and the explosion still happen at the origin.
    pub fn set_still(&mut self, still: bool) {
        self.still = still;
    }

    pub fn cooldown_ready_at(&self) -> Tick {
        self.cooldown_ready_at
    }

    pub fn cooldown_remaining_ms(&self) -> f64 {
        ticks_to_ms(Tick(self.cooldown_ready_at.0.saturating_sub(self.now.0)))
    }

    pub fn actor_x(&self) -> f32 {
        self.actor_x
    }

    pub fn object_origin_x(&self) -> Option<f32> {
        self.object_origin.map(|origin| origin[0])
    }

    pub fn contact_actor_x(&self) -> Option<f32> {
        self.contact_actor_x
    }

    pub fn dust_view(&self) -> Option<TrialView<'_>> {
        let local = Tick(self.now.0.saturating_sub(self.dust_started?.0));
        Some(TrialView {
            motion_id: &self.dust_motion.id,
            frame_index: self.dust_clock.frame_at(local)?,
        })
    }

    pub fn sword_fx_view(&self) -> Option<TrialView<'_>> {
        let local = Tick(self.now.0.saturating_sub(self.sword_fx_started?.0));
        Some(TrialView {
            motion_id: &self.sword_fx_motion.id,
            frame_index: self.sword_fx_clock.frame_at(local)?,
        })
    }

    pub fn actor_view(&self) -> Option<TrialView<'_>> {
        let phase = self.actor_phase.as_ref()?;
        let local = Tick(self.now.0.saturating_sub(phase.started.0));
        let frame_index = self.clock(phase.kind).frame_at(local)?;
        Some(TrialView {
            motion_id: &self.motion(phase.kind).id,
            frame_index,
        })
    }

    /// Static ALS `[add]` layers of the current actor pose, in draw order.
    /// The old stage samples layer clips with the parent's rate-scaled local
    /// time (their own clocks are not rate-scaled again). They share the
    /// parent's lifetime and disappear with it.
    pub fn actor_layer_views(&self) -> Vec<TrialView<'_>> {
        let Some(phase) = self.actor_phase.as_ref() else {
            return Vec::new();
        };
        let local = Tick(self.now.0.saturating_sub(phase.started.0));
        let motion = self.motion(phase.kind);
        let starts = self.clock(phase.kind).starts();
        let mut layers: Vec<_> = motion
            .layers
            .iter()
            .filter(|layer| layer.kind == "add")
            .collect();
        layers.sort_by_key(|layer| layer.order);
        let mut views = Vec::new();
        for layer in layers {
            let Some(child) = self
                .actor_layer_motions
                .iter()
                .find(|candidate| candidate.id == layer.clip)
            else {
                continue;
            };
            let Ok(index) = usize::try_from(layer.start_frame) else {
                continue;
            };
            let Some(&(start, _)) = starts.get(index) else {
                continue;
            };
            if local < start {
                continue;
            }
            let child_local = Tick(local.0.saturating_sub(start.0));
            let clock = FrameClock::new(child, &[]);
            if let Some(frame_index) = clock.frame_at(child_local) {
                views.push(TrialView {
                    motion_id: &child.id,
                    frame_index,
                });
            }
        }
        views
    }

    pub fn object_view(&self) -> Option<TrialView<'_>> {
        let object = self.explosion_object.as_ref()?;
        if !object.active {
            return None;
        }
        let local = Tick(self.now.0.saturating_sub(object.active_tick.0));
        let frame_index = self.object_clock().frame_at(local)?;
        Some(TrialView {
            motion_id: &self.object_motion().id,
            frame_index,
        })
    }

    fn object_motion(&self) -> &MotionScript {
        if self.variant == 2 {
            &self.vp2_object_motion
        } else {
            &self.explosion_object_motion
        }
    }

    fn object_clock(&self) -> &FrameClock {
        if self.variant == 2 {
            &self.vp2_object_clock
        } else {
            &self.explosion_object_clock
        }
    }

    fn active_object_layer_motions(&self) -> &[MotionScript] {
        if self.variant == 2 {
            &self.vp2_object_layer_motions
        } else {
            &self.object_layer_motions
        }
    }

    /// Static ALS add-layers of object 20066. Negative layer ids draw behind
    /// explosion_28; positive ids draw in front of it (the old stage sorts by
    /// depth, then z = layer id, then order).
    pub fn object_layer_views(&self) -> Vec<(i32, TrialView<'_>)> {
        let Some(object) = self.explosion_object.as_ref() else {
            return Vec::new();
        };
        if !object.active {
            return Vec::new();
        }
        let local = Tick(self.now.0.saturating_sub(object.active_tick.0));
        let starts = self.object_clock().starts();
        let mut views = Vec::new();
        for layer in &self.object_motion().layers {
            if layer.kind == "create-draw-only-object" {
                continue;
            }
            let Some(child) = self
                .active_object_layer_motions()
                .iter()
                .find(|candidate| candidate.id == layer.clip)
            else {
                continue;
            };
            let Ok(index) = usize::try_from(layer.start_frame) else {
                continue;
            };
            let Some(&(start, _)) = starts.get(index) else {
                continue;
            };
            if local < start {
                continue;
            }
            let clock = FrameClock::new(child, &[]);
            if let Some(frame_index) = clock.frame_at(Tick(local.0.saturating_sub(start.0))) {
                views.push((
                    layer.layer_id.unwrap_or(0),
                    TrialView {
                        motion_id: &child.id,
                        frame_index,
                    },
                ));
            }
        }
        views.sort_by_key(|(layer_id, _)| *layer_id);
        views
    }

    pub fn object_spawned(&self) -> bool {
        self.explosion_object.is_some()
    }

    pub fn hit_count(&self) -> usize {
        self.events
            .iter()
            .filter(|event| matches!(event.kind, SimEventKind::Hit { .. }))
            .count()
    }

    pub fn write_count(&self) -> usize {
        self.events
            .iter()
            .filter(|event| matches!(event.kind, SimEventKind::Write { .. }))
            .count()
    }

    pub fn bleed_write_count(&self) -> usize {
        self.events
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    SimEventKind::Write { ref key, .. } if key == "bleed"
                )
            })
            .count()
    }

    /// Advance through the next 19.5 ms world update.
    pub fn advance(&mut self) -> bool {
        if self.ended {
            return false;
        }
        let tick = self.next_update;
        self.now = tick;
        self.next_update += WORLD_STEP_TICKS;

        // F6 contact rearms the same frame's list on the next world update.
        // The old practice timeline records a second thrust accept at 448.5 ms.
        if self.rearm_thrust_at == Some(tick) {
            self.rearm_thrust_at = None;
            self.emit(
                tick,
                SimEventKind::Hit {
                    source: Entity::Actor,
                    target: Entity::Target,
                    key: "attack".into(),
                },
            );
            self.emit(
                tick,
                SimEventKind::Sound {
                    entity: Entity::Actor,
                    key: "SQUARESWDB_HIT".into(),
                },
            );
        }
        if self.effect_spawn_at == Some(tick) {
            self.effect_spawn_at = None;
            self.sword_fx_started = Some(tick);
            self.emit(
                tick,
                SimEventKind::EffectSpawn {
                    entity: Entity::Actor,
                    path: FX_SWORD_EXPLOSION_PATH.into(),
                },
            );
        }
        if let Some(kind) = self.pending_phase.take() {
            self.start_phase(kind, tick);
        }
        self.update_actor_phase(tick);
        self.update_explosion_object(tick);
        self.update_bleed(tick);
        if !self.ended
            && self.actor_phase.is_none()
            && self.pending_phase.is_none()
            && self.bleed_until.is_none()
        {
            let explosion_finished = match &self.explosion_object {
                None => true,
                Some(object) => {
                    object.active
                        && self
                            .object_clock()
                            .frame_at(Tick(tick.0.saturating_sub(object.active_tick.0)))
                            .is_none()
                }
            };
            if explosion_finished {
                self.ended = true;
            }
        }
        true
    }

    pub fn run_until(&mut self, until: Tick) {
        while !self.ended && self.next_update <= until {
            self.advance();
        }
    }

    fn emit(&mut self, tick: Tick, kind: SimEventKind) {
        self.events.push(SimEvent::new(tick, kind));
    }

    fn clock(&self, kind: PhaseKind) -> &FrameClock {
        match kind {
            PhaseKind::Make => &self.make_clock,
            PhaseKind::Charge => &self.charge_clock,
            PhaseKind::ExplosionPose => &self.explosion_pose_clock,
        }
    }

    fn motion(&self, kind: PhaseKind) -> &MotionScript {
        match kind {
            PhaseKind::Make => &self.make_motion,
            PhaseKind::Charge => &self.charge_motion,
            PhaseKind::ExplosionPose => &self.explosion_pose_motion,
        }
    }

    fn start_phase(&mut self, kind: PhaseKind, tick: Tick) {
        let path = self.motion(kind).id.clone();
        if kind == PhaseKind::ExplosionPose {
            self.explosion_from_x = self.actor_x;
        }
        if kind == PhaseKind::Charge && self.dust_started.is_none() {
            self.dust_started = Some(tick);
            self.emit(
                tick,
                SimEventKind::EffectSpawn {
                    entity: Entity::Actor,
                    path: DUST_PATH.into(),
                },
            );
        }
        self.emit(
            tick,
            SimEventKind::Phase {
                entity: Entity::Actor,
                path,
            },
        );
        self.actor_phase = Some(ActivePhase {
            kind,
            started: tick,
            last_frame: None,
            limit: None,
        });
    }

    fn update_actor_phase(&mut self, tick: Tick) {
        let Some(mut phase) = self.actor_phase.take() else {
            return;
        };
        let local = Tick(tick.0.saturating_sub(phase.started.0));
        let tick_origin_x = self.actor_x;
        if phase.kind == PhaseKind::Charge && !self.thrust_hit && !self.still {
            // thrust.travel: moving starts only on the update whose tickStart
            // is at/after Charge frame 5; contact itself is evaluated later
            // in the same update after this movement.
            let tick_start = Tick(local.0.saturating_sub(WORLD_STEP_TICKS));
            if let Some(&(f5_start, _)) = self.charge_clock.starts().get(5)
                && tick_start >= f5_start
            {
                let moving_from = *self.charge_moving_from.get_or_insert(tick_start);
                let elapsed_ms = ticks_to_ms(Tick(local.0.saturating_sub(moving_from.0))) as f32;
                let distance = sword_glide(GLIDE_SPEED, GLIDE_ACCEL, elapsed_ms, GLIDE_RATE);
                self.charge_distance = distance;
                self.actor_x = self.facing as f32 * distance.round();
            }
        } else if phase.kind == PhaseKind::ExplosionPose && !self.still {
            // stage 180: the fractional carry from the first glide plus the
            // second glide on the ExplosionPose clock (rate 1).
            let glide = self.glide_carry
                + sword_glide(
                    EXPLOSION_GLIDE_SPEED,
                    EXPLOSION_GLIDE_ACCEL,
                    ticks_to_ms(local) as f32,
                    1.0,
                );
            self.actor_x = self.explosion_from_x + self.facing as f32 * glide.round();
        }
        let current = self.clock(phase.kind).frame_at(local);
        if let Some(index) = current {
            let first = phase.last_frame.map_or(0, |last| last + 1);
            for frame_index in first..=index {
                for key in sound_keys(self.motion(phase.kind), frame_index) {
                    self.emit(
                        tick,
                        SimEventKind::Sound {
                            entity: Entity::Actor,
                            key,
                        },
                    );
                }
            }
            if phase.kind == PhaseKind::Charge && first <= 6 && index >= 6 && self.variant != 1 {
                // Weapon swing sound is independent of contact.
                self.emit(
                    tick,
                    SimEventKind::Sound {
                        entity: Entity::Actor,
                        key: "SQUARESWDB".into(),
                    },
                );
            }
            phase.last_frame = Some(index);
            if phase.kind == PhaseKind::Charge && self.variant == 1 && index >= 6 {
                let hit =
                    !self.thrust_hit && self.actor_attack_hits(&self.charge_motion.frames[index]);
                self.begin_vp1_explosion(tick, hit);
                return;
            }
            if phase.kind == PhaseKind::Charge
                && index == 13
                && !self.thrust_hit
                && self.explosion_object.is_none()
            {
                // Charge F13 "create no hit explosion": use the previous
                // pose's tickOrigin X, before this update's glide step.
                self.object_origin = Some([
                    tick_origin_x + 170.0 * self.facing as f32,
                    1.0,
                    OBJECT_HEIGHT,
                ]);
                self.emit(
                    tick,
                    SimEventKind::ObjectSpawn {
                        entity: Entity::Object(OBJECT_ID),
                        object: OBJECT_ID,
                    },
                );
                self.explosion_object = Some(ExplosionObject {
                    id: OBJECT_ID,
                    active_tick: tick + WORLD_STEP_TICKS,
                    active: false,
                    last_frame: None,
                    hit: false,
                });
            }
            if phase.kind == PhaseKind::Charge
                && index == 6
                && !self.thrust_hit
                && self.actor_attack_hits(&self.charge_motion.frames[index])
            {
                self.contact_charges(tick);
            }
            self.actor_phase = Some(phase);
            return;
        }

        // The animation clock reached or passed its end.
        if phase.kind == PhaseKind::ExplosionPose {
            // releaseAtIdle: reaching the end arms a limit one update ahead.
            if let Some(limit) = phase.limit {
                if tick >= limit {
                    self.emit(tick, SimEventKind::CastEnd);
                    self.actor_phase = None;
                    return;
                }
            } else {
                phase.limit = Some(tick + WORLD_STEP_TICKS);
            }
            self.actor_phase = Some(phase);
        } else if phase.kind == PhaseKind::Make {
            self.start_phase(PhaseKind::Charge, tick);
        } else {
            // releaseAtIdle for a completed no-contact Charge: CastEnd lands
            // one world update after the clock reaches its end.
            if let Some(limit) = phase.limit {
                if tick >= limit {
                    self.emit(tick, SimEventKind::CastEnd);
                    self.actor_phase = None;
                    return;
                }
            } else {
                phase.limit = Some(tick + WORLD_STEP_TICKS);
            }
            self.actor_phase = Some(phase);
        }
    }

    fn contact_charges(&mut self, tick: Tick) {
        self.thrust_hit = true;
        self.contact_actor_x = Some(self.actor_x);
        self.glide_carry = self.charge_distance - self.charge_distance.round();
        self.object_origin = Some([
            self.actor_x + 170.0 * self.facing as f32,
            1.0,
            OBJECT_HEIGHT,
        ]);
        self.bleed_until = Some(Tick(tick.0 + 7000 * TICKS_PER_MS));
        let period = 500 * TICKS_PER_MS;
        self.bleed_next_due = Some(Tick((tick.0 / period + 1) * period));
        self.emit(
            tick,
            SimEventKind::Hit {
                source: Entity::Actor,
                target: Entity::Target,
                key: "attack".into(),
            },
        );
        self.emit(
            tick,
            SimEventKind::ObjectSpawn {
                entity: Entity::Object(OBJECT_ID),
                object: OBJECT_ID,
            },
        );
        self.explosion_object = Some(ExplosionObject {
            id: OBJECT_ID,
            // Constructed at F6 contact, but its first world update is two
            // steps later (429 ms -> 468 ms in the recorded practice take).
            active_tick: tick + WORLD_STEP_TICKS * 2,
            active: false,
            last_frame: None,
            hit: false,
        });
        self.pending_phase = Some(PhaseKind::ExplosionPose);
        self.rearm_thrust_at = Some(tick + WORLD_STEP_TICKS);
        self.effect_spawn_at = Some(tick + WORLD_STEP_TICKS);
        self.emit(
            tick,
            SimEventKind::Sound {
                entity: Entity::Actor,
                key: "SQUARESWDB_HIT".into(),
            },
        );
    }

    /// VP1 (强化 I): Charge F6 explodes immediately on both hit and whiff.
    /// The object's first update is one world step later, and its 1.5x range
    /// scale also expands all attack volumes. The regular re-arm at +19.5ms
    /// and the SQUARESWDB hit/weapon cues do not exist in this variant.
    fn begin_vp1_explosion(&mut self, tick: Tick, hit: bool) {
        self.contact_actor_x = Some(self.actor_x);
        if hit {
            self.thrust_hit = true;
            self.bleed_until = Some(Tick(tick.0 + 7000 * TICKS_PER_MS));
            let period = 500 * TICKS_PER_MS;
            self.bleed_next_due = Some(Tick((tick.0 / period + 1) * period));
            self.emit(
                tick,
                SimEventKind::Hit {
                    source: Entity::Actor,
                    target: Entity::Target,
                    key: "attack".into(),
                },
            );
        }
        self.glide_carry = self.charge_distance - self.charge_distance.round();
        self.object_origin = Some([
            self.actor_x + 170.0 * self.facing as f32,
            1.0,
            OBJECT_HEIGHT,
        ]);
        self.emit(
            tick,
            SimEventKind::ObjectSpawn {
                entity: Entity::Object(OBJECT_ID),
                object: OBJECT_ID,
            },
        );
        self.explosion_object = Some(ExplosionObject {
            id: OBJECT_ID,
            active_tick: tick + WORLD_STEP_TICKS,
            active: false,
            last_frame: None,
            hit: false,
        });
        self.sword_fx_started = Some(tick);
        self.emit(
            tick,
            SimEventKind::EffectSpawn {
                entity: Entity::Actor,
                path: FX_SWORD_EXPLOSION_PATH.into(),
            },
        );
        self.start_phase(PhaseKind::ExplosionPose, tick);
    }

    fn update_explosion_object(&mut self, tick: Tick) {
        let Some(mut object) = self.explosion_object.take() else {
            return;
        };
        if tick < object.active_tick {
            self.explosion_object = Some(object);
            return;
        }
        let entity = Entity::Object(object.id);
        if !object.active {
            object.active = true;
            self.emit(
                tick,
                SimEventKind::ObjectFirstUpdate {
                    entity,
                    object: OBJECT_ID,
                },
            );
        }
        let local = Tick(tick.0.saturating_sub(object.active_tick.0));
        if let Some(index) = self.object_clock().frame_at(local) {
            let first = object.last_frame.map_or(0, |last| last + 1);
            for frame_index in first..=index {
                for key in sound_keys(self.object_motion(), frame_index) {
                    self.emit(tick, SimEventKind::Sound { entity, key });
                }
            }
            if first == 0 && self.variant != 2 {
                // The object's first frame also carries the explosion_14
                // layer's P_BLOODR_FIRE cue. It exists on the no-hit object too.
                self.emit(
                    tick,
                    SimEventKind::Sound {
                        entity,
                        key: "P_BLOODR_FIRE".into(),
                    },
                );
            }
            object.last_frame = Some(index);
            if !object.hit && self.object_attack_hits(&self.object_motion().frames[index]) {
                object.hit = true;
                self.emit(
                    tick,
                    SimEventKind::Hit {
                        source: entity,
                        target: Entity::Target,
                        key: "attack".into(),
                    },
                );
                self.emit(
                    tick,
                    SimEventKind::Write {
                        source: entity,
                        target: Entity::Target,
                        key: "attack".into(),
                        amount: 1,
                    },
                );
                self.emit(
                    tick,
                    SimEventKind::Sound {
                        entity,
                        key: "FIRE_PILLAR_HIT".into(),
                    },
                );
                if self.variant == 2 {
                    self.actor_hp = (self.actor_hp + ACTOR_MAX_HP * 0.10).min(ACTOR_MAX_HP);
                }
            }
        } else if self.variant == 1 && !object.hit && !self.vp1_whiff_cooldown_applied {
            // VP1 whiff: once the object animation reaches its end without a
            // connected hit, the remaining cooldown is shortened to 3 seconds
            // (old: s.timers.set(103, s.now + d[23])).
            self.vp1_whiff_cooldown_applied = true;
            self.cooldown_ready_at = Tick(tick.0 + 3000 * TICKS_PER_MS);
        }
        self.explosion_object = Some(object);
    }

    fn update_bleed(&mut self, tick: Tick) {
        let (Some(until), Some(mut due)) = (self.bleed_until, self.bleed_next_due) else {
            return;
        };
        let period = 500 * TICKS_PER_MS;
        while due <= tick {
            if due > until {
                break;
            }
            self.emit(
                tick,
                SimEventKind::Write {
                    source: Entity::Object(30582),
                    target: Entity::Target,
                    key: "bleed".into(),
                    amount: 1,
                },
            );
            due = Tick(due.0 + period);
        }
        self.bleed_next_due = Some(due);
        if self.actor_phase.is_none() && self.pending_phase.is_none() && tick >= until {
            self.ended = true;
        }
    }

    fn actor_attack_hits(&self, frame: &FrameScript) -> bool {
        let target = target_box(self.target_x, self.target_y);
        frame.attack_boxes.iter().any(|volume| {
            place_volume([self.actor_x, 0.0, 0.0], *volume, self.facing).overlaps(&target)
        })
    }

    fn object_attack_hits(&self, frame: &FrameScript) -> bool {
        let target = target_box(self.target_x, self.target_y);
        let origin = self.object_origin.unwrap_or([170.0, 1.0, 60.0]);
        let scale = self.object_scale();
        frame.attack_boxes.iter().any(|volume| {
            place_scaled_volume(origin, *volume, self.facing, scale).overlaps(&target)
        })
    }
}

fn sword_glide(speed: f32, accel: f32, elapsed_ms: f32, rate: f32) -> f32 {
    let t = (-speed / accel).min((elapsed_ms.max(0.0)) / 1000.0);
    (speed + 0.5 * accel * t) * t * rate
}

fn target_box(x: f32, y: f32) -> Box6 {
    Box6::new(
        x + TARGET_HURTBOX.x,
        y + TARGET_HURTBOX.y,
        TARGET_HURTBOX.z,
        TARGET_HURTBOX.width,
        TARGET_HURTBOX.depth,
        TARGET_HURTBOX.height,
    )
}

fn place_volume(origin: [f32; 3], volume: Box6, facing: i32) -> Box6 {
    let x = if facing >= 0 {
        origin[0] + volume.x
    } else {
        origin[0] - volume.x - volume.width
    };
    Box6::new(
        x,
        origin[1] + volume.y,
        origin[2] + volume.z,
        volume.width,
        volume.depth,
        volume.height,
    )
}

fn place_scaled_volume(origin: [f32; 3], volume: Box6, facing: i32, scale: f32) -> Box6 {
    let scaled = Box6::new(
        volume.x * scale,
        volume.y * scale,
        volume.z * scale,
        volume.width * scale,
        volume.depth * scale,
        volume.height * scale,
    );
    place_volume(origin, scaled, facing)
}

fn sound_keys(motion: &MotionScript, frame_index: usize) -> Vec<String> {
    let Some(frame) = motion.frames.get(frame_index) else {
        return Vec::new();
    };
    frame
        .events
        .iter()
        .filter(|event| event.tag == "play sound")
        .filter_map(|event| {
            event
                .args
                .first()
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_sim::TICKS_PER_MS;

    #[test]
    fn an_attack_box_hits_the_practice_target_position() {
        let volume = Box6::new(82.0, -20.0, 40.0, 133.0, 43.0, 50.0);
        assert!(place_volume([0.0; 3], volume, 1).overlaps(&target_box(100.0, 0.0)));
        assert!(!place_volume([0.0; 3], volume, 1).overlaps(&target_box(400.0, 0.0)));
    }

    #[test]
    fn object_attack_box_reaches_the_target() {
        let volume = Box6::new(-116.0, -67.0, -80.0, 232.0, 134.0, 174.0);
        assert!(place_volume([170.0, 1.0, 60.0], volume, 1).overlaps(&target_box(100.0, 0.0)));
    }

    #[test]
    fn half_millisecond_tick_roundtrip() {
        assert_eq!(Tick(897), Tick((448.5 * TICKS_PER_MS as f64) as u64));
    }
}
