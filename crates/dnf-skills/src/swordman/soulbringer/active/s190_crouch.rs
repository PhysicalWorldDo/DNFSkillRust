//! Rust migration of shared 0:190 Crouch (受身蹲伏) on the verified “down drill”
//! variant-1 path.
//!
//! The direct variant 1 path has no attack/object: down.ani 380 ms → sit.ani
//! with the row-0 limit, ending when elapsed ≥ static[0] and A is released,
//! then adding the rebound buff with duration row[1]. The linked Q-down
//! prerequisite of variant 0 is intentionally rejected here.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 190;
const DOWN_PATH: &str = "character/swordman/animation/down.ani";
const SIT_PATH: &str = "character/swordman/animation/sit.ani";

pub struct CrouchScript {
    level: u32,
    mp_cost: i64,
    cooldown_ms: i64,
    sit_limit_by_row: f64,
    sit_min_ms: f64,
    rebound_ms: f64,
    stage: u8,
    cast_id: Option<u32>,
    finished: bool,
}

impl CrouchScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if !(2..=5).contains(&branch) || !speed.is_finite() || speed <= 0.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let row = record
            .manifest
            .get("levelRows")?
            .as_array()?
            .get(level as usize - 1)?
            .as_array()?;
        let static_values = record.manifest.get("static")?.as_array()?;
        Some(Self {
            level,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            sit_limit_by_row: row.first()?.as_f64()?,
            sit_min_ms: static_values.first()?.as_f64()?,
            rebound_ms: row.get(1)?.as_f64()?,
            stage: 0,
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
            ..ArenaOptions::default()
        })
        .ok()?;
        arena.install_script(Box::new(script));
        Some(arena)
    }

    fn enter_stage(&mut self, arena: &mut ControlArena, cast_id: u32, stage: u8) -> bool {
        let cast_rate = (arena.actor.speed / 100.0).max(0.1);
        if stage == 0 {
            let raw = down_clip();
            arena.play_active(
                cast_id,
                SKILL_ID,
                "受身蹲伏",
                DOWN_PATH,
                0,
                None,
                cast_rate,
                &raw,
                380.0,
                true,
                Some(5.0),
            )
        } else {
            let raw = sit_clip();
            arena.play_active(
                cast_id,
                SKILL_ID,
                "受身蹲伏",
                SIT_PATH,
                0,
                None,
                cast_rate,
                &raw,
                self.sit_limit_by_row,
                true,
                Some(5.0),
            )
        }
    }
}

impl ControlScript for CrouchScript {
    fn start(&mut self, arena: &mut ControlArena, variant: u32) -> bool {
        if variant == 0 {
            return arena.reject("crouchDownOnly", "A");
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
        let cast_id = arena.begin_cast(SKILL_ID, "受身蹲伏", None, self.level, variant, cast_rate);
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
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        self.stage = 0;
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
        let elapsed = track.elapsed_ms;
        let limit = track.limit_ms;
        if self.stage == 0 {
            if elapsed >= limit {
                self.stage = 1;
                let Some(cast_id) = self.cast_id else {
                    return;
                };
                if !self.enter_stage(arena, cast_id, 1) {
                    self.finish(arena);
                }
            }
        } else if elapsed >= self.sit_min_ms && !arena.keys.contains("A") || elapsed >= limit {
            self.finish(arena);
        }
    }
}

impl CrouchScript {
    fn finish(&mut self, arena: &mut ControlArena) {
        if let Some(cast_id) = self.cast_id {
            let frame = arena.active.as_ref().map(|track| track.frame);
            arena.record_cast(
                "buff",
                cast_id,
                "受身蹲伏",
                frame,
                vec![
                    ("key", json!("rebound")),
                    ("duration", json!(self.rebound_ms)),
                ],
            );
        }
        self.finished = true;
        arena.finish_active("complete");
        self.cast_id = None;
    }
}


fn down_clip() -> Clip {
    // Raw down.ani timings [80,80,10000,10000,70,430] ms.
    let durations = [80.0, 80.0, 10_000.0, 10_000.0, 70.0, 430.0];
    let mut start = 0.0;
    let frames = durations
        .into_iter()
        .enumerate()
        .map(|(index, duration)| {
            let end = start + duration;
            let frame = ClipFrame {
                frame: index as i32,
                start_ms: start,
                end_ms: end,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            };
            start = end;
            frame
        })
        .collect();
    Clip::new(DOWN_PATH, frames, false).expect("down clip is monotone")
}

fn sit_clip() -> Clip {
    Clip::new(
        SIT_PATH,
        vec![ClipFrame {
            frame: 0,
            start_ms: 0.0,
            end_ms: 150.0,
            attack_boxes: Vec::new(),
            has_screen_events: false,
        }],
        false,
    )
    .expect("sit clip is monotone")
}
