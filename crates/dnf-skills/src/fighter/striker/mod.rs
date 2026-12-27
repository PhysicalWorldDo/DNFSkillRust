//! Female Striker. Body attacks default to one collision check per update.
//! Narrow attack windows explicitly request finer checks.
use crate::{profile::*, registry::linked};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};
pub mod active;
mod air;
mod basic;
mod defense;
mod shared;
mod shift;
pub(crate) use defense::{incoming, setup, tick};
mod awakening;
mod combo;
mod ground;
mod kicks;
mod lightning;
mod practice;
mod punch;
mod tiger;

fn voice(key: &str) -> Command {
    Command::Voice(key.to_string())
}
fn speed(w: &World, bonus: f64) -> f64 {
    let factor = 1.0f32 + (bonus as f32) * 0.01;
    ((w.actor().speed * 10.).round() as f32 * factor).trunc() as f64 / 1000.
}
pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    match r.key.id {
        20 | 37 | 169 | 175 | 190 => defense::plan(w, r),
        8 | 9 | 12 => Ok(shared::plan(w, r)),
        17 | 58 | 83 => air::plan(w, r),
        19 | 80 | 86 | 102 => Ok(punch::plan(w, r)),
        71 | 82 => Ok(kicks::plan(w, r)),
        28 | 103 => combo::plan(w, r),
        48 | 124 => awakening::plan(w, r),
        68 | 123 => lightning::plan(w, r),
        47 => Ok(tiger::plan(w, r)),
        84 => Err("dashOnly"),
        2 | 4 | 5 | 6 | 13 => Ok(ground::plan(w, r)),
        _ => practice::plan(w, r).ok_or("unimplemented"),
    }
}
pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    if let Some(a) = shift::input(w, key) {
        return Some(a);
    }
    if r.key.id == 8 && key == "linked" {
        return Some(shared::projectile(w));
    }
    if let Some(action) = defense::input(w, key) {
        return Some(action);
    }
    if let Some(action) = basic::input(w, key) {
        return Some(action);
    }
    match key {
        "linked" => {
            let id = match r.key.id {
                17 | 58 => 83,
                19 if r.variant == 2 => return linked(w, 102, Some(2)).map(InputAction::Cast),
                19 => return Some(InputAction::Refuse("window")),
                102 => {
                    return linked(w, 80, Some(if r.variant == 2 { 0 } else { 1 }))
                        .map(InputAction::Cast);
                }
                237 | 245 => {
                    if w.held("down") {
                        13
                    } else {
                        6
                    }
                }
                34 => 71,
                241 => 48,
                124 => return Some(InputAction::Cast(awakening::link(w, w.held("down")))),
                39 => 13,
                70 => 6,
                91 => 80,
                _ => return None,
            };
            linked(w, id, Some(0)).map(InputAction::Cast)
        }
        _ => None,
    }
}
pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    shift::event(w, t, s, out);
    if matches!(t.skill(), 19 | 80 | 86 | 102) {
        punch::event(w, t, s, out);
    }
    if matches!(t.skill(), 71 | 82) {
        kicks::event(w, t, s, out);
    }
    if matches!(t.skill(), 28 | 103) {
        combo::event(w, t, s, out);
    }
    if matches!(t.skill(), 48 | 124) {
        awakening::event(w, t, s, out);
    }
    if matches!(t.skill(), 68 | 123) {
        lightning::event(w, t, s, out);
    }
    if matches!(t.skill(), 47) {
        tiger::event(w, t, s, out);
    }
    if matches!(t.skill(), 17 | 58 | 83) {
        air::event(w, t, s, out);
    }
    if matches!(t.skill(), 8 | 9 | 12) {
        shared::event(w, t, s, out);
    }
    if matches!(t.skill(), 0 | 169 | 190) {
        defense::event(w, t, s, out);
    }
    if matches!(t.skill(), 0 | 174 | 84) {
        basic::event(w, t, s, out);
    }
    if matches!(t.skill(), 2 | 4 | 5 | 6 | 13) {
        ground::event(w, t, s, out);
    }
}

pub(crate) fn init(w: &World) -> Vec<Command> {
    let r = w.selection();
    match (r.key.id, r.variant) {
        (91, 1) => vec![Command::Buff("superArmor", 30000.)],
        _ => defense::init(w),
    }
}

pub(crate) mod damage;
