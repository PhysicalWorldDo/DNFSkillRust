use super::*;
use crate::common::area::{gather, strongest};
use dnf_sim::world::edge;

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let v = r.variant;
    let prev = spirit::active(w);
    let d = |i| field(record(r.key), i);
    if r.key.id == 303 {
        let mut start = Spawn::new(109037706, "").at(-d(1), d(2), 0.);
        start.face = Some(-w.actor().pose.dir);
        if let Some(o) = prev {
            start = start.from(o.pose).at(0., 0., 0.);
        }
        let range = d(0) + if prev.is_some() { d(4) } else { 0. };
        return vec![
            spirit::recall(w, Stage::new(248).rate(1.).invincible())
                .enter(start)
                .enter(Command::Local("range", range))
                .frame(4, Effect::new("startblacksmokeground_00").depth(-2))
                .frame(4, Effect::new("startgroundbs_00").depth(-3))
                .frame(8, Effect::new("blackbgstart_00").depth(-2)),
            Stage::new(249)
                .rate(1.)
                .invincible()
                .hit(154, 1)
                .frame(0, Effect::new("ground_01").depth(-3))
                .frame(0, Effect::new("screen_03").depth(2))
                .frame(0, Effect::new("attack_00")),
        ];
    }
    if v == 2 {
        let speed = (1000. + (rate(w, r.key) - 1.) * d(36) * 10.).trunc() / 1000.;
        return vec![
            spirit::recall(w, Stage::new(400).rate(speed))
                .frame(0, Effect::new("vphellslashswordfront_00").at(200., 0., 0.))
                .frame(
                    0,
                    Effect::new("vphellslashswordback_02")
                        .at(200., -1., 0.)
                        .behind(),
                )
                .frame(0, Effect::new("vphellslashstartback_00").behind())
                .enter(Spawn::new(109129189, "").rate(speed)),
            Stage::new(401).rate(speed).dx(d(19)),
            Stage::new(402).rate(speed),
        ];
    }
    let scale = if v == 1 { 1.3 } else { 1. };
    let mut charm = Spawn::new(109037669, "attack")
        .x(90.)
        .radius(235.)
        .scale(scale);
    if let Some(o) = prev {
        charm = charm
            .from(o.pose)
            .x(0.)
            .on(When::Enter, Command::Local("return", 1.));
    }
    let mut start = spirit::recall(w, Stage::new(238))
        .enter(charm)
        .frame(5, Effect::new("soulsword_01").at(167., 0., 0.))
        .frame(
            5,
            Effect::new("soulswordforeground_00")
                .at(167., 0., 0.)
                .depth(2),
        );
    let mut end = Stage::new(if v == 1 { 277 } else { 250 })
        .hit(if v == 1 { 180 } else { 153 }, "bsfinish")
        .scale(scale)
        .enter(
            Spawn::new(109037704, "vsfinish")
                .x(110.)
                .radius(205.)
                .scale(scale),
        );
    if v == 1 {
        start = start.invincible();
        end = end.invincible().enter(
            Spawn::new(109037704, "addfinish")
                .motion(1)
                .x(115.)
                .radius(220.)
                .delay(580.),
        );
    }
    vec![start, end]
}
fn hidden(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let target = (t.value("target") as usize).checked_sub(1);
    match (t.object, t.index, s) {
        (Some(109037706), _, Signal::Frame(4)) => {
            let mut e = Effect::new("startgroundvs_00").depth(-3);
            e.face = Some(-t.pose.dir);
            out.push(e.into());
        }
        (Some(109037707), _, Signal::Frame(0)) => {
            out.extend([
                Effect::new("vsmoveend_01_white").rate(1.1).attach().into(),
                Effect::new("vengeancespirit_auraloop").attach().into(),
            ]);
        }
        (None, 0, Signal::Exit) => {
            if let Some(i) = strongest(w, t.value("range")) {
                let p = w.targets()[i].pose;
                out.extend([
                    Command::Local("target", (i + 1) as f64),
                    Command::Position([p.x, p.y + 1., 0.]),
                ]);
            }
        }
        (None, 1, Signal::Frame(f)) => {
            for (name, key, slot) in [
                ("set 2nd", "attack2", 155),
                ("set 3rd", "attack3", 156),
                ("set finish", "finish", 157),
            ] {
                if marker(t, f, name).is_some() {
                    out.push(Command::Install(Strike::new(slot, key)));
                }
            }
            if marker(t, f, "release").is_some()
                && let Some(i) = target
                && t.value("held") > 0.
            {
                out.extend([Command::Release(i), Command::Local("held", 0.)]);
            }
            if let Some(pos) = marker(t, f, "create vs end") {
                out.push(
                    Spawn::new(109037707, "")
                        .at(pos[0], pos[1], pos[2])
                        .rate(1.1)
                        .into(),
                );
            }
        }
        (None, 1, Signal::Contact(i))
            if target == Some(i)
                && t.value("held") == 0.
                && t.strike().is_some_and(|h| h.key != "finish")
                && !w.targets()[i].control_immune =>
        {
            out.extend([
                Command::Local("held", 1.),
                Command::Status(
                    i,
                    "overpower",
                    anchor(t, "release").unwrap_or(t.limit) - t.elapsed,
                ),
            ]);
        }
        (None, 1, Signal::Exit | Signal::Interrupt) => {
            if t.value("held") > 0.
                && let Some(i) = target
            {
                out.push(Command::Release(i));
            }
            if matches!(s, Signal::Exit) {
                out.extend([
                    Command::Position([t.from.x - t.pose.dir as f64 * 155., t.pose.y, 0.]),
                    Command::Face(-t.pose.dir),
                ]);
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 303 {
        return hidden(w, t, s, out);
    }
    match (t.object, s) {
        (None, Signal::Update) if t.index == 0 && t.variant() != 2 => gather(
            w,
            out,
            t.pose.x + 100. * t.pose.dir as f64,
            t.pose.y,
            if t.variant() == 1 { 377. } else { 290. },
            400.,
        ),
        (Some(109037669), Signal::Enter) => {
            out.push(Effect::new("vsattack01_floor_00").depth(-3).into())
        }
        (Some(109037669), Signal::Update) if t.value("return") > 0. => {
            let u = t.fraction().min(1.);
            let p = w.actor().pose;
            out.push(Command::Position([
                t.from.x + (p.x - t.from.x) * u,
                t.from.y + (p.y - t.from.y) * u,
                t.from.z,
            ]));
        }
        (Some(109037669), Signal::Contact(i)) => out.push(Command::Status(i, "overpower", 1600.)),
        (Some(109129189), Signal::Update) if t.value("stage") == 0. && t.elapsed >= t.limit => {
            spirit::phase(w, t, 1, t.rate, out)
        }
        (Some(109129189), Signal::Update) if t.value("stage") == 1. => {
            let u = t.fraction().min(1.);
            let mut p = t.from;
            p.x = edge(p.x + p.dir as f64 * field(record(t.request().key), 19) * u * (2. - u));
            out.push(Command::Position([p.x, p.y, p.z]));
            if t.elapsed >= t.limit {
                out.push(Command::Rebase);
                spirit::phase(w, t, 2, t.rate, out);
                out.push(
                    Spawn::new(109129190, "rpfinish")
                        .from(p)
                        .rate(t.rate)
                        .into(),
                );
            }
        }
        _ => {}
    }
}
