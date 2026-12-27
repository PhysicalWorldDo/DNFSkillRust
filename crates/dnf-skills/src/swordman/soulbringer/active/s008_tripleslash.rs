//! Rust migration of the 0:8 Triple Slash controller from `slayer/shared.mjs`.
//!
//! The migrated path covers the five-stage normal sequence: first stage
//! `tripleslash1.ani`, attack1 on slots 2..5, then attack2 on slot 6. Stage
//! continuation follows the legacy `tryMore` rule:
//!
//! - `variant != 0` auto-continues all remaining stages;
//! - holding A continues without consuming queued A presses;
//! - otherwise each extra A press during the active action continues one cut.
//!
//! The short-sword follow-up (`attack2` coefficient), real damage inputs,
//! weapon sound variants, passives and rendering remain later migration work.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 8;
const HIT_PAUSE_MS: f64 = 70.0;

struct StageDef {
    path: &'static str,
    /// `q.motion + 20` from legacy `combat.play`.
    motion_slot: u32,
    attack_key: &'static str,
    attack_slot: u32,
    attack_path: &'static str,
    voice: Option<&'static str>,
    effect: Option<&'static str>,
}

const STAGES: [StageDef; 5] = [
    StageDef {
        path: "character/swordman/animation/tripleslash1.ani",
        motion_slot: 23,
        attack_key: "attack1",
        attack_slot: 2,
        attack_path: "character/swordman/attackinfo/tripleslash1.atk",
        voice: Some("SM_TRIPLE1"),
        effect: Some("TSLASH_01"),
    },
    StageDef {
        path: "character/swordman/animation/tripleslash2.ani",
        motion_slot: 24,
        attack_key: "attack1",
        attack_slot: 3,
        attack_path: "character/swordman/attackinfo/tripleslash2.atk",
        voice: Some("SM_TRIPLE2"),
        effect: Some("TSLASH_02"),
    },
    StageDef {
        path: "character/swordman/animation/tripleslash3.ani",
        motion_slot: 25,
        attack_key: "attack1",
        attack_slot: 4,
        attack_path: "character/swordman/attackinfo/tripleslash3.atk",
        voice: Some("SM_TRIPLE3"),
        effect: Some("TSLASH_03"),
    },
    StageDef {
        path: "character/swordman/animation/tripleslash4.ani",
        motion_slot: 26,
        attack_key: "attack1",
        attack_slot: 5,
        attack_path: "character/swordman/attackinfo/tripleslash4.atk",
        voice: None,
        effect: None,
    },
    StageDef {
        path: "character/swordman/animation/tripleslash5.ani",
        motion_slot: 27,
        attack_key: "attack2",
        attack_slot: 6,
        attack_path: "character/swordman/attackinfo/tripleslash5.atk",
        voice: None,
        effect: None,
    },
];

pub struct TripleSlashScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    speed: f64,
    accel: f64,
    variant: u32,
    stage_index: usize,
    extra: u32,
    cast_id: Option<u32>,
    finished: bool,
}

impl TripleSlashScript {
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
        Some(Self {
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            speed: static_values.first()?.as_f64()?,
            accel: static_values.get(1)?.as_f64()?,
            variant: 0,
            stage_index: 0,
            extra: 0,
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

    fn enter_stage(&mut self, arena: &mut ControlArena, cast_id: u32, index: usize) -> bool {
        let stage = &STAGES[index];
        let raw = triple_clip(index);
        let cast_rate = (arena.actor.speed / 100.0).max(0.1);
        let limit = raw
            .at_rate(cast_rate)
            .map_or(390.0, |clip| clip.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "三段斩",
            stage.path,
            stage.motion_slot,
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
            stage.attack_key,
            stage.attack_slot,
            stage.attack_path,
            HIT_PAUSE_MS,
            Some("R_SQUARESWDC_HIT"),
        );
        arena.configure_slide(self.speed, self.accel, f64::INFINITY);
        if let Some(voice) = stage.voice {
            arena.voice(cast_id, voice, "voice");
        }
        if let Some(effect) = stage.effect {
            arena.voice(cast_id, effect, "skill");
        }
        true
    }

    fn more_requested(&mut self, arena: &ControlArena) -> bool {
        if self.variant != 0 || arena.keys.contains("A") {
            true
        } else if self.extra > 0 {
            self.extra -= 1;
            true
        } else {
            false
        }
    }
}

impl ControlScript for TripleSlashScript {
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
            "三段斩",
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
        self.extra = 0;
        self.cast_id = Some(cast_id);
        self.finished = false;
        if !self.enter_stage(arena, cast_id, 0) {
            return false;
        }
        true
    }

    fn on_input(&mut self, arena: &mut ControlArena, key: &str, down: bool) -> Option<bool> {
        if key == "A" && down && arena.active.is_some() && !self.finished {
            self.extra = self.extra.saturating_add(1);
            return Some(true);
        }
        None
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
        if self.more_requested(arena) && self.stage_index + 1 < STAGES.len() {
            self.stage_index += 1;
            let Some(cast_id) = self.cast_id else {
                return;
            };
            if !self.enter_stage(arena, cast_id, self.stage_index) {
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


fn triple_clip(stage_index: usize) -> Clip {
    // [stage][frame] => attack boxes from legacy tripleslash<stage>.ani.
    let stage_boxes: [Vec<Vec<[f32; 6]>>; 5] = [
        vec![
            vec![],
            vec![[-90.0, -21.0, 36.0, 225.0, 42.0, 82.0]],
            vec![[-70.0, -21.0, 24.0, 207.0, 42.0, 94.0]],
            vec![[-70.0, -21.0, 24.0, 207.0, 42.0, 94.0]],
            vec![],
        ],
        vec![
            vec![],
            vec![[-80.0, -21.0, -6.0, 212.0, 42.0, 164.0]],
            vec![[-90.0, -21.0, -28.0, 219.0, 42.0, 166.0]],
            vec![[-90.0, -21.0, -28.0, 219.0, 42.0, 166.0]],
            vec![],
        ],
        vec![
            vec![],
            vec![[-78.0, -21.0, 9.0, 220.0, 42.0, 145.0]],
            vec![[4.0, -21.0, -18.0, 139.0, 42.0, 165.0]],
            vec![[4.0, -21.0, -18.0, 139.0, 42.0, 165.0]],
            vec![],
        ],
        vec![
            vec![],
            vec![[-93.0, -21.0, 46.0, 233.0, 42.0, 59.0]],
            vec![[-98.0, -21.0, 24.0, 238.0, 42.0, 64.0]],
            vec![[-98.0, -21.0, 24.0, 238.0, 42.0, 64.0]],
            vec![],
        ],
        vec![
            vec![],
            vec![[-52.0, -21.0, -5.0, 177.0, 42.0, 182.0]],
            vec![[-62.0, -21.0, 17.0, 176.0, 42.0, 177.0]],
            vec![[-62.0, -21.0, 17.0, 176.0, 42.0, 177.0]],
            vec![],
        ],
    ];
    let frames = stage_boxes[stage_index]
        .iter()
        .enumerate()
        .map(|(index, boxes)| ClipFrame {
            frame: index as i32,
            start_ms: if index < 4 {
                f64::from(index as u32) * 70.0
            } else {
                280.0
            },
            end_ms: if index < 4 {
                f64::from(index as u32 + 1) * 70.0
            } else {
                580.0
            },
            attack_boxes: boxes.clone(),
            has_screen_events: false,
        })
        .collect();
    Clip::new(STAGES[stage_index].path, frames, false).expect("triple slash clip is monotone")
}
