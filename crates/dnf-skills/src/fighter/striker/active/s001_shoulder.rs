//! First Striker (job 1 / branch 2) Rust control: 0:1 铁山靠.
//!
//! Legacy fighter script: `begin` → `motion(...,"shoulder",47,11,"attack1")`,
//! then `slide` with the forward/no-forward static rows. The motion uses
//! shouldercharge.ani (slot 67), attack table shouldercharge.atk (slot 11)
//! with 100 ms pause on this sandbag case. `strikeStep` applies the fighter
//! slide formula every world update and finishes at the scaled clock end.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 1;
const MOTION_PATH: &str = "character/fighter/animation/shouldercharge.ani";
const ATTACK_PATH: &str = "character/fighter/attackinfo/shouldercharge.atk";

pub struct ShoulderScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    static_values: [f64; 7],
    cast_id: Option<u32>,
    origin_x: f64,
    sign: i32,
    velocity: f64,
    acceleration: f64,
    stop_ms: f64,
    finished: bool,
}

impl ShoulderScript {
    pub fn for_level(level: u32, speed: f64) -> Option<Self> {
        if !speed.is_finite() || speed < 25.0 || speed > 400.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(1, 2, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let raw = record.manifest.get("static")?.as_array()?;
        if raw.len() < 7 {
            return None;
        }
        let mut static_values = [0.0; 7];
        for (slot, value) in static_values.iter_mut().zip(raw) {
            *slot = value.as_f64()?;
        }
        Some(Self {
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            static_values,
            cast_id: None,
            origin_x: 0.0,
            sign: 1,
            velocity: 0.0,
            acceleration: 0.0,
            stop_ms: 0.0,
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

    fn slide_time(&self, elapsed: f64) -> f64 {
        let t = elapsed.min(self.stop_ms) / 1000.0;
        (self.velocity * t + 0.5 * self.acceleration * t * t).round()
    }
}

impl ControlScript for ShoulderScript {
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
        let rate = ((arena.actor.speed * 10.0).round() / 1000.0).max(0.1);
        let forward = (arena.keys.contains("right") && arena.actor.dir > 0)
            || (arena.keys.contains("left") && arena.actor.dir < 0);
        let index = if forward { 4 } else { 2 };
        let velocity = (self.static_values[index] * rate).trunc();
        let acceleration = (self.static_values[index + 1] * rate).trunc();
        let stop_ms = if acceleration < 0.0 {
            -1000.0 * self.static_values[index] / self.static_values[index + 1]
        } else {
            f64::INFINITY
        };
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "铁山靠",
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
        let clip = shoulder_clip();
        let limit = clip.at_rate(rate).map_or(355.0, |clock| clock.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "shoulder",
            MOTION_PATH,
            67,
            Some(self.action),
            rate,
            &clip,
            limit,
            false,
            None,
        ) {
            return false;
        }
        arena.install_active_attack("attack1", 11, ATTACK_PATH, 100.0, Some("SHOULDER_HIT"));
        self.origin_x = arena.actor.x;
        self.sign = arena.actor.dir;
        self.velocity = velocity;
        self.acceleration = acceleration;
        self.stop_ms = stop_ms;
        self.cast_id = Some(cast_id);
        self.finished = false;
        arena.record_cast(
            "slide",
            cast_id,
            "shoulder",
            Some(0),
            vec![
                ("x", json!(self.origin_x)),
                ("sign", json!(self.sign)),
                ("velocity", json!(velocity)),
                ("acceleration", json!(acceleration)),
                ("limit", json!(stop_ms)),
            ],
        );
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
        let dx = self.slide_time(elapsed);
        arena.actor.x = (self.origin_x + float_from_int(self.sign) * dx).clamp(196.0, 1371.0);
        if elapsed < track.limit_ms {
            return;
        }
        self.finished = true;
        arena.finish_active("complete");
        self.cast_id = None;
    }
}

fn float_from_int(value: i32) -> f64 {
    f64::from(value)
}


fn shoulder_clip() -> Clip {
    let b = [0.0, -25.0, 8.0, 90.0, 50.0, 89.0];
    let mut start = 0.0;
    let mut frames = Vec::new();
    for (index, duration) in [100.0, 200.0, 50.0, 50.0, 200.0].into_iter().enumerate() {
        let end = start + duration;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes: if (1..=3).contains(&index) {
                vec![b]
            } else {
                Vec::new()
            },
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(MOTION_PATH, frames, false).expect("shoulder clip is monotone")
}
