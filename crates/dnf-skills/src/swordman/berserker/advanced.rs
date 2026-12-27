use super::*;
use crate::common::area::gather;
use crate::profile::*;

pub(super) fn blood_rate(w: &World, r: Request) -> f64 {
    // The level 14 sword adds 24.7 points to its own swing. The following
    // attacks instead read 169.5/175.6 without it, 189.9/196.1 with it
    // (before/after Blood Boom's return). Don't stack both speed bonuses.
    let sword = w.buffs().get("hellbenter").map_or(0., |b| {
        let cast = b.origin.request;
        row(record(cast.key), cast.level, 7) / 10.
    });
    let tier = tier_speed(w);
    let base = rate(w, r.key) * 100. - sword - tier;
    let tier_gain = if sword > 0. { 6.2 } else { 6.1 };
    let speed = base + sword * (20.4 / 24.7) + tier * (tier_gain / 7.4);
    // Apply the skill's share of bonus speed in integer tenths of a percent.
    let share = match r.key.id {
        79 => 7,
        339 => 2,
        _ => 10,
    };
    let bonus = (speed * 10.).round() as i32 - 1000;
    f64::from((1000 + bonus * share / 10).max(100)) / 1000.
}
pub(super) fn pull(w: &World, out: &mut Vec<Command>) {
    let p = w.actor().pose;
    gather(w, out, p.x + 90. * p.dir as f64, p.y, 340., 700.);
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let v = r.variant;
    let data = |i| field(record(r.key), i);
    let rate = blood_rate(w, r);
    let fx = |name: &str| Effect::new(name);
    match r.key.id {
        237 => vec![match v {
            1 => Stage::new(409)
                .rate(rate)
                .at(0., Command::Trigger("boomStart")),
            2 => Stage::new(377),
            _ => Stage::new(140),
        }],
        238 => vec![
            Stage::new(150)
                .rate(rate)
                .hold(0.62, 900.)
                .frame(0, fx("newbloodrivenstartfront_01"))
                .frame(10, fx("newbloodrivenstartbottom_00").depth(-3).rate(1.)),
            Stage::new(152).rate(rate),
            Stage::new(153)
                .rate(rate)
                .strike(Strike::new(90, "attack").pulses(2, 125.).pause(60.))
                .travel(Travel::ToFrame {
                    dx: data(5),
                    frame: 5,
                })
                .frame(
                    0,
                    fx("newbloodrivenjumpsmoke_02")
                        .at(-100., 0., 0.)
                        .behind()
                        .rate(1.),
                )
                .frame(
                    7,
                    fx("newbloodrivenendback_00")
                        .at(0., 1., 0.)
                        .behind()
                        .rate(1.),
                )
                .frame(
                    7,
                    fx("newbloodrivenendbottom_00")
                        .at(0., 1., 0.)
                        .depth(-3)
                        .rate(1.),
                )
                .on(
                    When::Marker("Create Explosion"),
                    Spawn::new(25546, "finish").at(0., 1., 0.),
                ),
            Stage::new(154).rate(rate),
        ],
        339 => [289, 290]
            .into_iter()
            .map(|n| {
                Stage::new(n)
                    .rate(rate)
                    .at(0., Command::Trigger("madnessStart"))
            })
            .collect(),
        346 => vec![
            Stage::new(350)
                .hit(201, 1)
                .repeat()
                .frame(0, fx("bloodscratchafront2_00"))
                .frame(1, fx("bloodscratchafront1_00")),
            Stage::new(351)
                .strike(Strike::new(202, 2).pulses(data(8) as u32, data(9)))
                .frame(3, fx("bloodscratchbback_01").behind())
                .frame(3, fx("bloodscratchbfront1_00"))
                .frame(3, fx("bloodscratchbfront2_01")),
        ],
        347 => {
            let rate = (crate::profile::rate(w, r.key) - 0.139).max(0.1);
            vec![
                Stage::new(352)
                    .rate(rate)
                    .strike(Strike::new(199, "attack").pause(50.))
                    .frame(3, fx("cruelengageafront_01"))
                    .frame(3, fx("cruelengageaback_01").behind()),
                Stage::new(353)
                    .rate(rate)
                    .strike(Strike::new(199, "attack").pause(50.))
                    .frame(2, fx("cruelengagebfront_04")),
                Stage::new(354)
                    .rate(rate)
                    .strike(Strike::new(200, "finish").pause(80.))
                    .frame(3, fx("cruelengagecfront_01"))
                    .frame(3, fx("cruelengagecback_00").behind())
                    .frame(5, fx("cruelengagecbottom_00").depth(-3).rate(1.)),
            ]
        }
        _ => unreachable!(),
    }
}

