//! Wave brands, persistent auras and elemental sword releases.
mod aura;
mod awakening;
mod blades;
mod cloud;
pub(crate) mod eye;
mod fire;
mod ice;
mod lightning;
mod orbit;
mod projectile;
mod rift;
use crate::{profile::*, registry::linked};
pub(crate) use aura::{init, tick};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

pub(crate) fn supports(id: u32) -> bool {
    matches!(
        id,
        241 | 62
            | 74
            | 88
            | 99
            | 100
            | 57
            | 234
            | 243
            | 335
            | 338
            | 2
            | 50
            | 21
            | 22
            | 32
            | 47
            | 52
    )
}
pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let ms = record(r.key).manifest["castTime"][0].as_f64().unwrap_or(0.) / rate(w, r.key);
    Ok(match r.key.id {
        62 | 88 if !w.has("wave") => return Err("wave"),
        241 => cloud::plan(w, r),
        62 => rift::plan(r),
        74 => orbit::plan(w, r)?,
        88 => vec![
            Stage::new(89),
            Stage::new(90)
                .exit(Command::Set("eyeCycle", 0.))
                .exit(Stage::timer("waveEye", 40000.).timeline()),
        ],
        99 => fire::plan(w, r),
        100 => ice::plan(r, ms),
        57 | 234 => lightning::plan(w, r),
        243 | 335 | 338 => awakening::plan(w, r),
        2 | 50 => projectile::plan(w, r, ms)?,
        47 => vec![
            Stage::new(130).ms(ms),
            // Wave Mark exits Summon2 during its last cel, after the
            // skill's 500 ms recovery scaled by casting speed.
            Stage::new("summon2").ms(field(record(r.key), 0) / rate(w, r.key)),
        ],
        52 => vec![Stage::new("buff")],
        _ => blades::plan(w, r, ms),
    })
}
pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match t.skill() {
        241 => cloud::event(w, t, s, out),
        62 => rift::event(w, t, s, out),
        74 => orbit::event(w, t, s, out),
        88 => eye::event(w, t, s, out),
        99 => fire::event(w, t, s, out),
        100 => ice::event(w, t, s, out),
        57 | 234 => lightning::event(w, t, s, out),
        243 | 335 | 338 => awakening::event(w, t, s, out),
        2 | 50 => projectile::event(w, t, s, out),
        47 | 52 => aura::event(w, t, s, out),
        21 | 22 | 32 => blades::event(w, t, s, out),
        _ => {}
    }
}
pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    let primary = record(r.key)
        .controls()
        .demonstration(r.variant)
        .unwrap_or(r.key.id);
    match (primary, key) {
        (62, "A") if w.timer("rift").is_some() => {
            Some(InputAction::Apply(vec![Command::EndTimer("rift")]))
        }
        (241, "A") if w.timer("vajra").is_some() => {
            Some(InputAction::Apply(vec![Command::EndTimer("vajra")]))
        }
        (62, "linked") => Some(rift::link(w)),
        (88, "A") if w.timer("waveEye").is_some() => {
            Some(InputAction::Apply(vec![Command::EndTimer("waveEye")]))
        }
        (88, "linked") if w.timer("waveEye").is_some() => Some(eye::next(w)),
        (100, "A") if w.selection().variant == 1 && w.timer("icePillars").is_some() => {
            Some(InputAction::Apply(vec![Command::EndTimer("icePillars")]))
        }
        (99, "linked") if w.selection().variant == 2 => Some(fire::infuse(w)),
        (234, "linked") if w.selection().variant != 2 => Some(InputAction::Refuse("variant")),
        (52, "A") | (241, "linked") if w.flag("waveAttack") => {
            Some(InputAction::Apply(vec![Command::Set("waveAttack", 0.)]))
        }
        _ => None,
    }
}
fn level(w: &World, id: u32, col: usize) -> f64 {
    row(
        record(w.selection().key.profession().skill(id)),
        learned(w, id),
        col,
    )
}
fn brands(w: &World, amount: f64) -> Command {
    Command::Set("brands", (w.var("brands") + amount).clamp(0., 5.))
}
fn consume(w: &World, out: &mut Vec<Command>) {
    out.extend([
        Command::Set("brands", 0.),
        Command::Set(
            "nextBrand",
            w.now()
                + if w.has("brand") {
                    level(w, 47, 2)
                } else {
                    7000.
                },
        ),
    ]);
}
fn tail(w: &World, t: &Track, n: usize, out: &mut Vec<Command>) {
    if let Some(path) = w.library().object_motion(t.object.unwrap(), n) {
        out.extend([
            Command::Local("tail", 1.),
            Command::ObjectMotion(path.to_string(), 1.),
        ]);
    }
}
