//! Rust migration of shared 0:20 Ground Wave (`slayer/shared.mjs` +
//! `weaponmaster/timing.mjs::groundWave`).
//!
//! Covers the branch-2 normal path: `wave.ani` with the legacy first-frame
//! delay removed, slideBy(static[1],static[2]), spawning object 20001 at the
//! frame-3 event from the world-step origin, scaled by the level row, with
//! its independent `normalwavefire.ani` clock. Real damage coefficients,
//! passives, layer/effect tracks and rendering remain later work.

use dnf_sim::control::{
    ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, Pose, TargetOption,
};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 20;
const ACTOR_PATH: &str = "character/swordman/animation/wave.ani";
const OBJECT_PATH: &str = "passiveobject/character/swordman/animation/normalwavefire.ani";
const OBJECT_ATTACK_PATH: &str = "passiveobject/character/swordman/attackinfo/normalwave.atk";
const OBJECT_ID: u32 = 20001;
const ACTOR_SLOT: u32 = 30;
const ACTOR_LIMIT_MS: f64 = 250.0;

pub struct GroundWaveScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    slide_speed: f64,
    slide_accel: f64,
    object_scale: f64,
    cast_id: Option<u32>,
    sent_wave: bool,
    finished: bool,
}

impl GroundWaveScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if !(2..=5).contains(&branch) || !speed.is_finite() || speed <= 0.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let static_values = record.manifest.get("static")?.as_array()?;
        let row = record
            .manifest
            .get("levelRows")?
            .as_array()?
            .get(level as usize - 1)?
            .as_array()?;
        Some(Self {
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            slide_speed: static_values.get(1)?.as_f64()?,
            slide_accel: static_values.get(2)?.as_f64()?,
            object_scale: row.get(1)?.as_f64()? / 100.0,
            cast_id: None,
            sent_wave: false,
            finished: false,
        })
    }

    pub fn create_arena(branch: u32, level: u32, variant: u32, speed: f64) -> Option<ControlArena> {
        let script = Self::for_branch(branch, level, speed)?;
        let mut arena = ControlArena::new(ArenaOptions {
            level,
            variant,
            speed,
            targets: vec![TargetOption::bag_at_dx(100.0)],
            ..ArenaOptions::default()
        })
        .ok()?;
        arena.install_script(Box::new(script));
        Some(arena)
    }
}

impl ControlScript for GroundWaveScript {
    fn start(&mut self, arena: &mut ControlArena, variant: u32) -> bool {
        if arena.active.is_some() {
            return arena.reject("busy", "A");
        }
        if arena.actor.hp <= 0 {
            return arena.reject("dead", "A");
        }
        if arena
            .timers
            .get(&SKILL_ID)
            .is_some_and(|until| *until > arena.now_ms)
        {
            return arena.reject("cooldown", "A");
        }
        if arena.actor.mp < self.mp_cost {
            return arena.reject("mp", "A");
        }
        let cast_rate = (arena.actor.speed / 100.0).max(0.1);
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "地裂·波动剑",
            Some(self.action),
            self.level,
            variant,
            cast_rate,
        );
        arena.actor.mp -= self.mp_cost;
        arena
            .timers
            .insert(SKILL_ID, arena.now_ms + self.cooldown_ms as f64);
        arena.record_cast(
            "cost",
            cast_id,
            "idle",
            None,
            vec![
                ("mp", json!(self.mp_cost)),
                ("cubes", json!(0)),
                ("cooldown", json!(self.cooldown_ms)),
                ("weapon", json!("katana")),
                ("group", json!(0)),
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        let raw = actor_clip();
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "地裂·波动剑",
            ACTOR_PATH,
            ACTOR_SLOT,
            Some(self.action),
            cast_rate,
            &raw,
            ACTOR_LIMIT_MS,
            false,
            Some(5.0),
        ) {
            return false;
        }
        arena.configure_slide(self.slide_speed, self.slide_accel, f64::INFINITY);
        arena.voice(cast_id, "SM_WAVE", "voice");
        arena.voice(cast_id, "WAVE_CREATE", "skill");
        self.cast_id = Some(cast_id);
        self.sent_wave = false;
        self.finished = false;
        true
    }

    fn on_step(&mut self, arena: &mut ControlArena, advanced: bool) {
        if !advanced || self.finished {
            return;
        }
        let Some(track) = arena.active.as_ref() else {
            return;
        };
        let spawn_now = self.cast_id.is_some() && !self.sent_wave && track.frame >= 3;
        let elapsed = track.elapsed_ms;
        let limit = track.limit_ms;
        if spawn_now {
            self.sent_wave = true;
            let position = arena.tick_origin.unwrap_or_else(|| arena.actor.pose());
            let (Some(cast_id), wave_clock) = (self.cast_id, object_clip()) else {
                return;
            };
            let index = arena.spawn_object(
                cast_id,
                SKILL_ID,
                OBJECT_ID,
                OBJECT_PATH,
                &wave_clock,
                self.object_scale,
                Pose {
                    x: position.x,
                    y: position.y,
                    z: position.z,
                    dir: position.dir,
                },
            );
            arena.install_object_attack(
                index,
                "attack",
                OBJECT_ATTACK_PATH,
                OBJECT_ATTACK_PATH,
                10.0,
                Some("FLAMES_HIT"),
            );
        }
        if elapsed >= limit {
            self.finished = true;
            arena.finish_active("complete");
            self.cast_id = None;
        }
    }
}


/// `wave.ani` starts with a 10 s hold. Legacy `firstDelay=0` removes that
/// first frame after scaling; representing its raw duration as zero gives the
/// exact same scaled boundaries while keeping rate 1.485 in the motion event.
fn actor_clip() -> Clip {
    let durations = [0.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 150.0];
    let mut start = 0.0;
    let mut frames = Vec::with_capacity(9);
    for (index, duration) in durations.into_iter().enumerate() {
        let end = start + duration;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes: Vec::new(),
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(ACTOR_PATH, frames, false).expect("ground wave clip is monotone")
}

fn object_clip() -> Clip {
    let boxes: [Vec<[f32; 6]>; 5] = [
        vec![[11.0, -20.0, -18.0, 238.0, 40.0, 120.0]],
        vec![[14.0, -20.0, -19.0, 244.0, 40.0, 122.0]],
        vec![[19.0, -20.0, -22.0, 245.0, 40.0, 143.0]],
        vec![],
        vec![],
    ];
    let frames = boxes
        .into_iter()
        .enumerate()
        .map(|(index, attack_boxes)| ClipFrame {
            frame: index as i32,
            start_ms: f64::from(index as u32) * 65.0,
            end_ms: f64::from(index as u32 + 1) * 65.0,
            attack_boxes,
            has_screen_events: false,
        })
        .collect();
    Clip::new(OBJECT_PATH, frames, false).expect("normal wave fire clip is monotone")
}
