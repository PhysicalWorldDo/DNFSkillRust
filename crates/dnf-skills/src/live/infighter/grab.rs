//! Grab Blow. The successful ANI owns the victim's grip points. Its
//! targeted hits do not repeat the opening grab test or select a new body.
use super::{ATTACK, BODY, Command, Effect, FX, Plan, Signal, Stage, Strike, Track, World};
use crate::profile::{field, record};

const GRAB: &str = "infighterGrab";

pub(super) fn prepare(plan: &mut Plan) {
    // The first two clips are the common opening and failed recovery.
    // GOB201/202: 19 × 35 ms after the opening, with no extra hit stop.
    plan.stages.push(
        Stage::new(format!("{BODY}grabblowattack_body.ani"))
            .rate(1.67)
            .invincible()
            .manual_media()
            .frame(
                6,
                Effect::new(format!("{FX}grabblow/atgrabblowattack_05.ani")),
            )
            .frame(
                12,
                Effect::new(format!("{FX}grabblow/atgrabblowattack_08.ani")),
            ),
    );
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let held = (t.value(GRAB) as usize).checked_sub(1);
    let dir = f64::from(t.from.dir);
    let at = |x, y, z| [t.from.x + dir * x, t.from.y + y, t.from.z + z];
    match (t.index, s) {
        (0, Signal::Contact(i)) if held.is_none() && w.targets()[i].grabbable() => {
            // TryGrab has weapon damage disabled. Only the pull pays the
            // first part. The temporary hold bridges the stage hand-off.
            let pull = record(t.request().key).manifest["const"][0]
                .as_f64()
                .unwrap();
            out.extend([
                // GOB201 shows the spark at the fist before the pull. The
                // original ANI already places it out in front of the actor.
                // BAG191 registers the probe without playing this effect.
                Command::Effect(Effect::new(format!(
                    "{FX}grabblow/atgrabblowgrabeffect_00.ani"
                ))),
                Command::Local(GRAB, (i + 1) as f64),
                Command::Invincible(true),
                Command::Status(i, "grab", t.limit - t.elapsed + w.dt()),
                Command::MoveTarget(i, at(pull, 0., 0.)),
                Command::Direct(i, "attack1".into()),
            ]);
        }
        (0, Signal::Exit) if held.is_some() => out.push(Command::Goto(2)),
        (1, Signal::Exit) => out.push(Command::StopAfter),
        (2, Signal::Frame(frame)) => {
            let Some(i) = held else { return };
            let target = &w.targets()[i];
            if frame == 0 {
                out.push(Command::Status(i, "grab", t.limit));
            }
            if t.marker(frame, "secondHit").is_some() {
                // The throwing pose releases the previous grip before
                // the actor steps. The new, lower grip is no longer used.
                let skill = record(t.request().key);
                if target.grabbable() {
                    out.push(Command::Targeted(
                        i,
                        Strike::new(format!("{ATTACK}grabblowfinish.atk"), "attack3").pause(0.),
                    ));
                }
                out.extend([
                    Command::Release(i),
                    Command::Launch(i, [dir * field(skill, 0), 0., field(skill, 1)]),
                    Command::Local(GRAB, 0.),
                ]);
                if t.marker(frame, "moveX").is_some() {
                    let step = skill.manifest["const"][2].as_f64().unwrap();
                    out.push(Command::Position(at(step, 0., 0.)));
                }
                return;
            }
            if !target.grabbable() {
                return;
            }
            if let Some(&[dx, dy, z]) = t.marker(frame, "grab pos") {
                let pivot = target.goblin_grip_height().unwrap_or_else(|| {
                    // No measured grip on a generic mobile bag. Preserve
                    // its opening height and apply relative marker deltas.
                    t.marker(0, "grab pos").unwrap()[2]
                });
                out.push(Command::MoveTarget(i, at(dx, dy, z - pivot)));
            }
            if t.marker(frame, "firstHit").is_some() {
                out.push(Command::Targeted(
                    i,
                    Strike::new(format!("{ATTACK}grabblowattack.atk"), "attack2").pause(0.),
                ));
            }
        }
        (_, Signal::Interrupt) | (2, Signal::Exit) => {
            if let Some(i) = held {
                out.push(Command::Release(i));
            }
        }
        _ => {}
    }
}
