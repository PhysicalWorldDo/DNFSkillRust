//! Striker 1:2:46 前踢 — second imperative fighter skill ported to Rust.
//!
//! `begin(group:0)` → `motion("frontKick",48,12,"attack1")` on singlekick.ani
//! plus the no-forward/forward slide rows (static[0/1] or [2/3]). Goldens:
//! hit 58.5 ms, 80 ms pause, finish 409.5 ms, x=643, MP 9906 at level 58.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 46;
const MOTION_PATH: &str = "character/fighter/animation/singlekick.ani";
const ATTACK_PATH: &str = "character/fighter/attackinfo/singlekick.atk";

pub struct FrontKickScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    static_values: [f64; 4],
    cast_id: Option<u32>,
    origin_x: f64,
    sign: i32,
    velocity: f64,
    acceleration: f64,
    stop_ms: f64,
    finished: bool,
}

impl FrontKickScript {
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
        if raw.len() < 4 {
            return None;
        }
        let mut static_values = [0.0; 4];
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

    fn slide_dx(&self, elapsed: f64) -> f64 {
        let t = elapsed.min(self.stop_ms) / 1000.0;
        (self.velocity * t + 0.5 * self.acceleration * t * t).round()
    }
}

impl ControlScript for FrontKickScript {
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
        let index = if forward { 2 } else { 0 };
        let velocity = (self.static_values[index] * rate).trunc();
        let acceleration = (self.static_values[index + 1] * rate).trunc();
        let stop_ms = if acceleration < 0.0 {
            -1000.0 * self.static_values[index] / self.static_values[index + 1]
        } else {
            f64::INFINITY
        };
        let cast_id = arena.begin_cast(
            SKILL_ID,
            "前踢",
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
        let clip = kick_clip();
        let limit = clip.at_rate(rate).map_or(475.0, |clock| clock.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "frontKick",
            MOTION_PATH,
            68,
            Some(self.action),
            rate,
            &clip,
            limit,
            false,
            None,
        ) {
            return false;
        }
        arena.install_active_attack("attack1", 12, ATTACK_PATH, 80.0, Some("KICK_AX_HIT"));
        arena.voice(cast_id, "FT_HAMMER_KICK", "start");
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
            "frontKick",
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
        let dx = self.slide_dx(elapsed);
        arena.actor.x = (self.origin_x + f64::from(self.sign) * dx).clamp(196.0, 1371.0);
        if elapsed < track.limit_ms {
            return;
        }
        self.finished = true;
        arena.finish_active("complete");
        self.cast_id = None;
    }
}


fn kick_clip() -> Clip {
    let hit = [10.0, -15.0, 0.0, 105.0, 30.0, 120.0];
    let wide = [15.0, -15.0, 0.0, 105.0, 30.0, 120.0];
    let mut start = 0.0;
    let mut frames = Vec::new();
    for (index, duration) in [50.0, 20.0, 100.0, 150.0, 70.0, 70.0, 70.0]
        .into_iter()
        .enumerate()
    {
        let end = start + duration;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes: match index {
                2 => vec![hit],
                3 => vec![wide],
                _ => Vec::new(),
            },
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(MOTION_PATH, frames, false).expect("front kick clip is monotone")
}
