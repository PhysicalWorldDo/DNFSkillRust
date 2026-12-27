//! Rust migration of 0:17 Sky Combo for the verified branch-2 variant-1 path.
//!
//! Variant 1 starts on the ground but builds the jump into the same cast:
//! jump.ani (ms 220, arc 30 → endZ 105) → airAttack jumpattack.ani (ms 150,
//! arc 10 → 80) → motion 24 (dx 18, arc 5 → 45) → motion 25 (dx 18, arc 5 →
//! 0). Each attacking stage installs the same jumpattack.atk table (string
//! slot) with 70 ms pause and fresh seen epoch. Other branches and variant 0
//! external-air casting are not claimed.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 17;
const JUMP_PATH: &str = "character/swordman/animation/jump.ani";
const AIR_ATTACK_PATH: &str = "character/swordman/animation/jumpattack.ani";
const MULTI_ONE_PATH: &str = "character/swordman/animation/jumpattackmultislash1.ani";
const MULTI_TWO_PATH: &str = "character/swordman/animation/jumpattackmultislash2.ani";
const AIR_ATTACK_TABLE: &str = "character/swordman/attackinfo/jumpattack.atk";

pub struct AirComboScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    stage: u8,
    cast_id: Option<u32>,
    finished: bool,
}

impl AirComboScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if branch != 2 || !speed.is_finite() || speed <= 0.0 || level == 0 {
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
            stage: 0,
            cast_id: None,
            finished: false,
        })
    }

    pub fn create_arena(level: u32, variant: u32, speed: f64) -> Option<ControlArena> {
        let script = Self::for_branch(2, level, speed)?;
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

    fn enter_stage(&mut self, arena: &mut ControlArena, cast_id: u32, stage: u8) -> bool {
        let rate = (arena.actor.speed / 100.0).max(0.1);
        let (path, slot, clip, limit, dx, arc, end_z, attack): (
            &str,
            u32,
            Clip,
            f64,
            Option<f64>,
            Option<f64>,
            Option<f64>,
            bool,
        ) = match stage {
            0 => (
                JUMP_PATH,
                0,
                jump_clip(),
                220.0,
                None,
                Some(30.0),
                Some(105.0),
                false,
            ),
            1 => (
                AIR_ATTACK_PATH,
                0,
                air_attack_clip(),
                150.0,
                None,
                Some(10.0),
                Some(80.0),
                true,
            ),
            2 => (
                MULTI_ONE_PATH,
                44,
                multi_one_clip(),
                scaled_length(&multi_one_clip(), rate),
                Some(18.0),
                Some(5.0),
                Some(45.0),
                true,
            ),
            _ => (
                MULTI_TWO_PATH,
                45,
                multi_two_clip(),
                scaled_length(&multi_two_clip(), rate),
                Some(18.0),
                Some(5.0),
                Some(0.0),
                true,
            ),
        };
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "空中连斩",
            path,
            slot,
            Some(self.action),
            rate,
            &clip,
            limit,
            false,
            Some(5.0),
        ) {
            return false;
        }
        if attack {
            arena.install_active_attack_value(
                "attack1",
                json!(AIR_ATTACK_TABLE),
                AIR_ATTACK_TABLE,
                70.0,
                Some("R_KATANAA_HIT"),
            );
        }
        arena.configure_motion(dx, None, arc, end_z, false);
        self.stage = stage;
        true
    }
}

impl ControlScript for AirComboScript {
    fn start(&mut self, arena: &mut ControlArena, variant: u32) -> bool {
        if variant == 0 {
            return arena.reject("midairOnly", "A");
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
        let rate = (arena.actor.speed / 100.0).max(0.1);
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "空中连斩",
            Some(self.action),
            self.level,
            variant,
            rate,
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
        arena.voice(cast_id, "SM_JUMP", "voice");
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
        if track.elapsed_ms < track.limit_ms {
            return;
        }
        if self.stage < 3 {
            let next = self.stage + 1;
            let Some(cast_id) = self.cast_id else {
                return;
            };
            if !self.enter_stage(arena, cast_id, next) {
                self.finished = true;
                arena.finish_active("complete");
                self.cast_id = None;
            }
        } else {
            self.finished = true;
            arena.finish_active("complete");
            self.cast_id = None;
        }
    }
}


fn scaled_length(clip: &Clip, rate: f64) -> f64 {
    clip.at_rate(rate)
        .map_or(245.0, |scaled| scaled.duration_ms)
}

fn make_clip(path: &str, durations: &[f64], boxes: &[Vec<[f32; 6]>]) -> Clip {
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
    Clip::new(path, frames, false).expect("air combo clip is monotone")
}

fn jump_clip() -> Clip {
    make_clip(
        JUMP_PATH,
        &[100.0, 100.0, 80.0, 80.0, 80.0],
        &[vec![], vec![], vec![], vec![], vec![]],
    )
}

fn air_attack_clip() -> Clip {
    make_clip(
        AIR_ATTACK_PATH,
        &[100.0, 50.0, 50.0, 40.0, 30.0, 30.0],
        &[
            vec![],
            vec![],
            vec![[13.0, -13.0, -20.0, 88.0, 27.0, 176.0]],
            vec![[15.0, -13.0, -8.0, 73.0, 27.0, 72.0]],
            vec![[13.0, -13.0, -34.0, 45.0, 27.0, 94.0]],
            vec![[13.0, -13.0, -34.0, 45.0, 27.0, 94.0]],
        ],
    )
}

fn multi_one_clip() -> Clip {
    let b = [-22.0, -20.0, 7.0, 163.0, 40.0, 111.0];
    let c = [-72.0, -20.0, 7.0, 213.0, 40.0, 111.0];
    make_clip(
        MULTI_ONE_PATH,
        &[50.0, 80.0, 80.0, 80.0, 80.0],
        &[vec![], vec![b], vec![b], vec![c], vec![]],
    )
}

fn multi_two_clip() -> Clip {
    let b = [-93.0, -20.0, 12.0, 205.0, 40.0, 160.0];
    let c = [-53.0, -20.0, 12.0, 165.0, 40.0, 160.0];
    make_clip(
        MULTI_TWO_PATH,
        &[50.0, 80.0, 80.0, 80.0, 80.0],
        &[vec![], vec![], vec![b], vec![c], vec![c]],
    )
}
