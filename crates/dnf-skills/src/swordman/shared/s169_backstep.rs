//! Rust migration of the shared 0:169 Backstep controller
//! (`slayer/shared.mjs:192`).
//!
//! Legacy fields: one 358 ms phase using `moves.actor.back`, track rate 1,
//! `dx = -static[0]`, `arc = 50`, no damage, no target and `SM_BACKSTEP` at
//! time zero. This is intentionally scoped to the shared branches 2..=5.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 169;
const BACK_PATH: &str = "character/swordman/animation/attack3.ani";
const PHASE_MS: f64 = 358.0;
const ARC: f64 = 50.0;
const CONTACT_INTERVAL_MS: f64 = 5.0;

pub struct BackstepScript {
    branch: u32,
    level: u32,
    mp_cost: i64,
    distance: f64,
    cast_id: Option<u32>,
    finished: bool,
}

impl BackstepScript {
    pub fn for_branch(branch: u32, level: u32) -> Option<Self> {
        if !(2..=5).contains(&branch) || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let distance = record
            .manifest
            .get("static")?
            .as_array()?
            .first()?
            .as_f64()?;
        let mp_cost = lerp_pair(&record.cost, level, record.maximum)?;
        Some(Self {
            branch,
            level,
            mp_cost,
            distance,
            cast_id: None,
            finished: false,
        })
    }

    pub fn create_arena(branch: u32, level: u32, speed: f64) -> Option<ControlArena> {
        let script = Self::for_branch(branch, level)?;
        let mut arena = ControlArena::new(ArenaOptions {
            level,
            speed,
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

impl ControlScript for BackstepScript {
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
        let cast_id = arena.begin_cast(SKILL_ID, "后跳", None, self.level, variant, cast_rate);
        arena.actor.mp -= self.mp_cost;
        arena.timers.insert(SKILL_ID, arena.now_ms);
        arena.record_cast(
            "cost",
            cast_id,
            "idle",
            None,
            vec![
                ("mp", json!(self.mp_cost)),
                ("cubes", json!(0)),
                ("cooldown", json!(0)),
                ("weapon", json!("katana")),
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        let raw = backstep_clip();
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "后跳",
            BACK_PATH,
            0,
            None,
            1.0,
            &raw,
            PHASE_MS,
            false,
            Some(CONTACT_INTERVAL_MS),
        ) {
            return false;
        }
        arena.configure_motion(Some(-self.distance), None, Some(ARC), None, false);
        arena.voice(cast_id, "SM_BACKSTEP", "voice");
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


/// `moves.actor.back` in the legacy moves table: eight 50 ms frames followed
/// by a 150 ms terminal frame. The track explicitly overrides its rate to 1.
fn backstep_clip() -> Clip {
    let mut frames = Vec::with_capacity(9);
    for index in 0..8 {
        frames.push(ClipFrame {
            frame: index,
            start_ms: f64::from(index) * 50.0,
            end_ms: f64::from(index + 1) * 50.0,
            attack_boxes: Vec::new(),
            has_screen_events: false,
        });
    }
    frames.push(ClipFrame {
        frame: 8,
        start_ms: 400.0,
        end_ms: 550.0,
        attack_boxes: Vec::new(),
        has_screen_events: false,
    });
    Clip::new(BACK_PATH, frames, false).expect("backstep clip is monotone")
}
