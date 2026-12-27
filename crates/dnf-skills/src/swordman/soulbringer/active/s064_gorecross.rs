//! Rust migration of shared 0:64 Gore Cross, branch-2 normal path.
//!
//! Legacy golden has two actor stages (gorecross1.ani slot 22, gorecross2.ani
//! slot 23), attack/attack keys and the frame-4 “create cross” event spawning
//! object 20028 at relative (+85,z82), scale 1.56, first updated at
//! `nextWorldUpdate`. Blood vigor drain and the awakened finish branch need
//! learned/coefficient state and are intentionally not claimed here.

use dnf_sim::control::{
    ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, Pose, TargetOption,
};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 64;
const FIRST_PATH: &str = "character/swordman/animation/gorecross1.ani";
const SECOND_PATH: &str = "character/swordman/animation/gorecross2.ani";
const FIRST_ATTACK: &str = "character/swordman/attackinfo/gorecross1.atk";
const SECOND_ATTACK: &str = "character/swordman/attackinfo/gorecross2.atk";
const OBJECT_PATH: &str = "passiveobject/character/swordman/animation/gorecrossend_00.ani";
const OBJECT_ATTACK: &str = "passiveobject/character/swordman/attackinfo/gorecross.atk";
const OBJECT_ID: u32 = 20028;

pub struct GoreCrossScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    stage_index: usize,
    sent_object: bool,
    cast_id: Option<u32>,
    finished: bool,
}

impl GoreCrossScript {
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
            stage_index: 0,
            sent_object: false,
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
        let (path, clip, slot, attack_slot, attack_path) = if stage == 0 {
            (FIRST_PATH, first_clip(), 311, 22, FIRST_ATTACK)
        } else {
            (SECOND_PATH, second_clip(), 312, 23, SECOND_ATTACK)
        };
        let cast_rate = (arena.actor.speed / 100.0).max(0.1);
        let limit = clip
            .at_rate(cast_rate)
            .map_or(if stage == 0 { 198.0 } else { 287.0 }, |clock| {
                clock.duration_ms
            });
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "十字斩",
            path,
            slot,
            Some(self.action),
            cast_rate,
            &clip,
            limit,
            false,
            Some(5.0),
        ) {
            return false;
        }
        arena.install_active_attack(
            "attack",
            attack_slot,
            attack_path,
            70.0,
            Some("R_CHA_BLOOD_HIT"),
        );
        true
    }

    fn spawn_object(&mut self, arena: &mut ControlArena) {
        let Some(cast_id) = self.cast_id else {
            return;
        };
        let pos = arena.actor.pose();
        let index = arena.spawn_object(
            cast_id,
            SKILL_ID,
            OBJECT_ID,
            OBJECT_PATH,
            &object_clip(),
            1.56,
            Pose {
                x: pos.x + f64::from(pos.dir) * 85.0,
                y: pos.y,
                z: 82.0,
                dir: pos.dir,
            },
        );
        arena.objects[index].ready_at_ms = arena.next_world_update_ms - 1e-7;
        arena.install_object_attack(
            index,
            "finish",
            OBJECT_ATTACK,
            OBJECT_ATTACK,
            60.0,
            Some("R_GORECROSS_HIT"),
        );
    }
}

impl ControlScript for GoreCrossScript {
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
            "十字斩",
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
                ("group", json!(2)),
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        arena.voice(cast_id, "GORE_CROSS_01", "frame");
        arena.voice(cast_id, "SM_GORECROSS", "frame");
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
        if self.stage_index == 1 && !self.sent_object && frame >= 4 {
            self.sent_object = true;
            self.voice_second_stage(arena);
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

impl GoreCrossScript {
    fn voice_second_stage(&mut self, arena: &mut ControlArena) {
        if let Some(cast_id) = self.cast_id {
            arena.voice(cast_id, "GORE_CROSS_02", "frame");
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
    Clip::new(path, frames, false).expect("gore cross clip is monotone")
}

fn first_clip() -> Clip {
    let boxes = vec![
        vec![],
        vec![],
        vec![[16.0, -20.0, 41.0, 131.0, 35.0, 45.0]],
        vec![[-70.0, -10.0, 24.0, 139.0, 38.0, 50.0]],
        vec![[-106.0, -10.0, 39.0, 158.0, 38.0, 51.0]],
        vec![[-108.0, -5.0, 43.0, 135.0, 38.0, 37.0]],
    ];
    make_clip(FIRST_PATH, &[50.0; 6], &boxes)
}

fn second_clip() -> Clip {
    let boxes = vec![
        vec![],
        vec![[-1.0, -22.0, 20.0, 90.0, 49.0, 127.0]],
        vec![],
        vec![],
        vec![],
    ];
    make_clip(SECOND_PATH, &[50.0, 50.0, 50.0, 150.0, 130.0], &boxes)
}

fn object_clip() -> Clip {
    let hit = [[-83.0, -25.0, -96.0, 142.0, 50.0, 193.0]];
    let smaller = [[-68.0, -25.0, -68.0, 130.0, 50.0, 133.0]];
    Clip::new(
        OBJECT_PATH,
        vec![
            ClipFrame {
                frame: 0,
                start_ms: 0.0,
                end_ms: 120.0,
                attack_boxes: hit.to_vec(),
                has_screen_events: false,
            },
            ClipFrame {
                frame: 1,
                start_ms: 120.0,
                end_ms: 180.0,
                attack_boxes: hit.to_vec(),
                has_screen_events: false,
            },
            ClipFrame {
                frame: 2,
                start_ms: 180.0,
                end_ms: 250.0,
                attack_boxes: smaller.to_vec(),
                has_screen_events: false,
            },
            ClipFrame {
                frame: 3,
                start_ms: 250.0,
                end_ms: 320.0,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            },
            ClipFrame {
                frame: 4,
                start_ms: 320.0,
                end_ms: 320.0,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            },
        ],
        false,
    )
    .expect("gore cross object clip is monotone")
}
