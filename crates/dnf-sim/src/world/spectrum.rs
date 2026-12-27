//! Pose snapshots for actor ANI SPECTRUM. No secondary simulation tracks,
//! cues, attacks or child animations are created for these images.
use super::{Pose, World};

struct Settings {
    path: &'static str,
    term_ms: f64,
    life_ms: f64,
    color: [u8; 4],
    mono: bool,
}

// Header parameters from the six-profession moves.json clocks. Matching
// the clip keeps variants which use a different body animation unaffected.
const CLIPS: [Settings; 2] = [
    Settings {
        path: "character/fighter/animation/randomkickvploop_body.ani",
        term_ms: 100.,
        life_ms: 300.,
        color: [80, 188, 223, 127],
        mono: true,
    },
    Settings {
        path: "character/swordman/animation/bladephantomex_jump_body.ani",
        term_ms: 0.,
        life_ms: 10.,
        color: [145, 0, 255, 153],
        mono: false,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Afterimage {
    pub path: &'static str,
    pub frame: u32,
    pub pose: Pose,
    pub scale: f64,
    pub elapsed_ms: f64,
    pub duration_ms: f64,
    pub looped: bool,
    pub color: [u8; 4],
    pub mono: bool,
    expires: f64,
    life_ms: f64,
}

impl Afterimage {
    pub fn fade(&self, now: f64) -> f32 {
        ((self.expires - now) / self.life_ms).clamp(0., 1.) as f32
    }
}

#[derive(Default)]
pub(super) struct Trails {
    images: Vec<Afterimage>,
    next: Option<Deadline>,
}

struct Deadline {
    cast: u64,
    stage: usize,
    start: f64,
    at: f64,
}

impl World {
    pub fn afterimages(&self) -> &[Afterimage] {
        &self.spectrum.images
    }

    /// Sample the previous pose once per world tick, before any collision
    /// subdivisions. TERM 0 still emits at most one image per tick.
    pub(super) fn sample_spectrum(&mut self, end: f64) {
        let trails = &mut self.spectrum;
        trails.images.retain(|image| image.expires > end);
        let Some(t) = self.active.as_ref().map(|cast| &cast.track) else {
            trails.next = None;
            return;
        };
        let clock = &t.motion.clock;
        let Some(settings) = CLIPS.iter().find(|s| s.path == clock.path) else {
            trails.next = None;
            return;
        };
        let due = trails
            .next
            .as_ref()
            .filter(|d| d.cast == t.origin.cast && d.stage == t.index && d.start == t.start)
            .map_or(t.start + settings.term_ms, |d| d.at);
        if t.frame < 0 || t.freeze > 0. || end < due {
            return;
        }
        let Some(frame) = clock.frames.get(t.frame as usize) else {
            return;
        };
        trails.images.push(Afterimage {
            path: settings.path,
            frame: t.frame as u32,
            pose: self.actor.pose,
            scale: t.scale,
            elapsed_ms: t.elapsed - frame.start_ms,
            duration_ms: frame.duration_ms(),
            looped: clock.looped,
            color: settings.color,
            mono: settings.mono,
            expires: end + settings.life_ms,
            life_ms: settings.life_ms,
        });
        // Keep cadence relative to the original motion, even after hit stop.
        trails.next = Some(Deadline {
            cast: t.origin.cast,
            stage: t.index,
            start: t.start,
            at: due + settings.term_ms,
        });
    }
}
