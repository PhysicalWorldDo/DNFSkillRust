//! Rust migration of the shared 0:1 Guard controller (`slayer/shared.mjs:47`).
//!
//! This is the full ordinary/onslaught control path exercised by the old
//! branch-2 cases: hold A to guard, release to finish, block an incoming event
//! (paying the deferred 3 MP), or auto-incoming after 95 ms in variant 1.
//! Weapon-mastery reflect, behind attacks through linked inputs and passive
//! modifiers are not implemented yet and are deliberately not claimed.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 1;
const GUARD_PATH: &str = "character/swordman/animation/guard.ani";
const GUARD_SLOT: u32 = 20;
const GUARD_RAW_DURATION_MS: f64 = 20_000.0;
const GUARD_CONTACT_INTERVAL_MS: f64 = 5.0;
const ONSLAUGHT_TRIGGER_MS: f64 = 95.0;

pub struct GuardScript {
    branch: u32,
    level: u32,
    variant: u32,
    action: i32,
    rate: f64,
    guard_fraction: f64,
    mp_cost: i64,
    cooldown_ms: i64,
    cast_id: Option<u32>,
    deferred_mp: i64,
    blocked: bool,
}

impl GuardScript {
    /// Build the shared Guard controller from the embedded 0:1 manifest and
    /// the old branch profile's speed. Only branches sharing `slayer/shared`
    /// (job 0, branches 2..=5) have this implementation.
    pub fn for_branch(branch: u32, level: u32, variant: u32, speed: f64) -> Option<Self> {
        if !(2..=5).contains(&branch) || !speed.is_finite() || speed <= 0.0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level == 0 || level > record.maximum {
            return None;
        }
        let row = record
            .manifest
            .get("levelRows")?
            .as_array()?
            .get(level as usize - 1)?
            .as_array()?;
        let guard_fraction = row.first()?.as_f64()? / 1000.0;
        let mp_cost = lerp_pair(&record.cost, level, record.maximum)?;
        let cooldown_ms = lerp_pair(&record.cooldown, level, record.maximum)?;
        let action = record.action?;
        Some(Self {
            branch,
            level,
            variant,
            action,
            rate: (speed / 100.0).max(0.1),
            guard_fraction,
            mp_cost,
            cooldown_ms,
            cast_id: None,
            deferred_mp: 0,
            blocked: false,
        })
    }

    pub fn create_arena(branch: u32, level: u32, variant: u32, speed: f64) -> Option<ControlArena> {
        let script = Self::for_branch(branch, level, variant, speed)?;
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

    pub fn branch(&self) -> u32 {
        self.branch
    }

    fn guard_fraction(&self) -> f64 {
        self.guard_fraction
    }

    fn receive_hit(&mut self, arena: &mut ControlArena, amount: i64, behind: bool) {
        let Some(cast_id) = self.cast_id else {
            return;
        };
        let phase = arena.active_phase().unwrap_or("idle").to_owned();
        let guarded = !behind
            && arena
                .active
                .as_ref()
                .is_some_and(|track| track.cast_id == cast_id);
        let accepted = if guarded {
            (amount as f64 * (1.0 - self.guard_fraction())).trunc() as i64
        } else {
            amount
        };
        if guarded && self.deferred_mp > 0 {
            let mp = self.deferred_mp;
            arena.actor.mp -= mp;
            self.deferred_mp = 0;
            arena.record_cast(
                "payment",
                cast_id,
                &phase,
                None,
                vec![("mp", json!(mp)), ("remainingMP", json!(arena.actor.mp))],
            );
        }
        if guarded {
            arena.voice(cast_id, "SWD_GUARDED", "contact");
        }
        arena.actor.hp = (arena.actor.hp - accepted).max(0);
        arena.actor.state = if arena.actor.hp > 0 {
            if arena.active.is_some() {
                phase.clone()
            } else {
                "stand".to_owned()
            }
        } else {
            "dead".to_owned()
        };
        arena.record_cast(
            "incoming",
            cast_id,
            &phase,
            None,
            vec![
                ("amount", json!(amount)),
                ("accepted", json!(accepted)),
                ("hp", json!(arena.actor.hp)),
            ],
        );
        if arena.actor.hp == 0 {
            arena.finish_active("dead");
            self.cast_id = None;
        }
    }

    fn finish_guard(&mut self, arena: &mut ControlArena) {
        if let Some(cast_id) = self.cast_id {
            arena.voice(cast_id, "SWD_GUARD_END", "skill");
        }
        arena.finish_active("complete");
        self.cast_id = None;
        self.deferred_mp = 0;
    }
}

impl ControlScript for GuardScript {
    fn start(&mut self, arena: &mut ControlArena, variant: u32) -> bool {
        self.variant = variant;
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

        let cast_id = arena.begin_cast(
            SKILL_ID,
            "格挡",
            Some(self.action),
            self.level,
            self.variant,
            self.rate,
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
                ("mp", json!(0)),
                ("cubes", json!(0)),
                ("cooldown", json!(self.cooldown_ms)),
                ("weapon", json!("katana")),
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        let raw = guard_clip();
        let limit = raw
            .at_rate(self.rate)
            .map_or(GUARD_RAW_DURATION_MS, |clip| clip.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "格挡",
            GUARD_PATH,
            GUARD_SLOT,
            Some(self.action),
            self.rate,
            &raw,
            limit,
            true,
            Some(GUARD_CONTACT_INTERVAL_MS),
        ) {
            return false;
        }
        arena.voice(cast_id, "SM_GUARD", "voice");
        arena.voice(cast_id, "SWD_GUARD", "skill");
        self.cast_id = Some(cast_id);
        self.deferred_mp = self.mp_cost;
        self.blocked = false;
        true
    }

    fn on_input(&mut self, arena: &mut ControlArena, key: &str, down: bool) -> Option<bool> {
        if key != "shift" || !down {
            return None;
        }
        if arena.active.is_none() {
            return None;
        }
        let behind = arena.keys.contains("down");
        self.receive_hit(arena, 500, behind);
        Some(true)
    }

    fn on_step(&mut self, arena: &mut ControlArena, advanced: bool) {
        if !advanced {
            return;
        }
        let Some(track) = arena.active.as_ref() else {
            return;
        };
        let elapsed = track.elapsed_ms;
        if self.variant != 0 && !self.blocked && elapsed > ONSLAUGHT_TRIGGER_MS {
            self.blocked = true;
            self.receive_hit(arena, 500, false);
        }
        let Some(track) = arena.active.as_ref() else {
            return;
        };
        let elapsed = track.elapsed_ms;
        let limit = track.limit_ms;
        let release_threshold = if self.variant != 0 { 350.0 } else { 90.0 };
        let released = !arena.keys.contains("A") && elapsed >= release_threshold;
        let expired = limit > 0.0 && elapsed >= limit;
        if released || expired {
            self.finish_guard(arena);
        }
    }
}


/// The raw 0:1 actor clip timing from the legacy moves table. The source ANI
/// has two 10,000 ms frames; rate scaling and frame lookup stay in `Clip`.
fn guard_clip() -> Clip {
    Clip::new(
        GUARD_PATH,
        vec![
            ClipFrame {
                frame: 0,
                start_ms: 0.0,
                end_ms: 10_000.0,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            },
            ClipFrame {
                frame: 1,
                start_ms: 10_000.0,
                end_ms: GUARD_RAW_DURATION_MS,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            },
        ],
        false,
    )
    .expect("guard clip has two monotone frames")
}
