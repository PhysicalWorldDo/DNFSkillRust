use super::*;
use dnf_sim::{Pose, world::edge};
fn cross(w: &World, r: Request, p: Pose, back: bool) -> Spawn {
    let m = record(r.key);
    let mut o = Spawn::new(if back { 26810 } else { 26809 }, "")
        .from(p)
        .at(
            field(m, if back { 0 } else { 1 }) * if back { -1. } else { 1. },
            field(m, 2),
            0.,
        )
        .rate(rate(w, r.key))
        .on(
            When::Enter,
            Command::Local(
                "goal",
                if back {
                    p.x
                } else {
                    edge(p.x + p.dir as f64 * field(m, 0))
                },
            ),
        );
    if back {
        o.face = Some(-p.dir);
    }
    o
}
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let p = w.actor().pose;
    let data = |i| field(record(r.key), i);
    if r.key.id == 297 {
        // Both starting layers are 50 px to screen right in either facing.
        let cast_x = 50. * p.dir as f64;
        let centre = 100. + 20. * p.dir as f64;
        return vec![
            spirit::recall(w, Stage::new(255).rate(1.))
                .enter(Effect::new("castfloor_05").depth(-3).at(0., -1., 0.))
                .enter(Effect::new("castforeground_06").at(cast_x, 25., 0.))
                .enter(Effect::new("castbackground_10").behind().at(cast_x, -35., 0.)),
            Stage::new(256)
                .rate(1.)
                .invincible()
                .strike(Strike::new(132, "attack").pulses(data(0) as u32, data(1)))
                .frame(0, Effect::new("endattacktrace_04").attach())
                .frame(0, Effect::new("endfloor_00").depth(-3).at(110., -1., 0.))
                .frame(0, Effect::new("endforeground_06").at(centre, 25., 0.))
                .frame(
                    0,
                    Effect::new("endbackground_01")
                        .behind()
                        .at(centre, -35., 0.),
                )
                .frame(4, Effect::new("endattack_03").at(0., 1., 0.)),
        ];
    }
    let cue = Effect::new("spritcrossslashbsstartmove")
        .rate(1.)
        .at(0., 1., 0.);
    let first = if let Some(ghost) = spirit::active(w) {
        // A separated spirit trades places with the caster. Its draw lane
        // includes a depth offset that must not move the actor up a lane.
        let pos = ghost.pose;
        let target = [pos.x, pos.y + ghost.value("depth"), 0.];
        spirit::recall(
            w,
            Stage::new(236)
                .frame(3, cue)
                .enter(Command::Local("merged", 1.)),
        )
        .enter(cross(w, r, p, true).from(pos).at(0., 0., 0.))
        .exit(Command::Position(target))
    } else {
        Stage::new(235)
            .frame(13, cue)
            .enter(cross(w, r, p, false))
            .exit(Command::Move([data(0), 0., 0.]))
    };
    vec![
        first,
        Stage::new(237)
            .hit(152, 2)
            .frame(0, Effect::new("bsattacka1_01").rate(1.).at(0., 1., 0.))
            .frame(
                0,
                Effect::new("crossspark_00")
                    .rate(1.)
                    .depth(2)
                    .at(-200., 2., 0.),
            ),
    ]
}
fn crossing(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let d = |i| field(record(r.key), i);
    match (t.object, t.index, s) {
        (Some(id), _, Signal::Update) if t.elapsed >= t.limit => {
            if t.value("stage") == 0. {
                out.extend([
                    Command::Position([t.value("goal"), t.pose.y, t.pose.z]),
                    Command::Rebase,
                    Command::Local("opened", w.now() + 30.),
                ]);
                spirit::phase(w, t, 1, t.rate, out);
            } else if id == 26809
                && let Some(a) = w.active()
                && a.origin.cast == t.origin.cast
                && a.index == 0
            {
                out.push(cross(w, r, a.from, true).into());
            }
        }
        (Some(id), _, Signal::Frame(0)) if t.value("stage") > 0. => {
            let name = if id == 26809 {
                "vsattacka1_03"
            } else {
                "vsattackb1_00"
            };
            out.push(Effect::new(name).at(0., 1., 0.).into());
        }
        (None, 0, Signal::Update) if t.strike().is_none() && t.value("merged") == 0. => {
            if w.objects().iter().any(|o| {
                o.track.object == Some(26809)
                    && o.track.origin.cast == t.origin.cast
                    && o.track.value("opened") > 0.
                    && w.now() >= o.track.value("opened")
            }) {
                out.push(Command::Install(Strike::new(151, 1).area([
                    0.,
                    -d(3) / 2.,
                    0.,
                    d(6),
                    d(3),
                    d(4),
                ])));
            }
        }
        (None, 1, Signal::Frame(1)) => {
            // Expand the same return slash. Reinstalling attack2 would
            // clear targets already hit at close range during frame zero.
            let p = t.pose;
            let far = p.x - p.dir as f64 * d(6);
            out.push(Command::Fields(vec![[
                p.x.min(far) - d(9),
                p.y - d(3) / 2.,
                p.z,
                p.x.max(far) + d(9),
                p.y + d(3) / 2.,
                p.z + d(4),
            ]]));
        }
        (None, 1, Signal::Frame(6)) => out.push(Command::Close),
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 291 {
        return crossing(w, t, s, out);
    }
    let d = |i| field(record(t.request().key), i);
    match (t.object, t.index, s) {
        (None, 0, Signal::Frame(f)) if marker(t, f, "createvengeancespirit").is_some() => {
            out.push(Spawn::new(109037666, "").at(d(2), d(3), 0.).into())
        }
        (None, 1, Signal::Frame(f)) => {
            if marker(t, f, "move").is_some() {
                out.push(Command::Move([d(4), 0., 0.]));
            }
            if f == 2 {
                out.push(
                    Effect::new("light_01")
                        .at(110. + (t.from.x - t.pose.x) * t.pose.dir as f64, -155., 0.)
                        .into(),
                );
            }
        }
        (Some(109037666), _, Signal::Update)
            if t.value("stage") == 0.
                && w.active()
                    .is_some_and(|a| a.origin.cast == t.origin.cast && a.index == 1) =>
        {
            spirit::phase(w, t, 1, t.rate, out);
            out.push(Command::Install(
                spirit::strike(w, t, 0, "attack").pulses(d(0) as u32, d(1)),
            ));
        }
        (Some(109037666), _, Signal::Frame(f)) if t.value("stage") > 0. => {
            if f == 0 {
                out.push(Effect::new("vsendattacktrace_01").depth(11).attach().into());
            }
            if marker(t, f, "move").is_some() {
                out.extend([Command::Move([-d(5), 0., 0.]), Command::Rebase]);
            }
            if f == 5 {
                out.push(Effect::new("vsendattack_01").at(0., 1., 0.).into());
            }
            if t.value("first") == 0.
                && t.motion
                    .clock
                    .frames
                    .get(f as usize)
                    .is_some_and(|f| !f.attack_boxes.is_empty())
            {
                out.extend([Command::PulseStart(t.elapsed), Command::Local("first", 1.)]);
            }
        }
        _ => {}
    }
}
