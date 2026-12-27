//! Rust migration of the verified branch-2 0:5 Ghost Slash (neo) controller.
//!
//! `hardattackmain_body.ani` (motion 297 → slot 317), attack key awakeattack
//! on slot 186, frame-3 phantom object 109054641 with scale 1 / rate
//! 1240/680 and 30 ms pause. Other branches/weapon variants are not claimed.

use dnf_sim::control::{
    ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, Pose, TargetOption,
};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 5;
const ACTOR_PATH: &str = "character/swordman/animation/hardattackmain_body.ani";
const ACTOR_ATTACK: &str = "character/swordman/attackinfo/hardattackdemoniccrown.atk";
const OBJECT_PATH: &str =
    "passiveobject/character/swordman/animation/hardattackcharge/bladepantom_bladepantombody.ani";
const OBJECT_ATTACK: &str =
    "passiveobject/character/swordman/attackinfo/hardattackchargeafterphantom.atk";
const OBJECT_ID: u32 = 109_054_641;
const OBJECT_RATE: f64 = 1240.0 / 680.0;

pub struct GhostSlashScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    sent_object: bool,
    cast_id: Option<u32>,
    finished: bool,
}

impl GhostSlashScript {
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

    fn spawn_object(&mut self, arena: &mut ControlArena) {
        let Some(cast_id) = self.cast_id else {
            return;
        };
        let mut clock = object_clip();
        if let Some(scaled) = clock.at_rate(OBJECT_RATE) {
            clock = scaled;
        }
        let pos = arena.actor.pose();
        let index = arena.spawn_object(
            cast_id,
            SKILL_ID,
            OBJECT_ID,
            OBJECT_PATH,
            &clock,
            1.0,
            Pose {
                x: pos.x,
                y: pos.y + 1.0,
                z: 1.0,
                dir: pos.dir,
            },
        );
        arena.install_object_attack(
            index,
            "awakedrive",
            OBJECT_ATTACK,
            OBJECT_ATTACK,
            30.0,
            Some("GHOST_DRIVE_HIT"),
        );
    }
}

impl ControlScript for GhostSlashScript {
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
        let rate = (arena.actor.speed / 100.0).max(0.1);
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "鬼斩",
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
        arena.voice(cast_id, "R_SM_GUE", "skill");
        let clip = actor_clip();
        let limit = clip.at_rate(rate).map_or(560.0, |clock| clock.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "鬼斩",
            ACTOR_PATH,
            317,
            Some(self.action),
            rate,
            &clip,
            limit,
            false,
            Some(5.0),
        ) {
            return false;
        }
        arena.install_active_attack(
            "awakeattack",
            186,
            ACTOR_ATTACK,
            100.0,
            Some("R_DARK_SWORD_HIT"),
        );
        self.sent_object = false;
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
        let frame = track.frame;
        let elapsed = track.elapsed_ms;
        let limit = track.limit_ms;
        if !self.sent_object && frame >= 3 {
            self.sent_object = true;
            self.spawn_object(arena);
        }
        if elapsed >= limit {
            self.finished = true;
            arena.finish_active("complete");
            self.cast_id = None;
        }
    }
}


fn build(path: &str, durations: &[f64], boxes: &[Vec<[f32; 6]>]) -> Clip {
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
    Clip::new(path, frames, false).expect("ghost slash clip is monotone")
}

fn actor_clip() -> Clip {
    let boxes = vec![
        vec![],
        vec![],
        vec![],
        vec![[-44.0, -32.0, -11.0, 410.0, 64.0, 165.0]],
        vec![[-44.0, -32.0, -11.0, 412.0, 64.0, 165.0]],
        vec![[-44.0, -32.0, -11.0, 412.0, 64.0, 165.0]],
        vec![[-43.0, -32.0, -10.0, 413.0, 64.0, 165.0]],
        vec![[-44.0, -32.0, -11.0, 413.0, 64.0, 165.0]],
        vec![[-43.0, -32.0, -10.0, 413.0, 64.0, 165.0]],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
    ];
    build(
        ACTOR_PATH,
        &[
            50.0, 50.0, 50.0, 25.0, 25.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0,
            50.0, 50.0, 50.0, 50.0,
        ],
        &boxes,
    )
}

fn object_clip() -> Clip {
    let boxes = vec![
        vec![[-95.0, -30.0, -6.0, 306.0, 60.0, 191.0]],
        vec![[-115.0, -30.0, -12.0, 306.0, 60.0, 191.0]],
        vec![[-76.0, -30.0, -12.0, 306.0, 60.0, 191.0]],
        vec![[-57.0, -30.0, -10.0, 306.0, 60.0, 191.0]],
        vec![[-40.0, -30.0, -9.0, 306.0, 60.0, 191.0]],
        vec![[-30.0, -30.0, -12.0, 306.0, 60.0, 191.0]],
        vec![[-21.0, -30.0, -9.0, 306.0, 60.0, 191.0]],
        vec![[-34.0, -30.0, -12.0, 306.0, 60.0, 191.0]],
        vec![[-17.0, -30.0, -12.0, 306.0, 60.0, 191.0]],
        vec![[-17.0, -30.0, -12.0, 306.0, 60.0, 191.0]],
        vec![],
    ];
    build(
        OBJECT_PATH,
        &[
            80.0, 80.0, 80.0, 80.0, 80.0, 80.0, 80.0, 80.0, 30.0, 30.0, 540.0,
        ],
        &boxes,
    )
}
