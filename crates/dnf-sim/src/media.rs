//! Numeric and timing data needed by the simulation. No file or device access.
use crate::Clip;
use dnf_core::SkillKey;

#[derive(Debug, Clone)]
pub struct Cue {
    pub time: f64,
    pub key: String,
}

#[derive(Debug, Clone)]
pub struct Marker {
    pub frame: i32,
    pub tag: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct Motion {
    pub clock: Clip,
    pub cues: Vec<Cue>,
    pub markers: Vec<Marker>,
}
impl Motion {
    pub fn frame_start(&self, i: usize) -> f64 {
        self.clock
            .frames
            .get(i)
            .map_or(self.clock.duration_ms, |f| f.start_ms)
    }
    pub fn has_boxes(&self) -> bool {
        self.clock.frames.iter().any(|f| !f.attack_boxes.is_empty())
    }
    pub fn delay_first(&mut self, ms: f64) {
        let Some(first) = self.clock.frames.first() else {
            return;
        };
        let skip = (first.end_ms - ms).clamp(0., first.end_ms);
        for f in &mut self.clock.frames {
            f.start_ms = (f.start_ms - skip).max(0.);
            f.end_ms -= skip;
        }
        for c in &mut self.cues {
            c.time = (c.time - skip).max(0.);
        }
        self.clock.duration_ms -= skip;
    }
}

#[derive(Debug, Clone, Default)]
pub struct AttackTable {
    pub path: String,
    pub pause: Option<f64>,
    pub stagger: Option<f64>,
    pub damage_bonus: f64,
    pub sound: Option<String>,
    pub launch: f64,
    pub push: f64,
    pub down: bool,
    pub no_reaction: bool,
    pub physical: bool,
}

pub struct Sound<'a> {
    pub keys: Vec<&'a str>,
    pub file: Option<&'a str>,
    pub voice: bool,
    pub program: Option<&'a str>,
    pub weight: u32,
    pub random: bool,
}

pub trait Library: Send + Sync {
    fn motion(&self, key: SkillKey, name: &str, rate: f64) -> Option<Motion>;
    /// A measured lifetime may hold a zero-delay frame or the final pose
    /// when a fast-forwarded clip has no positive frame delays.
    fn timed_motion(
        &self,
        key: SkillKey,
        name: &str,
        rate: f64,
        _life_ms: Option<f64>,
    ) -> Option<Motion> {
        self.motion(key, name, rate)
    }
    /// True when the named motion or a reachable layer has visible image
    /// references. A collision-only motion is not a visible skill preview.
    fn has_image(&self, _key: SkillKey, _name: &str) -> bool {
        false
    }
    fn damage_boxes(&self, _path: &str, _frame: i32) -> Vec<[f64; 6]> {
        vec![]
    }
    fn draws(&self, _path: &str, _frame: i32) -> Vec<crate::rule::Effect> {
        Vec::new()
    }
    /// Position in `draws` after filtering static layers. A library without
    /// the original rule metadata must leave every automatic draw intact.
    fn object_draw_index(
        &self,
        _key: SkillKey,
        _rule: crate::rule::ObjectDrawRule<'_>,
    ) -> Option<usize> {
        None
    }
    fn table(&self, key: SkillKey, name: &str) -> Option<AttackTable>;
    fn object_motion(&self, id: u32, index: usize) -> Option<&str>;
    fn object_attack(&self, id: u32, index: usize) -> Option<&str>;
    fn object_cue(&self, id: u32) -> Option<&str>;
    fn cue(&self, key: SkillKey, name: &str, index: usize) -> Option<&str>;
    fn sound(&self, key: &str, roll: u32) -> Option<Sound<'_>>;
}
