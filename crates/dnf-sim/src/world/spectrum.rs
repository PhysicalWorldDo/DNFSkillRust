//! Pose snapshots for actor ANI SPECTRUM. No secondary simulation tracks,
//! cues, attacks or child animations are created for these images.
use super::{Pose, Track, World};

#[derive(Clone, Copy)]
struct Settings<'a> {
    path: &'a str,
    term_ms: f64,
    life_ms: f64,
    color: [u8; 4],
    mono: bool,
}

// Header parameters from the six-profession moves.json clocks. Matching
// the clip keeps variants which use a different body animation unaffected.
const CLIPS: [Settings<'static>; 2] = [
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

impl<'a> Settings<'a> {
    fn for_track(t: &'a Track) -> Option<Self> {
        let path = t.motion.clock.path.as_str();
        if let Some(legacy) = CLIPS.iter().find(|s| s.path == path) {
            return Some(*legacy);
        }
        // Explicit ANI headers belong to the current actor motion, not
        // to every stage or variant selected by the same skill number.
        let [1.] = t.marker(0, "spectrum")? else {
            return None;
        };
        let &[term_ms] = t.marker(0, "spectrum term")? else {
            return None;
        };
        let &[life_ms] = t.marker(0, "spectrum life time")? else {
            return None;
        };
        let rgba: [f64; 4] = t.marker(0, "spectrum color")?.try_into().ok()?;
        if term_ms < 0. || life_ms <= 0. || rgba.iter().any(|c| !(0.0..=255.0).contains(c)) {
            return None;
        }
        Some(Self {
            path,
            term_ms,
            life_ms,
            color: rgba.map(|v| v as u8),
            mono: t.stage.bound_spectrum_mono.unwrap_or(true),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Afterimage {
    pub path: String,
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
    bound_to: Option<(u64, u64)>,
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

    pub(super) fn release_afterimages(&mut self, owner: super::Origin) {
        self.spectrum
            .images
            .retain(|image| image.bound_to != Some((owner.cast, owner.entity)));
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
        let Some(settings) = Settings::for_track(t) else {
            trails.next = None;
            return;
        };
        let bound = t.stage.bound_spectrum_mono.is_some();
        let first = if bound {
            t.start
        } else {
            t.start + settings.term_ms
        };
        let sample = if bound { self.now } else { end };
        let due = trails
            .next
            .as_ref()
            .filter(|d| d.cast == t.origin.cast && d.stage == t.index && d.start == t.start)
            .map_or(first, |d| d.at);
        if t.frame < 0 || t.freeze > 0. || sample < due {
            return;
        }
        let Some(frame) = clock.frames.get(t.frame as usize) else {
            return;
        };
        trails.images.push(Afterimage {
            path: settings.path.to_owned(),
            frame: t.frame as u32,
            pose: self.actor.pose,
            scale: t.scale,
            elapsed_ms: t.elapsed - frame.start_ms,
            duration_ms: frame.duration_ms(),
            looped: clock.looped,
            color: settings.color,
            mono: settings.mono,
            expires: sample + settings.life_ms,
            life_ms: settings.life_ms,
            bound_to: bound.then_some((t.origin.cast, t.origin.entity)),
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
