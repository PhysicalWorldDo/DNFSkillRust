//! Rust migration of shared 0:65 Mountain Breaker (`hopSmash`) for the
//! branch-2 katana tap path.
//!
//! @description: ready.ani (hold A, limit 200 ms), release computes jump
//! distance from `static[2..6]`, then hopsmashattack_body.ani with separate
//! slash rate (`static[6]`), hop flight x/z, frame-7 attack 24, elapsed-time
//! multi clears and final attack 25. Non-vigor branch is covered; the
//! awakening/vigor ground-object handoff and real damage stay out of scope.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript, TargetOption};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 65;
const READY_PATH: &str = "character/swordman/animation/hopsmashready_body.ani";
const ATTACK_PATH: &str = "character/swordman/animation/hopsmashattack_body.ani";
const ATTACK24_PATH: &str = "character/swordman/attackinfo/hopsmash.atk";
const ATTACK25_PATH: &str = "character/swordman/attackinfo/hopsmashfinal.atk";

pub struct MountainBreakerScript {
    level: u32,
    action: i32,
    mp_cost: i64,
    cooldown_ms: i64,
    static_values: [f64; 14],
    stage: Stage,
    held_ms: f64,
    slash_rate: f64,
    flight_from_x: f64,
    flight_distance: f64,
    flight_height: f64,
    flight_travel_ms: f64,
    flight_up_ms: f64,
    flight_end_ms: f64,
    landing: bool,
    attack_started: bool,
    attack_at_ms: f64,
    slashes: u32,
    weapon_swung: bool,
    cast_id: Option<u32>,
    finished: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Ready,
    Slash,
}

