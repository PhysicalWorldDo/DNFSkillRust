//! Independent remote attacks, their control effects and follow-up receivers.
use super::{
    spirit::{phase, spirit, strike},
    *,
};
use crate::common::{
    area::{gather, strongest},
    group::multi,
};

pub(super) fn summon(w: &World, r: Request) -> Vec<Command> {
    let v = r.variant;
    let d = |i| field(record(r.key), i);
    let speed = rate(w, r.key);
    let obj = match r.key.id {
        294 => Spawn::new(109037715, "")
            .at(d(3) + if v == 1 { 75. } else { 0. }, -1., 0.)
            .motion([0, 2, 3][v as usize])
            .scale(d(1) / 100.)
            .rate(speed),
        298 => {
            let target = strongest(w, d(0) * if v == 2 { 1.5 } else { 1. });
            let mut p = w.actor().pose;
            if let Some(i) = target {
                p.x = w.targets()[i].pose.x;
                p.y = w.targets()[i].pose.y;
            } else {
                p.x += p.dir as f64 * d(2);
            }
            p.z = d(1);
            Spawn::new(109037667, "")
                .from(p)
                .motion(if v == 2 { 2 } else { 0 })
                .rate(speed * if v == 1 { d(9) / 100. } else { 1. })
                .on(
                    When::Enter,
                    Command::Local("victim", target.map_or(-1., |i| i as f64)),
                )
        }
        301 => Spawn::new(109037668, "")
            .at(d(5) + if v == 1 { 600. } else { 0. }, -1., 0.)
            .motion(if v == 1 { 3 } else { 0 })
            .scale(d(0) / 100. * if v == 1 { 1.3 } else { 1. })
            .rate(speed * if v == 1 { 1.5 } else { 1. }),
        _ => unreachable!(),
    };
    let mut ops = vec![spirit(obj).into()];
    if (r.key.id, v) == (301, 2) {
        let old = if w.has("phantomWind") {
            w.var("windHaste")
        } else {
            0.
        };
        ops.extend([
            Command::Buff("phantomWind", d(17)),
            Command::Set("windHaste", (old + 5.).min(d(16) * 5.)),
        ]);
    }
    ops
}

fn circle(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let v = t.variant();
    let r = t.request();
    let name = t.motion.clock.path.rsplit('/').next().unwrap_or_default();
    match (t.object, s) {
        (Some(109037715), Signal::Frame(f)) => {
            let fx = if name == "vsspinningslashatt1_body.ani" && f == if v == 1 { 0 } else { 4 } {
                Some("vsspinningslashatt1_01")
            } else if name == "vsspinningslashfinish_body.ani" && f == 0 {
                Some("vsspinningslashfinish_06")
            } else {
                None
            };
            if let Some(n) = fx {
                out.push(Effect::new(n).at(0., 1., 0.).scale(t.scale).into());
            }
        }
        (Some(109037715), Signal::Enter) if v != 2 => {
            let mut h = strike(w, t, if v == 1 { 2 } else { 0 }, "attack1");
            if v == 1
                && let Some(first) = anchor(t, "start attack")
            {
                let end = t
                    .motion
                    .clock
                    .frames
                    .iter()
                    .find(|f| f.start_ms > first && f.attack_boxes.is_empty())
                    .map_or(t.limit, |f| f.start_ms);
                let n = multi(w, r, "attack1").0;
                h = h.pulses(n, (end - first) / n as f64);
                out.extend([Command::Install(h), Command::PulseStart(first)]);
            } else {
                out.push(Command::Install(h));
            }
        }
        (Some(109037715), Signal::Update) if t.value("stage") == 0. => {
            if v == 1
                && t.value("wind") == 0.
                && anchor(t, "start attack").is_some_and(|n| t.elapsed >= n)
            {
                let (n, ms) = multi(w, r, "darkwind");
                out.extend([
                    Command::Local("wind", 1.),
                    Spawn::new(109049802, "darkwind")
                        .from(t.pose)
                        .radius(225.)
                        .pulses(n, ms)
                        .into(),
                ]);
            }
            if t.elapsed < t.limit {
                return;
            }
            if v == 2 {
                phase(w, t, 4, t.rate, out);
                out.push(
                    Spawn::new(109129178, 2)
                        .from(t.pose)
                        .speed(510.)
                        .life(910.)
                        .into(),
                );
            } else {
                let dx = field(record(r.key), 4) - if v == 1 { 100. } else { 0. };
                out.extend([Command::Move([dx, 0., 0.]), Command::Rebase]);
                phase(w, t, 1, t.rate, out);
                out.push(Command::Install(strike(
                    w,
                    t,
                    if v == 1 { 3 } else { 1 },
                    "attack2",
                )));
            }
        }
        (Some(109049802), Signal::Update) => {
            gather(w, out, t.pose.x, t.pose.y, 275., 400.);
            if t.elapsed >= 480. + t.value("loop") && t.elapsed < t.limit {
                let duration = w
                    .library()
                    .motion(r.key, "vptornadoloopfront_00", 1.)
                    .map_or(960., |m| m.clock.duration_ms);
                out.extend([
                    Command::Local("loop", t.value("loop") + duration),
                    Effect::new("vptornadoloopfront_00").attach().into(),
                ]);
            }
        }
        (Some(109049802), Signal::Exit) => out.push(Effect::new("vptornadoendfront_01").into()),
        _ => {}
    }
}

