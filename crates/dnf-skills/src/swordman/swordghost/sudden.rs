use super::*;
const STRIKE: u32 = 109037667;
const MARK: u32 = 109049801;
fn mark(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let i = t.value("victim") as usize;
    let target = &w.targets()[i];
    let status = target.statuses.get("overpower");
    let b = target.hurt();
    let fx = |name: &str| {
        let mut e = Effect::new(name)
            .at(0., 1., (b[2] + b[5] / 2.).round())
            .rate(1.);
        e.target = Some(i);
        e.follow = name != "holdend_00";
        e
    };
    match s {
        Signal::Update if target.hp == 0 || status.is_none_or(|ms| *ms != t.start + t.limit) => {
            out.push(Command::Next)
        }
        Signal::Enter => {
            let life = w
                .library()
                .motion(t.request().key, "holdstart_00", 1.)
                .map_or(f64::INFINITY, |m| m.clock.duration_ms);
            out.extend([fx("holdstart_00").into(), Command::Local("loop", life)]);
        }
        Signal::Update if t.elapsed >= t.value("loop") => {
            out.extend([fx("holdloop").into(), Command::Local("loop", f64::INFINITY)])
        }
        Signal::Exit if w.actor().hp > 0 && target.hp > 0 && status.is_none() => {
            out.push(fx("holdend_00").into())
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.stage.name == "holdMark" {
        return mark(w, t, s, out);
    }
    match (t.object, s) {
        (Some(STRIKE), Signal::Frame(1)) if t.value("stage") == 0. => out.push(
            Effect::new("targetfloor_00")
                .at(0., 0., -t.pose.z)
                .rate(1.)
                .depth(-3)
                .into(),
        ),
        (Some(STRIKE), Signal::Update) if t.value("stage") == 0. && t.elapsed >= t.limit => {
            let mut p = t.pose;
            p.z = 0.;
            out.extend([
                Command::Position([p.x, p.y, 0.]),
                Command::Rebase,
                Command::Defer,
            ]);
            let wide = t.variant() == 2;
            spirit::phase(w, t, if wide { 3 } else { 1 }, t.rate, out);
            let mut h = spirit::strike(w, t, if wide { 2 } else { 1 }, "attack");
            if wide {
                h.scale = 1.3;
            }
            out.push(Command::Install(h));
            if t.variant() == 1 {
                let mut status = Strike::new("", "").pause(0.);
                status.sound = Some(String::new());
                out.push(
                    Spawn::new(MARK, "")
                        .from(p)
                        .strike(status)
                        .on(When::Enter, Command::Local("victim", t.value("victim")))
                        .into(),
                );
            }
        }
        (Some(STRIKE), Signal::Update) if t.value("stage") > 0. && t.value("landed") == 0. => {
            let scale = if t.variant() == 2 { 1.3 } else { 1. };
            out.extend([
                Command::Local("landed", 1.),
                Effect::new("attackfront_00")
                    .rate(1.)
                    .scale(scale)
                    .at(0., 1., 0.)
                    .into(),
                Effect::new("attackback_00")
                    .rate(1.)
                    .scale(scale)
                    .behind()
                    .at(0., -1., 0.)
                    .into(),
                Effect::new("attackfloor_00")
                    .rate(1.)
                    .scale(scale)
                    .depth(-3)
                    .into(),
            ]);
        }
        (Some(MARK), Signal::Contact(i))
            if t.value("victim") == i as f64 && !w.targets()[i].control_immune =>
        {
            if w.objects().iter().any(|o| {
                o.track.object == Some(STRIKE)
                    && o.track.origin.cast == t.origin.cast
                    && o.track.targets.contains(&i)
            }) {
                let ms = field(record(t.request().key), 13);
                out.extend([
                    Command::Status(i, "overpower", ms),
                    Stage::timer("holdMark", ms)
                        .enter(Command::Local("victim", i as f64))
                        .timeline(),
                ]);
            }
        }
        _ => {}
    }
}