impl MountainBreakerScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if !(2..=5).contains(&branch) || !speed.is_finite() || speed <= 0.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let raw = record.manifest.get("static")?.as_array()?;
        if raw.len() < 14 {
            return None;
        }
        let mut static_values = [0.0; 14];
        for (slot, value) in static_values.iter_mut().zip(raw) {
            *slot = value.as_f64()?;
        }
        Some(Self {
            level,
            action: record.action?,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            static_values,
            stage: Stage::Ready,
            held_ms: 0.0,
            slash_rate: 1.0,
            flight_from_x: 0.0,
            flight_distance: 0.0,
            flight_height: 0.0,
            flight_travel_ms: 0.0,
            flight_up_ms: 0.0,
            flight_end_ms: 0.0,
            landing: false,
            attack_started: false,
            attack_at_ms: 0.0,
            slashes: 0,
            weapon_swung: false,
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

    fn ready_ms(&self) -> f64 {
        self.static_values[1]
    }

    fn start_ready(&mut self, arena: &mut ControlArena, cast_id: u32) -> bool {
        let clip = ready_clip();
        arena.play_active(
            cast_id,
            SKILL_ID,
            "崩山击",
            READY_PATH,
            47,
            Some(self.action),
            1.0,
            &clip,
            self.ready_ms(),
            false,
            None,
        )
    }

    fn enter_slash(&mut self, arena: &mut ControlArena, cast_id: u32) -> bool {
        let d = self.static_values;
        let held = self.held_ms.min(d[1]);
        let hold = if d[1] > d[2] {
            ((held - d[2]) / (d[1] - d[2])).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let distance = (d[2] + (d[5] - d[2]) * hold).round();
        let _scale = (d[11] + (d[12] - d[11]) * hold) / 100.0;
        let cast_rate = arena
            .casts
            .iter()
            .rev()
            .find(|cast| cast.id == cast_id)
            .map_or(arena.actor.speed / 100.0, |cast| cast.rate);
        let slash_rate = (((cast_rate * 1000.0).round() * d[6]) / 100.0).trunc() / 1000.0;
        let clip = slash_clip();
        let Some(scaled) = clip.at_rate(slash_rate) else {
            return false;
        };
        let Some(swing) = scaled.frames.get(7) else {
            return false;
        };
        let Some(frame10) = scaled.frames.get(10) else {
            return false;
        };
        let contact_interval = swing.end_ms - swing.start_ms + 1e-7;
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "崩山击",
            ATTACK_PATH,
            48,
            Some(self.action),
            slash_rate,
            &clip,
            scaled.duration_ms,
            false,
            Some(contact_interval),
        ) {
            return false;
        }
        self.slash_rate = slash_rate;
        self.flight_from_x = arena.actor.x;
        self.flight_distance = distance;
        self.flight_height = d[4];
        self.flight_travel_ms = (600.0 / slash_rate).trunc();
        self.flight_up_ms = (360.0 / slash_rate).trunc();
        self.flight_end_ms = frame10.start_ms;
        self.landing = false;
        self.attack_started = false;
        self.attack_at_ms = 0.0;
        self.slashes = 0;
        self.weapon_swung = false;
        self.stage = Stage::Slash;
        true
    }

    fn apply_flight(&mut self, arena: &mut ControlArena, elapsed: f64) {
        if self.landing {
            return;
        }
        let travel = self.flight_travel_ms.max(1.0);
        let up = self.flight_up_ms.clamp(1.0, travel);
        let down = (travel - up).max(1.0);
        let ms = elapsed.min(travel);
        let first = (self.flight_distance * 0.8).trunc();
        let advance = if ms < up {
            (ms * first / up).trunc()
        } else {
            first + ((ms - up) * (self.flight_distance - first) / down).trunc()
        };
        let origin_elapsed = arena.tick_origin_elapsed_ms;
        let origin_pose = arena.tick_origin;
        let keep_origin = origin_pose.is_some()
            && origin_elapsed.is_some_and(|start| start + arena.base_step_ms >= self.flight_end_ms);
        let x = if keep_origin {
            origin_pose.expect("checked").x
        } else {
            (self.flight_from_x + f64::from(arena.actor.dir) * advance).clamp(196.0, 1371.0)
        };
        let v = if ms < up {
            (ms - up) / up
        } else {
            (ms - up) / down
        };
        let z = (self.flight_height * (1.0 - v * v)).trunc().max(0.0);
        arena.actor.x = x;
        arena.actor.z = z;
        if elapsed >= self.flight_end_ms {
            arena.actor.z = 0.0;
            self.landing = true;
        }
    }
}

impl ControlScript for MountainBreakerScript {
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
            "崩山击",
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
                ("group", json!(1)),
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        arena.voice(cast_id, "ASURA_SWORD_01", "frame");
        self.stage = Stage::Ready;
        self.held_ms = 0.0;
        self.cast_id = Some(cast_id);
        self.finished = false;
        self.start_ready(arena, cast_id)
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
        match self.stage {
            Stage::Ready => {
                if arena.keys.contains("A") {
                    self.held_ms = elapsed;
                }
                if !arena.keys.contains("A") || elapsed >= limit {
                    let Some(cast_id) = self.cast_id else {
                        return;
                    };
                    if !self.enter_slash(arena, cast_id) {
                        self.finished = true;
                        arena.finish_active("complete");
                        self.cast_id = None;
                    }
                }
            }
            Stage::Slash => {
                self.apply_flight(arena, elapsed);
                if frame >= 6 && !self.weapon_swung {
                    self.weapon_swung = true;
                    if let Some(cast_id) = self.cast_id {
                        arena.voice(cast_id, "SM_BOONGSAN", "frame");
                        arena.voice(cast_id, "KATANAB", "weapon");
                    }
                }
                if frame >= 7 && !self.attack_started {
                    self.attack_started = true;
                    self.attack_at_ms = elapsed;
                    self.slashes = 1;
                    arena.install_active_attack(
                        "attack",
                        24,
                        ATTACK24_PATH,
                        70.0,
                        Some("R_KATANAA_HIT"),
                    );
                }
                if self.attack_started
                    && !self.landing
                    && self.slashes < self.static_values[8] as u32
                {
                    let gap = (50.0 / self.slash_rate).trunc();
                    if elapsed - self.attack_at_ms + 1e-7 >= f64::from(self.slashes) * gap {
                        self.slashes += 1;
                        if self.slashes == self.static_values[8] as u32 {
                            arena.install_active_attack(
                                "attack",
                                25,
                                ATTACK25_PATH,
                                70.0,
                                Some("R_KATANAA_HIT"),
                            );
                        } else {
                            arena.clear_active_attack("multi");
                        }
                    }
                }
                if let Some(track) = arena.active.as_ref() {
                    if track.elapsed_ms >= track.limit_ms {
                        self.finished = true;
                        arena.finish_active("complete");
                        self.cast_id = None;
                    }
                }
            }
        }
    }
}


fn ready_clip() -> Clip {
    Clip::new(
        READY_PATH,
        vec![ClipFrame {
            frame: 0,
            start_ms: 0.0,
            end_ms: 400.0,
            attack_boxes: Vec::new(),
            has_screen_events: false,
        }],
        false,
    )
    .expect("ready clip is monotone")
}

fn slash_clip() -> Clip {
    let boxes: Vec<Vec<[f32; 6]>> = (0..15)
        .map(|index| {
            if (7..=11).contains(&index) {
                vec![
                    [-10.0, -20.0, -2.0, 86.0, 40.0, 49.0],
                    [78.0, -15.0, -2.0, 131.0, 43.0, 127.0],
                ]
            } else {
                Vec::new()
            }
        })
        .collect();
    let mut start = 0.0;
    let mut frames = Vec::with_capacity(15);
    for (index, attack_boxes) in boxes.into_iter().enumerate() {
        let end = start + 60.0;
        frames.push(ClipFrame {
            frame: index as i32,
            start_ms: start,
            end_ms: end,
            attack_boxes,
            has_screen_events: false,
        });
        start = end;
    }
    Clip::new(ATTACK_PATH, frames, false).expect("hopsmash clip is monotone")
}
