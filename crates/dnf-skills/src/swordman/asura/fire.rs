//! Fire Wave EX persists at the original crack. Q may feed a second, paid skill into it.
use super::*;
use crate::common::group::multi;
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let thunder = learned(w, 230) > 0;
    let mut a = Stage::new(if thunder { 330 } else { 329 });
    if r.variant != 1 {
        a = a.frame(
            7,
            Effect::new(if thunder {
                "firewaveltcrackstart_front08"
            } else {
                "firewavecrackstart_front08"
            })
            .at(250., -1., 0.)
            .rate(1.)
            .scale(if r.variant == 2 { 1.5 } else { 1. }),
        );
    }
    vec![a]
}
pub(super) fn infuse(w: &World) -> InputAction {
    let Some(field) = w.objects().iter().find(|o| {
        o.track.object == Some(109073696)
            && o.track.value("exploded") == 0.
            && o.track.value("infusion") == 0.
    }) else {
        return InputAction::Refuse("field");
    };
    let mut ops = vec![Command::Object(
        field.track.origin.entity,
        vec![Command::Local("infusion", 1.)],
    )];
    if w.has("brand") {
        ops.push(brands(w, 1.));
    }
    InputAction::Apply(vec![Command::Parallel(
        linked(w, 22, Some(0)).unwrap(),
        ops,
    )])
}
fn finish(w: &World, t: &Track, p: dnf_sim::Pose, out: &mut Vec<Command>) {
    let r = t.request();
    let infusion = t.value("infusion") > 0.;
    let index = if infusion {
        2
    } else {
        (learned(w, 230) > 0) as usize
    };
    let (n, ms) = multi(w, r, "finish");
    let scale = if r.variant == 2 { 1.5 } else { 1. };
    let mut burst = Spawn::new(109073697, "finish")
        .from(p)
        .frame_boxes()
        .scale(scale)
        .motion(index)
        .pulses(n, ms);
    burst.stage.substep_while_idle = true;
    out.push(burst.into());
    if infusion {
        out.push(
            Effect::new("firewaveexvpfinishbottom_00")
                .depth(-3)
                .scale(scale)
                .rate(1.)
                .at(
                    (p.x - t.pose.x) * p.dir as f64,
                    p.y - t.pose.y,
                    p.z - t.pose.z,
                )
                .into(),
        );
    }
    if infusion
        && let Some(path) = w.library().object_motion(109073697, index)
        && let Some(m) = w.library().motion(r.key, path, 1.)
    {
        let delay = m
            .markers
            .iter()
            .find(|m| m.tag == "ActiveMultiHit")
            .map_or(0., |a| m.frame_start(a.frame as usize));
        out.push(
            Spawn::new(109126667, "attack")
                .from(p)
                .scale(scale)
                .delay(delay)
                .map_hit(|s| s.pause(0.))
                .source(linked(w, 22, Some(0)).unwrap())
                .into(),
        );
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let data = |i| field(record(r.key), i);
    let thunder = learned(w, 230) > 0;
    match (t.object, s) {
        (None, Signal::Frame(f)) => {
            if let Some(at) = t.marker(f, "CreateFireWaveExObject") {
                let mut p = t.pose;
                p.x += p.dir as f64 * at[0];
                p.y += at[1];
                p.z = at[2];
                if r.variant == 1 {
                    // Even instant detonation creates the rear crack. It
                    // starts at the end motion and has no field attack.
                    let mut back = Spawn::new(109073696, "")
                        .from(p)
                        .depth(-1)
                        .motion(if thunder { 6 } else { 3 })
                        .on(When::Enter, Command::Local("exploded", 1.));
                    back.stage.substep_while_idle = true;
                    out.push(back.into());
                    finish(w, t, p, out);
                } else {
                    let index = if thunder { 4 } else { 0 };
                    let n = multi(w, r, "attack").0;
                    let mut crack = Spawn::new(109073696, "attack")
                        .from(p)
                        .motion(index)
                        .depth(-1)
                        .scale(if r.variant == 2 { 1.5 } else { 1. })
                        .frame_boxes()
                        .pulses(n, (data(2) / (data(3) + 1.)).trunc())
                        .scene_clock();
                    crack.stage.substep_while_idle = true;
                    if r.variant == 2 {
                        let mut floor = Effect::new("firewaveexvpbottomloop_00")
                            .rate(1.)
                            .depth(-3)
                            .scale(1.5)
                            .attach();
                        floor.hold_last = true;
                        floor.life = Some(data(2));
                        crack = crack.on(When::Enter, floor);
                    }
                    out.push(crack.into());
                }
            }
        }
        (Some(109073696), Signal::Update) if t.value("exploded") == 0. => {
            if w.now() - t.start >= data(2) {
                out.extend([Command::Local("exploded", 1.), Command::Close]);
                tail(w, t, if thunder { 6 } else { 3 }, out);
                finish(w, t, t.pose, out);
            } else if t.elapsed >= t.motion.clock.duration_ms {
                tail(w, t, if thunder { 5 } else { 2 }, out);
                out.push(Command::ClockAt(t.elapsed - t.motion.clock.duration_ms));
            }
        }
        (Some(109073697), Signal::Enter) => {
            if let Some(m) = t.motion.markers.iter().find(|m| m.tag == "ActiveMultiHit") {
                out.push(Command::PulseStart(t.frame_start(m.frame as usize)));
            }
        }
        (Some(id), Signal::Contact(i)) => {
            blades::burn(t, i, out);
            if id == 109073696 {
                out.push(Command::Status(
                    i,
                    "slow",
                    data(8) + if r.variant == 2 { 4000. } else { 0. },
                ));
            }
        }
        _ => {}
    }
}
