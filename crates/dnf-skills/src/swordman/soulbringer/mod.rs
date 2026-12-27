pub mod active;
mod awakening;
mod blade;
mod fields;
mod swamp;
pub(crate) use awakening::blache_preset_scale;
pub(crate) use blade::input;
mod flame;
mod phantoms;
mod summon;

use crate::{common::group::multi, profile::*, registry::linked};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

pub(crate) fn supports(id: u32) -> bool {
    matches!(
        id,
        240 | 87
            | 242
            | 342
            | 343
            | 60
            | 96
            | 264
            | 267
            | 75
            | 262
            | 263
            | 44
            | 111
            | 18
            | 36
            | 41
            | 82
            | 232
    )
}
pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    match r.key.id {
        60 | 96 | 264 => blade::plan(w, r),
        87 | 242 | 342 | 343 => Ok(awakening::plan(w, r)),
        240 => Ok(phantoms::plan(w, r)),
        267 => Ok(swamp::plan(w, r)),
        75 | 262 | 263 => fields::plan(w, r),
        44 | 111 => Ok(flame::plan(w, r)),
        18 | 36 | 41 | 82 | 232 => summon::plan(w, r),
        _ => Err("unimplemented"),
    }
}
pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    summon::event(w, t, s, out);
    flame::event(w, t, s, out);
    fields::event(w, t, s, out);
    blade::event(w, t, s, out);
    if matches!(t.skill(), 87 | 242 | 342 | 343) {
        awakening::event(w, t, s, out);
    }
    if t.skill() == 240 {
        phantoms::event(w, t, s, out);
    }
    if t.skill() == 267 {
        swamp::event(w, t, s, out);
    }
}
pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    summon::tick(w, out);
}
fn cast_rate(w: &World, r: Request, slot: u32) -> f64 {
    let speed = (rate(w, r.key) * 100.).floor() / 100.;
    let duration = record(r.key).manifest["castTime"][0].as_f64().unwrap_or(0.);
    if duration <= 0. {
        return speed;
    }
    let ms = w
        .library()
        .motion(r.key, &slot.to_string(), 1.)
        .map_or(duration, |m| m.clock.duration_ms);
    (ms / duration * speed * 1000.).trunc() / 1000.
}
fn cycle(
    w: &World,
    r: Request,
    mut obj: Spawn,
    start: f64,
    end: f64,
    name: &str,
    depth: i32,
) -> Spawn {
    let Some(m) = w.library().motion(r.key, name, 1.) else {
        return obj;
    };
    let dt = m.clock.duration_ms;
    if dt <= 0. || !end.is_finite() {
        return obj;
    }
    let mut at = start;
    while at < end {
        obj = obj.on(
            When::Time(at),
            Effect::new(name).rate(1.).attach().depth(depth),
        );
        at += dt;
    }
    obj
}
