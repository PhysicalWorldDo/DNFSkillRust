//! Rust migration of the verified 0:16 Ashen Fork variant-1 air-drill path.
//!
//! A single cast starts with jump.ani (limit 270, arc 42 → endZ 155), then
//! ashenfork.ani at track rate 1 / limit 240 / dx 64 / attack slot 9 with
//! pause override 0. Its exit spawns 20016 at +64 with scale row[2]/100=1.95;
//! the object is first updated one substep later and carries attack2.
//! Other branches, objective heights and external jump casting are not claimed.

use dnf_sim::control::{
    ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, Pose, TargetOption,
};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 16;
const JUMP_PATH: &str = "character/swordman/animation/jump.ani";
const ATTACK_PATH: &str = "character/swordman/animation/ashenfork.ani";
const ATTACK_TABLE: &str = "character/swordman/attackinfo/ashenfork.atk";
const OBJECT_PATH: &str = "passiveobject/character/swordman/animation/ashenforksub.ani";
const OBJECT_ATTACK: &str = "passiveobject/character/swordman/attackinfo/ashenforksub.atk";
const OBJECT_ID: u32 = 20016;

pub struct AshenForkScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    object_scale: f64,
    jump_high: f64,
    min_height: f64,
    stage: u8,
    cast_id: Option<u32>,
    finished: bool,
}

impl AshenForkScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if branch != 2 || !speed.is_finite() || speed <= 0.0 || level == 0 {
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
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            object_scale: row.get(2)?.as_f64()? / 100.0,
            jump_high: 155.0,
            min_height: static_values.first()?.as_f64()?,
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
}

impl ControlScript for AshenForkScript {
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
        let cast_rate = (arena.actor.speed / 100.0).max(0.1);
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "银光落刃",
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
        arena.voice(cast_id, "SM_JUMP", "voice");
        let jump = jump_clip();
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "银光落刃",
            JUMP_PATH,
            0,
            Some(self.action),
            cast_rate,
            &jump,
            270.0,
            false,
            Some(5.0),
        ) {
            return false;
        }
        arena.configure_motion(None, None, Some(42.0), Some(self.jump_high), false);
        self.stage = 0;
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
        let elapsed = track.elapsed_ms;
        let limit = track.limit_ms;
        if self.stage == 0 {
            if elapsed < limit {
                return;
            }
            self.stage = 1;
            let attack = attack_clip();
            let Some(cast_id) = self.cast_id else {
                return;
            };
            if !arena.play_active(
                cast_id,
                SKILL_ID,
                "银光落刃",
                ATTACK_PATH,
                453,
                Some(self.action),
                1.0,
                &attack,
                240.0,
                false,
                Some(5.0),
            ) {
                self.finished = true;
                arena.finish_active("complete");
                return;
            }
            arena.install_active_attack("attack1", 9, ATTACK_TABLE, 0.0, Some("R_KATANAA_HIT"));
            arena.configure_motion(Some(64.0), None, Some(0.0), None, false);
        } else if elapsed >= limit {
            self.finished = true;
            let spawn = self.jump_high >= self.min_height;
            if spawn {
                if let Some(cast_id) = self.cast_id {
                    let pos = arena.actor.pose();
                    let index = arena.spawn_object(
                        cast_id,
                        SKILL_ID,
                        OBJECT_ID,
                        OBJECT_PATH,
                        &object_clip(),
                        self.object_scale,
                        Pose {
                            x: pos.x,
                            y: pos.y,
                            z: pos.z,
                            dir: pos.dir,
                        },
                    );
                    arena.install_object_attack(
                        index,
                        "attack2",
                        OBJECT_ATTACK,
                        OBJECT_ATTACK,
                        0.0,
                        Some("R_SHOCKWAVE_HIT"),
                    );
                }
            }
            arena.finish_active("complete");
            self.cast_id = None;
        }
    }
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
    Clip::new(path, frames, false).expect("ashen fork clip is monotone")
}

fn jump_clip() -> Clip {
    make_clip(
        JUMP_PATH,
        &[100.0, 100.0, 80.0, 80.0, 80.0],
        &[vec![], vec![], vec![], vec![], vec![]],
    )
}

fn attack_clip() -> Clip {
    let b2 = [13.0, -13.0, -20.0, 88.0, 27.0, 176.0];
    let b3 = [15.0, -13.0, -8.0, 73.0, 27.0, 72.0];
    let b4 = [13.0, -13.0, -34.0, 45.0, 27.0, 94.0];
    make_clip(
        ATTACK_PATH,
        &[100.0, 50.0, 50.0, 40.0, 30.0, 30.0],
        &[vec![], vec![], vec![b2], vec![b3], vec![b4], vec![b4]],
    )
}

fn object_clip() -> Clip {
    let b0 = [-94.0, -33.0, -17.0, 188.0, 66.0, 35.0];
    let b2 = [-110.0, -37.0, -17.0, 220.0, 75.0, 35.0];
    let b3 = [-110.0, -40.0, -17.0, 220.0, 80.0, 40.0];
    make_clip(
        OBJECT_PATH,
        &[55.0; 6],
        &[vec![b0], vec![b0], vec![b2], vec![b3], vec![], vec![]],
    )
}
