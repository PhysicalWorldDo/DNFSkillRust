//! Rust migration of the shared 0:46 Uppercut controller (`slayer/shared.mjs`).
//!
//! The first attacking Rust controller uses the old branch-2 normal path:
//! ghoststepupper motion, attack1 on slot 10, upperslash.atk boxes, a 70 ms
//! hit pause from the katana table, `slideBy(static[0], static[1])`, and the
//! normalized one-point write used by the legacy training lab. Real damage
//! coefficients, passives, weapon sounds and the short-sword follow-up are
//! intentionally left for later slices.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 46;
const UPPERCUT_PATH: &str = "character/swordman/animation/ghoststepupper.ani";
const UPPERCUT_ATTACK_PATH: &str = "character/swordman/attackinfo/upperslash.atk";
const UPPERCUT_ACTION_SLOT: u32 = 10;
const UPPERCUT_MOTION_SLOT: u32 = 452;
const HIT_PAUSE_MS: f64 = 70.0;

pub struct UppercutScript {
    branch: u32,
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    speed: f64,
    accel: f64,
    cast_id: Option<u32>,
    finished: bool,
}

impl UppercutScript {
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
        let speed_value = static_values.first()?.as_f64()?;
        let accel = static_values.get(1)?.as_f64()?;
        Some(Self {
            branch,
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            speed: speed_value,
            accel,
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

    pub fn branch(&self) -> u32 {
        self.branch
    }
}

impl ControlScript for UppercutScript {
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
            "上挑",
            Some(self.action),
            self.level,
            variant,
            cast_rate,
        );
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
        arena.actor.mp -= self.mp_cost;
        let raw = uppercut_clip();
        let limit = raw
            .at_rate(cast_rate)
            .map_or(365.0, |clock| clock.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "上挑",
            UPPERCUT_PATH,
            UPPERCUT_MOTION_SLOT,
            Some(self.action),
            cast_rate,
            &raw,
            limit,
            true,
            Some(5.0),
        ) {
            return false;
        }
        arena.install_active_attack(
            "attack1",
            UPPERCUT_ACTION_SLOT,
            UPPERCUT_ATTACK_PATH,
            HIT_PAUSE_MS,
            Some("R_SLESSSWDA_HIT"),
        );
        arena.configure_slide(self.speed, self.accel, f64::INFINITY);
        arena.voice(cast_id, "SM_UPPER_SLASH", "voice");
        arena.voice(cast_id, "UPPER_SLASH_01", "skill");
        self.cast_id = Some(cast_id);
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
        if track.elapsed_ms >= track.limit_ms {
            self.finished = true;
            arena.finish_active("complete");
            self.cast_id = None;
        }
    }
}


/// Raw legacy ghoststepupper clip: eight 50 ms frames and a 150 ms terminal
/// frame. Attack boxes belong to source frames 2 and 3; scaling keeps them
/// attached to their original frame.
fn uppercut_clip() -> Clip {
    let mut frames = Vec::with_capacity(9);
    for index in 0..9 {
        let attack_boxes = match index {
            2 => vec![
                [-32.0, -13.0, 0.0, 179.0, 26.0, 94.0],
                [-32.0, -10.0, 0.0, 179.0, 23.0, 94.0],
            ],
            3 => vec![
                [35.0, -13.0, 1.0, 137.0, 26.0, 138.0],
                [15.0, -10.0, 1.0, 156.0, 23.0, 138.0],
            ],
            _ => Vec::new(),
        };
        frames.push(ClipFrame {
            frame: index,
            start_ms: if index < 8 {
                f64::from(index) * 50.0
            } else {
                400.0
            },
            end_ms: if index < 8 {
                f64::from(index + 1) * 50.0
            } else {
                550.0
            },
            attack_boxes,
            has_screen_events: false,
        });
    }
    Clip::new(UPPERCUT_PATH, frames, false).expect("uppercut clip is monotone")
}