fn spin(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object != Some(109037668) {
        return;
    }
    let r = t.request();
    let v = t.variant();
    let key = if v == 2 { "addwindattack" } else { "attack" };
    let d = |i| field(record(r.key), i);
    match s {
        Signal::Enter => out.push(Command::Install(strike(w, t, 0, key))),
        Signal::Frame(f) => {
            let part = t.value("stage") as usize;
            if part == 0 && f == 2 || part > 0 && f == 0 {
                let name = [
                    "windspiritvsaeffect_11",
                    "windspiritvsbeffect_00",
                    "windspiritvsceffect_00",
                ][part];
                out.push(Effect::new(name).at(0., 2., 0.).scale(t.scale).into());
            }
        }
        Signal::Update => {
            let stage = t.value("stage") as usize;
            gather(w, out, t.pose.x, t.pose.y, 240., 400.);
            if stage >= 2 {
                return;
            }
            let dx = t.pose.dir as f64 * d(6) * if v == 1 { -1. } else { 1. };
            let start = anchor(t, "move").unwrap_or(t.limit);
            if t.elapsed >= start {
                let u = if t.elapsed >= t.limit {
                    1.
                } else {
                    ((t.elapsed - start) / d(7).min(t.limit - start)).min(1.)
                };
                out.push(Command::Position([
                    t.from.x + (dx * u * (2. - u) + 0.5).floor(),
                    t.pose.y,
                    t.pose.z,
                ]));
            }
            if t.elapsed >= t.limit {
                out.extend([Command::Rebase, Command::Local("stage", (stage + 1) as f64)]);
                if let Some(p) = w
                    .library()
                    .object_motion(109037668, stage + 1 + if v == 1 { 3 } else { 0 })
                {
                    out.push(Command::ObjectMotion(p.into(), t.rate));
                }
            }
        }
        Signal::Contact(i) => {
            let (n, ms) = multi(w, r, key);
            for j in 1..n {
                let mut h = Strike::new(-1, key).pause(0.);
                h.sound = t.table.as_ref().and_then(|a| a.sound.clone());
                out.push(
                    Spawn::new(30582, "")
                        .strike(h)
                        .lock(i)
                        .hide()
                        .delay(ms * j as f64)
                        .life(65.)
                        .into(),
                );
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match t.skill() {
        294 => circle(w, t, s, out),
        301 => spin(w, t, s, out),
        298 => super::sudden::event(w, t, s, out),
        _ => {}
    }
}
