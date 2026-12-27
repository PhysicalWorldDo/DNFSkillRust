//! Striker 1:2:5 上勾拳 — a single liftupper.ani motion with a level-based
//! attack-speed bonus and a slide that starts only at frame 3.
//!
//! Goldens (level 10, speed 167.8): rate `trunc(fround(round(speed*10) *
//! fround(1+fround(bonus*.01))))/1000 = 1.996`; hit frame 1 at 136.5 ms with
//! 110 ms pause; frame 3 at 331.5 ms starts slide static [200,800,-4000,60];
//! finish 487.5 ms, x=765, MP unchanged, target HP -1.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 5;
const MOTION_PATH: &str = "character/fighter/animation/liftupper.ani";
const ATTACK_PATH: &str = "character/fighter/attackinfo/liftupper.atk";

pub struct StrikerUppercutScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    stop_ms: f64,
    slide_speed: f64,
    slide_accel: f64,
    cast_id: Option<u32>,
    origin_x: f64,
    velocity: f64,
    acceleration: f64,
    slide_start_ms: Option<f64>,
    finished: bool,
}

impl StrikerUppercutScript {
    pub fn for_level(level: u32, speed: f64) -> Option<Self> {
        if !speed.is_finite() || speed < 25.0 || speed > 400.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(1, 2, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let row = record
            .manifest
            .get("levelRows")?
            .as_array()?
            .get(level as usize - 1)?
            .as_array()?;
        let bonus = row.first()?.as_f64()?;
        let raw_static = record.manifest.get("static")?.as_array()?;
        if raw_static.len() < 4 {
            return None;
        }
        let stop_ms = raw_static[0].as_f64()?;
        let slide_speed = raw_static[1].as_f64()?;
        let slide_accel = raw_static[2].as_f64()?;
        let per = 1.0_f32 + (bonus as f32 * 0.01_f32);
        let rate = (((speed * 10.0).round() as f32 * per).trunc() as f64) / 1000.0;
        Some(Self {
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            stop_ms,
            slide_speed,
            slide_accel,
            cast_id: None,
            origin_x: 0.0,
            velocity: (slide_speed * rate).trunc(),
            acceleration: (slide_accel * rate).trunc(),
            slide_start_ms: None,
            finished: false,
        })
    }

    pub fn create_arena(level: u32, variant: u32, speed: f64) -> Option<ControlArena> {
        let script = Self::for_level(level, speed)?;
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

    fn rate_for_level(level: u32, speed: f64) -> Option<f64> {
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(1, 2, SKILL_ID))?;
        let row = record
            .manifest
            .get("levelRows")?
            .as_array()?
            .get(level.checked_sub(1)? as usize)?
            .as_array()?;
        let bonus = row.first()?.as_f64()?;
        let per = 1.0_f32 + (bonus as f32 * 0.01_f32);
        Some((((speed * 10.0).round() as f32 * per).trunc() as f64) / 1000.0)
    }

    fn slide_dx(&self, t_ms: f64) -> f64 {
        let t = t_ms.clamp(0.0, self.stop_ms) / 1000.0;
        (self.velocity * t + 0.5 * self.acceleration * t * t).round()
    }
}

impl ControlScript for StrikerUppercutScript {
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
        if arena.actor.z > 0.0 {
            return arena.reject("airborne", "A");
        }
        if arena.actor.mp < self.mp_cost {
            return arena.reject("mp", "A");
        }
        let Some(rate) = Self::rate_for_level(self.level, arena.actor.speed) else {
            return arena.reject("level", "A");
        };
        self.velocity = (self.slide_speed * rate).trunc();
        self.acceleration = (self.slide_accel * rate).trunc();
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "上勾拳",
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
            "input",
            None,
            vec![
                ("mp", json!(self.mp_cost)),
                ("cubes", json!(0)),
                ("cooldown", json!(self.cooldown_ms)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        let clip = uppercut_clip();
        let limit = clip.at_rate(rate).map_or(370.0, |clock| clock.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "uppercut",
            MOTION_PATH,
            22,
            Some(self.action),
            rate,
            &clip,
            limit,
            false,
            None,
        ) {
            return false;
        }
        arena.install_active_attack("attack", 1, ATTACK_PATH, 110.0, Some("R_BGLOVEB_HIT"));
        self.origin_x = arena.actor.x;
        self.slide_start_ms = None;
        self.cast_id = Some(cast_id);
        self.finished = false;
        true
    }

    fn on_step(&mut self, arena: &mut ControlArena, advanced: bool) {
        if !advanced || self.finished {
            return;
        }
        let Some((elapsed, frame, limit)) = arena
            .active
            .as_ref()
            .map(|track| (track.elapsed_ms, track.frame, track.limit_ms))
        else {
            return;
        };
        if self.slide_start_ms.is_none() && frame >= 3 {
            self.slide_start_ms = Some(elapsed);
            if let Some(cast_id) = self.cast_id {
                arena.record_cast(
                    "slide",
                    cast_id,
                    "uppercut",
                    Some(3),
                    vec![
                        ("x", json!(self.origin_x)),
                        ("velocity", json!(self.velocity)),
                        ("acceleration", json!(self.acceleration)),
                        ("limit", json!(self.stop_ms)),
                    ],
                );
            }
        }
        if let Some(start) = self.slide_start_ms {
            let dx = self.slide_dx(elapsed - start);
            arena.actor.x = (self.origin_x + dx).clamp(196.0, 1371.0);
        }
        if elapsed < limit {
            return;
        }
        self.finished = true;
        arena.finish_active("complete");
        self.cast_id = None;
    }
}


fn uppercut_clip() -> Clip {
    let b1 = [-5.0, -13.0, 20.0, 75.0, 26.0, 60.0];
    let b2 = [-5.0, -13.0, 30.0, 85.0, 26.0, 105.0];
    let mut start = 0.0;
    let mut frames = Vec::new();
    for (index, duration) in [250.0, 70.0, 100.0, 70.0, 180.0, 70.0]
        .into_iter()
        .enumerate()
    {
        let end = start + duration;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes: match index {
                1 => vec![b1],
                2 | 3 => vec![b2],
                _ => Vec::new(),
            },
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(MOTION_PATH, frames, false).expect("liftupper clip is monotone")
}
