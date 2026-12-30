//! Lightning Strike and Arctic Burst VP2 share the movable targeting circle.
//! Each warning snapshots its position before the next aiming stage.
use super::*;

const CURSOR: u32 = 55;
const WARNING: &str = "passiveobject/common/animation/magictargetwarningterrible.ani";
const BOLT: &str = "passiveobject/character/mage/animation/elementalpotential/thunderstrike/epthunderstrike_lightning01.ani";

pub(super) fn prepare(p: &mut Plan) {
    for stage in &mut p.stages {
        stage.name = "lightningAim".into();
        stage.follow_shortcut = Some(p.request.key.id);
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let focused = t.variant() == 1;
    let aiming = t.index >= 2 && t.index % 2 == 0;
    let mut point = t.pose;
    point.x = t.value("lightningX");
    point.y = t.value("lightningY");
    match s {
        Signal::Enter if aiming || t.index == 1 => {
            if t.index == 1 {
                point = t.pose;
                if focused || t.skill() == 59 {
                    point.x += 200. * f64::from(point.dir);
                }
                out.extend([
                    Command::Local("lightningX", point.x),
                    Command::Local("lightningY", point.y),
                ]);
            }
            let mut cursor = Effect::new("character/mage/effect/animation/thunderstrikearea.ani")
                .depth(2)
                .scale(if focused { 1.2 } else { 1. });
            cursor.bound = true;
            cursor.hold_last = true;
            cursor.group = Some(CURSOR);
            out.push(Command::EffectAt(point, cursor));
        }
        Signal::Update if aiming || t.index == 1 => {
            let dt = w.dt() * 0.001 * if focused { 1.5 } else { 1. };
            point.x += dt * 550. * f64::from(w.x_axis());
            point.y += dt * 290. * f64::from(w.y_axis());
            out.extend([
                Command::Local("lightningX", point.x),
                Command::Local("lightningY", point.y),
                Command::PlaceLayers(CURSOR, point),
            ]);
            if aiming && t.frame >= 1 {
                out.push(Command::HoldPose);
            }
        }
        Signal::Button("jump") if aiming => out.push(Command::Finish),
        Signal::Button("X" | "A") if aiming => out.push(Command::Next),
        Signal::Enter if t.index == 3 && t.skill() == 59 => {
            out.push(
                Spawn::new(48012, "")
                    .path(WARNING)
                    .rate(2.)
                    .at(
                        (point.x - t.pose.x) * f64::from(t.pose.dir),
                        point.y - t.pose.y,
                        0.,
                    )
                    .life(500.)
                    .on(When::Exit, arctic::pillar())
                    .into(),
            );
        }
        Signal::Enter if t.index >= 3 => {
            let strike = Strike::new(
                "passiveobject/character/mage/attackinfo/elementalpotentialthundercalling.atk",
                "",
            )
            .pause(0.);
            // VP1 registers at the same time, then waits an additional
            // half second before the first frame and its native hit boxes.
            let mut bolt = Spawn::new(26355, "")
                .path(BOLT)
                .scale(if focused { 1.2 } else { 1.0026 })
                .delay(if focused { 500. } else { 0. })
                .life(840.)
                .strike(strike);
            if focused {
                bolt.stage.name = "delayedLightning".into();
            }
            let warning = Spawn::new(48012, "")
                .path(WARNING)
                .rate(2.)
                .at(
                    (point.x - t.pose.x) * f64::from(t.pose.dir),
                    point.y - t.pose.y,
                    0.,
                )
                .life(500.)
                .on(When::Exit, bolt);
            out.push(warning.into());
        }
        _ => {}
    }
}