pub(super) fn absorb(w: &World, out: &mut Vec<Command>) {
    let n = w.var("bloodRecipients");
    if n <= 0. || w.now() < w.var("bloodReturn") + 19.5 {
        return;
    }
    let skill = record(w.selection().key.profession().skill(237));
    let paid = w.var("bloodPaid");
    if paid == 0. && learned(w, 19) > 0 {
        out.push(Command::Buff("bloodCross", field(skill, 8)));
    }
    let hp = w.actor().max_hp as f64;
    let cap = (hp * n * field(skill, 4) / 100.).trunc();
    let due = (hp * (w.now() - w.var("bloodReturn")) / 10000.)
        .trunc()
        .min(cap);
    out.extend([
        Command::Hp((due - paid) as i64),
        Command::Set("bloodPaid", due),
    ]);
    if due >= cap {
        out.push(Command::Set("bloodRecipients", 0.));
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let data = |i| field(record(r.key), i);
    match (t.skill(), t.object, s) {
        (237, None, Signal::Trigger("boomStart"))
        | (339, None, Signal::Trigger("madnessStart")) => {
            // The opening layers register again on the first update.
            out.extend(
                w.library()
                    .draws(&t.motion.clock.path, 0)
                    .into_iter()
                    .map(Command::Effect),
            );
        }
        (237, None, Signal::Update) if t.value("sent") == 0. => {
            let improved = t.variant() == 1;
            if if improved {
                t.frame < 20
            } else {
                t.fraction() < 0.45
            } {
                return;
            }
            let cost = w.actor().hp as f64 * (row(record(r.key), r.level, 0) / 100.);
            out.extend([
                Command::Local("sent", 1.),
                Command::Hp(-(cost as i64).min(w.actor().hp - 1)),
                Spawn::new(38002, "attack")
                    .motion(improved as usize)
                    .scale(if improved { 1.3 } else { 1. })
                    .into(),
            ]);
        }
        (237, Some(38002), Signal::Contact(_)) if t.variant() == 1 => {
            if t.count == 1 {
                out.extend([
                    Command::Set("bloodReturn", w.now() + 1050.),
                    Command::Set("bloodPaid", 0.),
                ]);
            }
            out.push(Command::Set(
                "bloodRecipients",
                (t.count as f64).min(data(5)),
            ));
        }
        (238, Some(25546), Signal::Enter) => out.push(
            Effect::new("boom_riven_background")
                .depth(-2)
                .rate(1.)
                .into(),
        ),
        (346, None, Signal::Frame(f))
            if t.index == 0 && t.marker(f, "Start Attack A").is_some() =>
        {
            out.extend([
                Command::Local("scratchStart", w.now()),
                Command::Local("scratchPulse", 1.),
            ]);
        }
        (346, None, Signal::Clock) if t.index == 0 => {
            // The first tear checks its box again during hit stop. At 169.5%
            // the 50 ms interval is 29 ms, while both impacts pause for 50 ms.
            let pulse = t.value("scratchPulse");
            if pulse > 0.
                && pulse < data(6)
                && w.now() - t.value("scratchStart") >= pulse * (data(7) / t.rate).trunc()
            {
                out.extend([Command::Local("scratchPulse", pulse + 1.), Command::Recheck]);
            }
        }
        (347, None, Signal::Update) if t.index < 2 => pull(w, out),
        (339, None, Signal::Travel) if t.index == 1 => {
            let mut dx = 0.;
            for i in [5, 7] {
                let v = (t.elapsed - t.frame_start(i))
                    .clamp(0., t.frame_start(i + 1) - t.frame_start(i))
                    * 0.001;
                dx += (data(9) + 0.5 * data(10) * v) * v;
            }
            out.push(Command::Position([
                t.from.x + dx.round() * t.from.dir as f64,
                t.from.y,
                t.from.z,
            ]));
        }
        (339, None, Signal::Frame(f)) => {
            let first = t.index == 0;
            if t.marker(f, if first { "attack1" } else { "attack2" })
                .is_none()
            {
                return;
            }
            let delta = (w.actor().pose.x - t.from.x) * t.from.dir as f64;
            let x = if first {
                data(4)
            } else {
                data(5) + (delta / 2. + 0.5).floor()
            } - delta;
            let layer = if first {
                "rampantmadnessattackbbottom_00"
            } else {
                "rampantmadnessattackcbottom_00"
            };
            out.push(Effect::new(layer).depth(-3).at(x, 1., 0.).rate(1.).into());
            let obj = if first {
                Spawn::new(109061701, "attack")
                    .at(x, 1., 0.)
                    .map_hit(|s| s.pause(100.))
            } else {
                Spawn::new(109061702, "finish")
                    .at(x, 1., data(6))
                    .pulses(data(0) as u32, data(1))
                    .frame_boxes()
            };
            // Ground art appears on the marker. Register its attack on the next
            // simulation update at that same pose, before checking collision.
            let blast = obj.from(w.actor().pose);
            out.push(Command::Schedule(w.now().next_up(), vec![blast.into()]));
            let trail = if first {
                "rampantmadnessattackbweapon_00"
            } else {
                "rampantmadnessattackcweapon_00"
            };
            out.push(Effect::new(trail).rate(1.).into());
        }
        _ => {}
    }
}
