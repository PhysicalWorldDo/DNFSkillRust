//! Sword Ghost. The actor, its separated spirit and their joint attacks
//! share a cast identity, but run on independent animation clocks.
mod awakening;
mod duet;
mod joint;
mod layers;
mod spirit;
mod step;
mod sudden;
mod sword;
mod wind;
use crate::{profile::*, registry::linked};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};
pub(crate) use layers::leave_idle;

pub(crate) fn supports(id: u32) -> bool {
    matches!(
        id,
        344 | 291
            | 297
            | 299
            | 303
            | 294
            | 298
            | 301
            | 284
            | 285
            | 287
            | 293
            | 283
            | 337
            | 282
            | 288
            | 290
            | 292
            | 295
            | 302
    )
}
pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    match r.key.id {
        294 | 298 | 301 | 284 | 285 | 287 | 293 => spirit::plan(w, r),
        291 | 297 => Ok(joint::plan(w, r)),
        299 | 303 => Ok(duet::plan(w, r)),
        283 => Ok(step::plan(w, r)),
        344 => Ok(awakening::infinity(w, r)),
        337 if w.active().is_some_and(|a| a.skill() == 283) => Ok(vec![]),
        337 => awakening::plan(w, r),
        282 | 288 | 290 | 292 | 295 | 302 => Ok(sword::plan(w, r)),
        _ => Err("unimplemented"),
    }
}
pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    if r.key.id == 337
        && let Some(a) = awakening::input(w, key)
    {
        return Some(a);
    }
    if let Some(a) = spirit::input(w, key) {
        return Some(a);
    }
    if w.active().is_some_and(|a| a.skill() == 283 && a.index == 0) {
        return step::input(w, key);
    }
    if r.key.id == 337 && key == "linked" {
        return Some(InputAction::Cast(linked(w, 283, None)?));
    }
    if key == "linked" && matches!(r.key.id, 282 | 288 | 292 | 295 | 302) {
        return Some(InputAction::Cast(linked(w, 283, None)?));
    }
    None
}
pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if matches!(t.skill(), 294 | 298 | 301) {
        wind::event(w, t, s, out);
    }
    if matches!(t.skill(), 337 | 344) {
        awakening::event(w, t, s, out);
    }
    if let Signal::Frame(f) = s {
        layers::frame(w, t, f, out);
    }
    if t.skill() == 288 && t.object.is_none() && matches!(s, Signal::Contact(_)) && t.count == 1 {
        let r = w.selection();
        if r.key.id == 301 && r.variant == 2 {
            out.push(Command::Parallel(r, wind::summon(w, r)));
        }
    }
    match t.skill() {
        294 | 298 | 301 | 284 | 285 | 287 | 293 => spirit::event(w, t, s, out),
        291 | 297 => joint::event(w, t, s, out),
        299 | 303 => duet::event(w, t, s, out),
        283 => step::event(w, t, s, out),
        282 | 288 | 290 | 292 | 295 | 302 | 304 => sword::event(w, t, s, out),
        _ => {}
    }
}
fn marker<'a>(t: &'a Track, f: i32, name: &str) -> Option<&'a [f64]> {
    t.motion
        .markers
        .iter()
        .find(|m| m.frame == f && m.tag.eq_ignore_ascii_case(name))
        .map(|m| m.values.as_slice())
}
fn anchor(t: &Track, name: &str) -> Option<f64> {
    t.motion
        .markers
        .iter()
        .find(|m| m.tag.eq_ignore_ascii_case(name))
        .map(|m| t.frame_start(m.frame as usize))
}
