//! Rust migration of the shared 0:11 Thrust variant-1 “dash drill” path.
//!
//! The manual linked-dash path (`variant==0`) needs the separate prepare/dash
//! controller and is rejected. The migrated drill path has two stages:
//! dashattack.ani (dx=80, string attack slot), then dashattackmultihit.ani
//! (dx=45, attack slot 13), both attack1 and 70 ms hit pause fallback.
//! Passive profiles, real damage and audio/graphics remain later slices.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 11;
const FIRST_PATH: &str = "character/swordman/animation/dashattack.ani";
const FIRST_ATTACK: &str = "character/swordman/attackinfo/dashattack.atk";
const SECOND_PATH: &str = "character/swordman/animation/dashattackmultihit.ani";
const SECOND_ATTACK: &str = "character/swordman/attackinfo/dashattackmultihit.atk";
const SECOND_SLOT: u32 = 13;
const HIT_PAUSE_MS: f64 = 70.0;

pub struct DashThrustScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    variant: u32,
    stage_index: usize,
    cast_id: Option<u32>,
    finished: bool,
}

impl DashThrustScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if !(2..=5).contains(&branch) || !speed.is_finite() || speed <= 0.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        Some(Self {
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            variant: 0,
            stage_index: 0,
            cast_id: None,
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

    fn enter_stage(&mut self, arena: &mut ControlArena, cast_id: u32, stage: usize) -> bool {
        let (path, raw, dx, key) = if stage == 0 {
            (FIRST_PATH, first_clip(), 80.0, "attack1")
        } else {
            (SECOND_PATH, second_clip(), 45.0, "attack1")
        };
        let cast_rate = (arena.actor.speed / 100.0).max(0.1);
        let limit = raw
            .at_rate(cast_rate)
            .map_or(if stage == 0 { 420.0 } else { 334.0 }, |clip| {
                clip.duration_ms
            });
        let slot = if stage == 0 { 0 } else { 32 };
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "连突刺",
            path,
            slot,
            Some(self.action),
            cast_rate,
            &raw,
            limit,
            false,
            Some(5.0),
        ) {
            return false;
        }
        if stage == 0 {
            arena.install_active_attack_value(
                key,
                json!(FIRST_ATTACK),
                FIRST_ATTACK,
                HIT_PAUSE_MS,
                Some("R_KATANAA_HIT"),
            );
            arena.configure_motion(Some(dx), None, None, None, false);
            arena.voice(cast_id, "SM_THRUST", "voice");
        } else {
            arena.install_active_attack(
                key,
                SECOND_SLOT,
                SECOND_ATTACK,
                HIT_PAUSE_MS,
                Some("R_KATANAA_HIT"),
            );
            arena.configure_motion(Some(dx), None, None, None, false);
            arena.voice(cast_id, "SWORD_THRUST", "skill");
        }
        true
    }
}

impl ControlScript for DashThrustScript {
    fn start(&mut self, arena: &mut ControlArena, variant: u32) -> bool {
        if variant == 0 {
            return arena.reject("dashOnly", "A");
        }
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
            "连突刺",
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
        self.variant = variant;
        self.stage_index = 0;
        self.cast_id = Some(cast_id);
        self.finished = false;
        self.enter_stage(arena, cast_id, 0)
    }

    fn on_step(&mut self, arena: &mut ControlArena, advanced: bool) {
        if !advanced || self.finished {
            return;
        }
        let Some(track) = arena.active.as_ref() else {
            return;
        };
        if track.elapsed_ms < track.limit_ms {
            return;
        }
        if self.stage_index == 0 {
            self.stage_index = 1;
            let Some(cast_id) = self.cast_id else {
                return;
            };
            if !self.enter_stage(arena, cast_id, 1) {
                arena.finish_active("complete");
                self.finished = true;
                self.cast_id = None;
            }
        } else {
            self.finished = true;
            arena.finish_active("complete");
            self.cast_id = None;
        }
    }
}


fn clip_from(path: &str, durations: &[f64], boxes: &[Vec<[f32; 6]>]) -> Clip {
    let mut start = 0.0;
    let mut frames = Vec::with_capacity(durations.len());
    for (index, duration) in durations.iter().copied().enumerate() {
        let end = start + duration;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes: boxes.get(index).cloned().unwrap_or_default(),
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(path, frames, false).expect("dash clip is monotone")
}

fn first_clip() -> Clip {
    let boxes = [
        vec![],
        vec![],
        vec![[22.0, -13.0, 55.0, 85.0, 26.0, 27.0]],
        vec![[77.0, -13.0, 46.0, 99.0, 26.0, 27.0]],
        vec![[77.0, -13.0, 46.0, 99.0, 26.0, 27.0]],
        vec![[77.0, -13.0, 46.0, 99.0, 26.0, 27.0]],
        vec![[77.0, -13.0, 46.0, 99.0, 26.0, 27.0]],
        vec![[77.0, -13.0, 46.0, 99.0, 26.0, 27.0]],
        vec![[77.0, -13.0, 46.0, 99.0, 26.0, 27.0]],
        vec![],
    ];
    clip_from(
        FIRST_PATH,
        &[100.0, 80.0, 50.0, 100.0, 60.0, 60.0, 60.0, 60.0, 30.0, 30.0],
        &boxes,
    )
}

fn second_clip() -> Clip {
    let boxes = [
        vec![],
        vec![[77.0, -13.0, 44.0, 112.0, 26.0, 32.0]],
        vec![[77.0, -13.0, 44.0, 112.0, 26.0, 32.0]],
        vec![[77.0, -13.0, 44.0, 112.0, 26.0, 32.0]],
        vec![[77.0, -13.0, 44.0, 112.0, 26.0, 32.0]],
        vec![[77.0, -13.0, 44.0, 112.0, 26.0, 32.0]],
        vec![[77.0, -13.0, 44.0, 112.0, 26.0, 32.0]],
        vec![],
    ];
    clip_from(
        SECOND_PATH,
        &[100.0, 100.0, 60.0, 60.0, 60.0, 60.0, 30.0, 30.0],
        &boxes,
    )
}
