//! Rust migration of the branch-2 0:77 Moonlight Slash “demonic crown” path.
//!
//! The branch-2 golden uses the neo sequence: firstslash_body.ani →
//! secondslash_body.ani, attack slots 184/185 with `scale=1.35`, stage-0
//! slideBy(static[5],static[6]) and the `createExpDummyObject` frame-7 spawn
//! of 109054640 (moonexplosion_00.ani, scale 1.35, rate 1.48). Other
//! branches/sequence variants, passives and real damage are not claimed.

use dnf_sim::control::{
    ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, Pose, TargetOption,
};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 77;
const FIRST_PATH: &str =
    "character/swordman/animation/moonlightslashdemoniccrownfirstslash_body.ani";
const SECOND_PATH: &str =
    "character/swordman/animation/moonlightslashdemoniccrownsecondslash_body.ani";
const FIRST_ATTACK: &str = "character/swordman/attackinfo/moonlightslashdemoniccrownattack1.atk";
const SECOND_ATTACK: &str = "character/swordman/attackinfo/moonlightslashdemoniccrownattack2.atk";
const OBJECT_PATH: &str =
    "passiveobject/character/swordman/animation/moonlightslash/moonexplosion_00.ani";
const OBJECT_ATTACK: &str =
    "passiveobject/character/swordman/attackinfo/moonlightslashdemoniccrownexp.atk";
const OBJECT_ID: u32 = 109_054_640;
const BOX_SCALE: f32 = 1.35;

pub struct MoonlightSlashScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    stage_index: usize,
    sent_object: bool,
    cast_id: Option<u32>,
    finished: bool,
}

impl MoonlightSlashScript {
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
            stage_index: 0,
            sent_object: false,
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

    fn cast_rate(arena: &ControlArena) -> f64 {
        // profile[2].cast = 148, profile[2].speed = 148.5.
        ((arena.actor.speed + 148.0 - 148.5) / 100.0).max(0.1)
    }

    fn enter_stage(&mut self, arena: &mut ControlArena, cast_id: u32, index: usize) -> bool {
        let (path, raw, slot, attack_key, attack_path, attack_slot) = if index == 0 {
            (
                FIRST_PATH,
                first_clip(),
                315,
                "awakeattack1",
                FIRST_ATTACK,
                184,
            )
        } else {
            (
                SECOND_PATH,
                second_clip(),
                316,
                "awakeattack2",
                SECOND_ATTACK,
                185,
            )
        };
        let rate = Self::cast_rate(arena);
        let limit = raw.at_rate(rate).map_or(255.0, |clip| clip.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "月光斩",
            path,
            slot,
            Some(self.action),
            rate,
            &raw,
            limit,
            false,
            Some(5.0),
        ) {
            return false;
        }
        arena.install_active_attack(
            attack_key,
            attack_slot,
            attack_path,
            70.0,
            Some("R_DARK_SWORD_HIT"),
        );
        if index == 0 {
            arena.configure_slide(100.0, -500.0, f64::INFINITY);
        }
        true
    }

    fn spawn_object(&self, arena: &mut ControlArena) {
        let Some(cast_id) = self.cast_id else {
            return;
        };
        let pos = arena.actor.pose();
        let rate = Self::cast_rate(arena);
        let raw = object_clip();
        let Some(clock) = raw.at_rate(rate) else {
            return;
        };
        let index = arena.spawn_object(
            cast_id,
            SKILL_ID,
            OBJECT_ID,
            OBJECT_PATH,
            &clock,
            1.35,
            Pose {
                y: pos.y - 1.0,
                ..pos
            },
        );
        arena.install_object_attack(
            index,
            "awakeattack3",
            OBJECT_ATTACK,
            OBJECT_ATTACK,
            0.0,
            Some("R_LIGHTSHOT_HIT"),
        );
    }
}

impl ControlScript for MoonlightSlashScript {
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
        let rate = Self::cast_rate(arena);
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "月光斩",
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
                ("group", json!(3)),
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        arena.voice(cast_id, "MOONLIGHT_SLASHFULL_START", "skill");
        self.stage_index = 0;
        self.sent_object = false;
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
        let frame = track.frame;
        if self.stage_index == 1 && !self.sent_object && frame >= 7 {
            self.sent_object = true;
            self.spawn_object(arena);
        }
        if elapsed < limit {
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


fn build(path: &str, durations: &[f64], boxes: &[Vec<[f32; 6]>], box_scale: f32) -> Clip {
    let mut start = 0.0;
    let mut frames = Vec::with_capacity(durations.len());
    for (index, duration) in durations.iter().copied().enumerate() {
        let end = start + duration;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes: boxes
                .get(index)
                .into_iter()
                .flatten()
                .map(|box6| {
                    if box_scale == 1.0 {
                        *box6
                    } else {
                        let mut value = *box6;
                        for component in &mut value {
                            *component = (*component as f64 * f64::from(box_scale)) as f32;
                        }
                        value
                    }
                })
                .collect(),
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(path, frames, false).expect("moonlight clip is monotone")
}

fn first_clip() -> Clip {
    let hit = [-97.0, -15.0, -36.0, 269.0, 30.0, 275.0];
    let boxes = vec![
        vec![],
        vec![hit],
        vec![hit],
        vec![hit],
        vec![hit],
        vec![hit],
        vec![hit],
    ];
    build(
        FIRST_PATH,
        &[80.0, 80.0, 80.0, 80.0, 20.0, 20.0, 20.0],
        &boxes,
        BOX_SCALE,
    )
}

fn second_clip() -> Clip {
    let hit = [-125.0, -15.0, -50.0, 319.0, 30.0, 309.0];
    let boxes = vec![vec![hit]; 8];
    build(
        SECOND_PATH,
        &[60.0, 20.0, 80.0, 80.0, 80.0, 50.0, 20.0, 20.0],
        &boxes,
        BOX_SCALE,
    )
}

fn object_clip() -> Clip {
    let hit = [-151.0, -30.0, -53.0, 371.0, 60.0, 332.0];
    let hit_lower = [-151.0, -30.0, -56.0, 371.0, 60.0, 332.0];
    let mut boxes = vec![Vec::new(); 25];
    for (index, slot) in boxes.iter_mut().enumerate() {
        if (6..=14).contains(&index) {
            *slot = vec![if index == 8 { hit_lower } else { hit }];
        }
    }
    build(
        OBJECT_PATH,
        &[
            80.0, 80.0, 80.0, 80.0, 90.0, 90.0, 60.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0,
            40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 40.0, 80.0,
        ],
        &boxes,
        1.0,
    )
}
