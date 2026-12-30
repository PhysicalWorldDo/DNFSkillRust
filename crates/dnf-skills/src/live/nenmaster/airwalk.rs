//! The stomp changes the airborne motion without resetting vertical speed.
//! Contact alone starts a new arc. Seeking a jump frame only changes the pose.
use super::*;
const JUMP: &str = "character/fighter/animation/jump.ani";
use crate::fighter::jump::{GRAVITY, LIFT, REBOUND, height};

pub(super) fn jump(w: &World) -> InputAction {
    let mut r = w.selection();
    r.key.id = 0;
    r.level = 0;
    let stage = Stage::new(JUMP).rate(1.).manual_media();
    let mut p = Plan::new(r, "airWalkJump", 1., vec![stage]);
    p.free = true;
    InputAction::Play(p)
}

pub(in crate::live) fn prepare(w: &World, p: &mut Plan) {
    let jump = w
        .active()
        .filter(|a| a.skill() == 0 && a.stage.name == "airWalkJump");
    p.interrupt = jump.is_some();
    p.cost.on_end = true;
    let (at, z, v) = jump.map_or((w.now(), w.actor().pose.z, 0.), |j| {
        (j.start + 100., 0., LIFT)
    });
    for (k, value) in [("liftAt", at), ("liftZ", z), ("liftSpeed", v)] {
        p.stages[0]
            .cues
            .push((When::Enter, Command::Local(k, value)));
    }
}

pub(in crate::live) fn event(
    w: &World,
    t: &Track,
    signal: Signal<'_>,
    out: &mut Vec<Command>,
) -> bool {
    let key = t.request().key;
    let jump = key.id == 0 && t.stage.name == "airWalkJump";
    if t.origin.entity != 0
        || key.job != 1
        || !(key.branch == 1 || matches!(key.branch, 3 | 4) && jump)
    {
        return false;
    }
    if !jump && key.id != 17 {
        return false;
    }
    let stomping = !jump && t.index == 0;
    match signal {
        Signal::Enter if !jump && !stomping => {
            if t.pose.z == 0. {
                out.push(Command::Seek(13));
            } else if t.value("bounced") > 0. {
                out.extend([
                    Command::Local("bounceAt", w.now()),
                    Command::Local("bounceZ", t.pose.z),
                    Command::Seek(1),
                ]);
            } else {
                out.push(Command::Seek(12));
            }
        }
        Signal::Button("A") if !jump && !stomping && t.frame < 13 && t.value("second") == 0. => {
            out.extend([
                Command::Local("second", 1.),
                Command::Local("bounced", 0.),
                Command::Goto(0),
            ]);
        }
        Signal::Contact(i) if stomping => {
            let mut fx = Effect::new("character/fighter/effect/animation/stomp/hit.ani").rate(1.);
            fx.target = Some(i);
            out.extend([fx.into(), Command::Local("bounced", 1.), Command::Next]);
        }
        Signal::Update => {
            let (at, z0, v) = if jump {
                (t.start + 100., 0., LIFT)
            } else if t.value("bounceAt") > 0. {
                (t.value("bounceAt"), t.value("bounceZ"), REBOUND)
            } else {
                (t.value("liftAt"), t.value("liftZ"), t.value("liftSpeed"))
            };
            let sec = (w.now() - at) / 1000.;
            if sec <= 0. || t.frame >= 13 {
                return true;
            }
            let z = height(z0, v, sec);
            let mut x = t.pose.x;
            if jump && key.branch == 4 {
                x += w.x_axis() as f64 * 0.2 * w.dt();
            }
            out.push(Command::Position([x, t.pose.y, z]));
            if z == 0. && sec * GRAVITY >= v {
                if stomping {
                    out.push(Command::Next);
                } else {
                    out.push(Command::Seek(13));
                }
            } else if !stomping && sec * GRAVITY >= v && t.frame < 7 {
                out.push(Command::Seek(7));
            }
        }
        _ => {}
    }
    true
}
