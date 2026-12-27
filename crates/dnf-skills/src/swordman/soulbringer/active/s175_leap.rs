//! Rust migration of shared 0:175 Leap’s self-buff activation path.
//!
//! The legacy plan is a single `buff` motion (summon2.ani, cast rate 1.485)
//! whose enter hook adds the `leap` buff with duration row[0]=20000 and
//! jumpRate=1+static[0]/1000=1.2. Recasting while it is still live toggles
//! it off. This controller records the buff lifecycle; applying jumpRate to
//! jump inputs and external linked flow is a later Arena slice.

use dnf_sim::control::{ArenaOptions, Clip, ClipFrame, ControlArena, ControlScript};
use serde_json::json;

use crate::common::level::lerp_pair;
use crate::catalog::{SkillKey, six_profession_catalog};

const SKILL_ID: u32 = 175;
const BUFF_PATH: &str = "character/swordman/animation/summon2.ani";

pub struct LeapScript {
    level: u32,
    mp_cost: i64,
    cooldown_ms: i64,
    duration_ms: f64,
    jump_rate: f64,
    buff_until_ms: Option<f64>,
    cast_id: Option<u32>,
    finished: bool,
}

impl LeapScript {
    pub fn for_branch(branch: u32, level: u32, speed: f64) -> Option<Self> {
        if !(2..=5).contains(&branch) || !speed.is_finite() || speed <= 0.0 || level == 0 {
            return None;
        }
        let catalog = six_profession_catalog();
        let record = catalog.find(SkillKey::new(0, branch, SKILL_ID))?;
        if level > record.maximum {
            return None;
        }
        let row0 = record
            .manifest
            .get("levelRows")?
            .as_array()?
            .get(level as usize - 1)?
            .as_array()?
            .first()?
            .as_f64()?;
        let static0 = record
            .manifest
            .get("static")?
            .as_array()?
            .first()?
            .as_f64()?;
        Some(Self {
            level,
            mp_cost: lerp_pair(&record.cost, level, record.maximum)?,
            cooldown_ms: lerp_pair(&record.cooldown, level, record.maximum)?,
            duration_ms: row0,
            jump_rate: 1.0 + static0 / 1000.0,
            buff_until_ms: None,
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
            ..ArenaOptions::default()
        })
        .ok()?;
        arena.install_script(Box::new(script));
        Some(arena)
    }

    pub fn leap_until_ms(&self) -> Option<f64> {
        self.buff_until_ms
    }
}

impl ControlScript for LeapScript {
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
        let cast_id = arena.begin_cast(SKILL_ID, "跃翔", None, self.level, variant, cast_rate);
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
                ("selector", json!(0)),
                ("remainingMP", json!(arena.actor.mp)),
            ],
        );
        let active = self.buff_until_ms.is_some_and(|until| until > arena.now_ms);
        if active {
            self.buff_until_ms = None;
            arena.record_cast(
                "removeBuff",
                cast_id,
                "跃翔",
                Some(0),
                vec![("key", json!("leap")), ("reason", json!("toggle"))],
            );
        } else {
            self.buff_until_ms = Some(arena.now_ms + self.duration_ms);
            arena.record_cast(
                "buff",
                cast_id,
                "跃翔",
                Some(0),
                vec![
                    ("key", json!("leap")),
                    ("duration", json!(self.duration_ms)),
                    ("jumpRate", json!(self.jump_rate)),
                ],
            );
        }
        arena.voice(cast_id, "SM_LEAP_BUFF", "voice");
        let clip = buff_clip();
        let limit = clip
            .at_rate(cast_rate)
            .map_or(396.0, |clock| clock.duration_ms);
        if !arena.play_active(
            cast_id,
            SKILL_ID,
            "跃翔",
            BUFF_PATH,
            0,
            None,
            cast_rate,
            &clip,
            limit,
            false,
            Some(5.0),
        ) {
            return false;
        }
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
        if track.elapsed_ms < track.limit_ms {
            return;
        }
        self.finished = true;
        arena.finish_active("complete");
        self.cast_id = None;
    }
}


fn buff_clip() -> Clip {
    let mut start = 0.0;
    let frames = (0..12)
        .map(|index| {
            let end = start + 50.0;
            let frame = ClipFrame {
                frame: index as i32,
                start_ms: start,
                end_ms: end,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            };
            start = end;
            frame
        })
        .collect();
    Clip::new(BUFF_PATH, frames, false).expect("summon2 clip is monotone")
}
