use super::*;
use crate::common::area::gather;
const RIFT: u32 = 109073694;

pub(super) fn plan(r: Request) -> Vec<Stage> {
    let mut plan = if r.variant == 1 {
        vec![Stage::new(423)]
    } else {
        vec![
            Stage::new(324),
            Stage::new(325).ms(f64::INFINITY),
            Stage::new(326),
        ]
    };
    if r.variant == 2 {
        for stage in &mut plan {
            stage.reduction = 0.9;
        }
    }
    plan
}
pub(super) fn link(w: &World) -> InputAction {
    if w.timer("rift").is_none() || w.active().is_none_or(|a| a.skill() != 62) {
        return InputAction::Refuse("rift");
    }
    let id = match (w.selection().variant, w.y_axis()) {
        (1, 1) => 21,
        (1, -1) => 22,
        _ => 74,
    };
    if id == 74 && w.flag("pvp") {
        return InputAction::Refuse("pvp");
    }
    InputAction::Cast(linked(w, id, None).unwrap())
}
fn create(w: &World, t: &Track, at: &[f64], out: &mut Vec<Command>) {
    let v = t.variant();
    let data = |i| field(record(t.request().key), i);
    if v == 2 && w.var("brands") >= 5. && learned(w, 92) > 0 {
        consume(w, out);
        out.extend([
            Command::Set("nextEye", w.now()),
            Command::Buff("eyeWave", data(11)),
            Command::Set("eyeReduction", data(10) / 1000.),
        ]);
    }
    let scale = data(0) / 100. * if v == 1 { 1.2 } else { 1. };
    let (x, y, z) = (at[0], at[1], at[2]);
    // VP1's independent countdown starts when the rift appears. The other
    // forms only start counting once the actor enters the channel.
    let duration = if v == 1 {
        data(7)
    } else {
        t.limit - t.elapsed + data(4)
    };
    let mut rift = Spawn::new(RIFT, "").at(x, y, z).scale(scale);
    rift.stage.substep_while_idle = v == 1;
    out.extend([
        Effect::new("standalonewavenewfrontstart_00")
            .at(x, y + 1., z)
            .scale(scale)
            .rate(1.)
            .into(),
        Effect::new("standalonewavenewbottomstart_00")
            .at(x, y, 0.)
            .depth(-3)
            .scale(scale)
            .rate(1.)
            .into(),
        rift.into(),
        Stage::timer("rift", duration).timeline(),
    ]);
}
fn timer(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let Some(o) = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(RIFT) && o.track.origin.cast == t.origin.cast)
    else {
        return;
    };
    let b = &o.track;
    match s {
        Signal::Update if b.value("pull") > 0. || b.value("tail") > 0. => {
            let m = record(t.request().key);
            gather(
                w,
                out,
                b.pose.x,
                b.pose.y,
                field(m, 1) * b.scale,
                field(m, 2),
            );
        }
        Signal::Exit => {
            if w.actor().hp == 0 {
                out.push(Command::RemoveEntity(b.origin.entity));
                return;
            }
            let mut ops = vec![Command::Local("exploding", 1.)];
            tail(w, b, if learned(w, 230) > 0 { 4 } else { 2 }, &mut ops);
            let slot = w.library().object_attack(RIFT, 0).unwrap_or_default();
            ops.push(Command::Install(Strike::new(slot, "attack").pause(0.)));
            out.push(Command::Object(b.origin.entity, ops));
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.stage.name == "rift" {
        return timer(w, t, s, out);
    }
    match (t.object, t.index, s) {
        (None, 0, Signal::Frame(f)) => {
            if let Some(at) = t.marker(f, "CreateStandAloneWaveObject") {
                create(w, t, at, out);
            }
            if t.marker(f, "AbleInputEnd").is_some() {
                out.push(Command::Local("armed", 1.));
                if t.value("queued") > 0. {
                    out.push(Command::EndTimer("rift"));
                }
            }
        }
        (None, 0 | 1, Signal::Button("X")) if t.variant() != 1 => {
            if t.index == 0 && t.value("armed") == 0. {
                out.push(Command::Local("queued", 1.));
            } else {
                out.push(Command::EndTimer("rift"));
            }
        }
        (None, 0, Signal::Button("A")) if t.value("armed") == 0. => {
            out.push(Command::Local("queued", 1.))
        }
        (None, 0, Signal::Exit) if t.variant() == 1 && t.value("queued") > 0. => {
            out.push(Command::EndTimer("rift"))
        }
        (None, 0, Signal::Update)
            if t.variant() != 1 && t.value("armed") > 0. && w.timer("rift").is_none() =>
        {
            out.extend([Command::Goto(2), Command::Next])
        }
        (None, 1, Signal::Update) => {
            if w.timer("rift").is_none() {
                out.push(Command::Next);
            } else if t.elapsed >= t.motion.clock.duration_ms {
                out.extend([
                    Command::Seek(0),
                    Command::ClockAt(t.elapsed - t.motion.clock.duration_ms),
                ]);
            }
        }
        (Some(RIFT), _, Signal::Frame(f)) => {
            if t.marker(f, "Attraction").is_some() {
                out.push(Command::Local("pull", 1.));
            }
        }
        (Some(RIFT), _, Signal::Update) if t.value("exploding") > 0. && t.value("ended") == 0. => {
            out.push(Command::Local("ended", 1.));
            out.push(
                Effect::new("standalonewavenewbottomend_00")
                    .depth(-3)
                    .at(0., 0., -t.pose.z)
                    .scale(t.scale)
                    .into(),
            );
        }
        (Some(RIFT), _, Signal::Update)
            if t.value("exploding") == 0. && t.elapsed >= t.motion.clock.duration_ms =>
        {
            if t.value("tail") == 0. {
                tail(w, t, if learned(w, 230) > 0 { 3 } else { 1 }, out);
                out.push(
                    Effect::new("standalonewavenewbottomloop_00")
                        .depth(-3)
                        .at(0., 0., -t.pose.z)
                        .scale(t.scale)
                        .attach()
                        .into(),
                );
            } else {
                out.push(Command::Seek(0));
            }
            out.push(Command::ClockAt(t.elapsed - t.motion.clock.duration_ms));
        }
        _ => {}
    }
}
