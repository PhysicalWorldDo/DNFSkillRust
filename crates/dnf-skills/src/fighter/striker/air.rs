//! Rising Fist, Tornado Kick and Air Walk share the CHR jump landing.
//! Vertical impulses continue through hit stop. The spin's horizontal
//! movement and hit windows advance on the animation clock.
use super::*;
use crate::common::cost::cost;

fn fall() -> Stage {
    let mut a = Stage::new("character/fighter/animation/jump.ani")
        .whole()
        .named("fall")
        .rate(1.);
    a.start_frame = 1;
    a.air_state = true;
    a
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let m = record(r.key);
    let turns = row(m, r.level, 1) as usize;
    Ok(match r.key.id {
        17 => {
            if w.actor().pose.z <= 0. {
                return Err("midairOnly");
            }
            let mut stages = vec![];
            for i in 1..=turns {
                let mut kick = if i == turns {
                    Stage::new(108).named("last").hit(57, 2)
                } else {
                    Stage::new(14).named("stomp").hit(6, 1)
                };
                if i == 1 {
                    kick = kick.enter(Command::Cooldown(17, 0.));
                }
                stages.extend([kick.whole().enter(Command::Local("again", 0.)), fall()]);
            }
            stages
        }
        58 => {
            let mut spin = Stage::new(24).whole().named("spin").hit(16, 1);
            if let Some(t) = w
                .active()
                .filter(|t| t.skill() == 83 && t.stage.name == "rise")
            {
                spin = spin.enter(Command::Local("riseStart", t.start));
            } else {
                spin = spin.enter(Command::Move([0., 0., (30. - w.actor().pose.z).max(0.)]));
            }
            for i in [1, 2] {
                let wind = Effect::new(format!(
                    "character/fighter/effect/animation/whirlwindkick{i}.ani"
                ))
                .attach()
                .depth(if i == 1 { -1 } else { 1 });
                spin = spin.enter(wind);
            }
            vec![spin, fall()]
        }
        83 => rising(w, r),
        _ => unreachable!(),
    })
}
fn rising(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let rate = speed(w, row(m, r.level, 3));
    if r.variant == 2 {
        return vec![
            Stage::new(347).named("blast").whole().rate(rate).on(
                When::Marker("create hurricane"),
                Spawn::new(109128460, 2)
                    .pulses(4, 100.)
                    .frame_boxes()
                    .delay(w.dt()),
            ),
        ];
    }
    let scale = if r.variant == 1 { 1.5 } else { 1. };
    let wind = |name: &str, d, dy, rate, scale| {
        Effect::new(format!(
            "character/fighter/effect/animation/risingupper/new/risingupper{name}.ani"
        ))
        .at(0., dy, 0.)
        .depth(d)
        .rate(rate)
        .scale(scale)
    };
    let wscale = if r.variant == 1 { 1.5 } else { 1.1 };
    let mut gather = Stage::new(210)
        .named("gather")
        .whole()
        .rate(rate)
        .enter(wind("1floorwind1_02", -2, 0., 1., wscale))
        .on(
            When::Marker("start wind"),
            wind("1tornado_00", 1, 1., rate, wscale),
        )
        .on(
            When::Marker("start wind"),
            wind("1floorwind2_00", -1, 2., rate, wscale),
        )
        .on(When::Marker("attraction start"), Command::Local("pull", 1.));
    if r.variant == 1 {
        gather = super::defense::auto_armor(w, gather);
    }
    let rise = Stage::new(211)
        .named("rise")
        .hit(29, 1)
        .rate(rate * scale)
        .enter(wind("2tornado_00", 1, 0., rate * scale, scale))
        .on(When::Marker("attraction stop"), Command::Local("pull", 0.));
    let land = Stage::new(212).named("land").whole().rate(rate).enter(wind(
        "3tornado_00",
        1,
        0.,
        rate,
        scale,
    ));
    vec![gather, rise, land]
}
fn altitude(t: &Track, z: f64) -> Command {
    Command::Position([t.pose.x, t.pose.y, z])
}

fn upper(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let high = r.variant == 1;
    if s == Signal::Enter && t.stage.name == "land" {
        out.push(
            Spawn::new(26807, 2)
                .x(50.)
                .scale(if high { 1.5 } else { 1. })
                .delay(w.dt())
                .into(),
        );
    }
    let rise = t.stage.name == "rise";
    let follow = matches!(w.selection().key.id, 17 | 58);
    if s == Signal::Clock && t.value("pull") > 0. && t.index < 2 {
        let k = if high { 1.5 } else { 1. };
        for (i, target) in w.targets().iter().enumerate() {
            let p = target.pose;
            let dx = t.pose.x + t.pose.dir as f64 * 50. - p.x;
            let dy = t.pose.y - p.y;
            if dx.abs() > field(m, 4) || dy.abs() > k * field(m, 7) || target.mode == "invincible" {
                continue;
            }
            let step = |delta: f64, col| {
                let v = k * field(m, col) * w.dt() / 1000.;
                delta.clamp(-v, v)
            };
            out.push(Command::PullTarget(
                i,
                [p.x + step(dx, 5), p.y + step(dy, 6), p.z],
            ));
        }
    }
    if follow && s == Signal::Button("A") && t.pose.z <= 0. {
        out.push(if rise || t.index == 0 {
            Command::Local("queueAir", 1.)
        } else {
            Command::Refuse("window")
        });
    }
    if !rise {
        return;
    }
    let pulses = field(m, 1);
    match s {
        Signal::Enter => {
            if let Some(fr) = t
                .motion
                .clock
                .frames
                .iter()
                .rfind(|f| !f.attack_boxes.is_empty())
            {
                out.push(Command::Interval(fr.end_ms / (2. * pulses - 1.)));
            }
        }
        Signal::Frame(f) if t.marker(f, "go to jump").is_some() => {
            out.push(Command::Local("downward", t.elapsed))
        }
        Signal::Clock | Signal::Update => {
            let fall = if t.value("downward") > 0. {
                ((t.elapsed - t.value("downward")) / (t.limit - t.value("downward")).max(1.))
                    .min(1.)
            } else {
                0.
            };
            let height = field(m, 0) * if high { 2. } else { 1. };
            let z =
                (height * ((w.now() - t.start) / 60.).min(1.).powi(2) * (1. - fall * fall)).round();
            out.push(altitude(t, z));
            if s == Signal::Update {
                if t.value("pulses") < pulses && t.elapsed.round() >= t.value("next").floor() {
                    out.extend([
                        Command::Local("pulses", t.value("pulses") + 1.),
                        Command::Local("next", t.elapsed + t.frame_start(1)),
                        Command::Clear,
                    ]);
                }
                if z > 0. && t.value("queueAir") > 0. {
                    out.extend([
                        Command::Local("queueAir", 0.),
                        Command::Schedule(w.now(), vec![Command::Cast(w.selection())]),
                    ]);
                }
            }
        }
        Signal::Exit => out.push(altitude(t, 0.)),
        _ => {}
    }
}
fn spin(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let from_rise = t.value("riseStart") > 0.;
    let ms = w.now() - t.value("riseStart");
    match s {
        Signal::Button("jump") => out.push(Command::Next),
        Signal::Clock if from_rise => {
            out.push(altitude(t, (100. * (ms / 60.).min(1.).powi(2)).round()))
        }
        Signal::Update => {
            let total = t.value("travel") + if !from_rise || ms >= 60. { w.dt() } else { 0. };
            let distance = ((field(m, 0) * t.rate).trunc() * total / 1000.).round();
            out.extend([
                Command::Local("travel", total),
                Command::Position([
                    t.from.x + t.from.dir as f64 * distance,
                    t.pose.y + w.y_axis() as f64 * field(m, 2) * w.dt() / 1000.,
                    t.pose.z,
                ]),
            ]);
            if t.elapsed >= t.limit && t.value("turn") + 1. < row(m, r.level, 1) {
                out.extend([
                    Command::Local("turn", t.value("turn") + 1.),
                    Command::Clear,
                    Command::Seek(0),
                    Command::ClockAt(if from_rise { t.elapsed - t.limit } else { 0. }),
                ]);
            }
        }
        _ => {}
    }
}
fn stomp(t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let last = t.stage.name == "last";
    match s {
        Signal::Contact(i) => {
            let name = if last { "lasthit" } else { "hit" };
            let mut effect = Effect::new(format!(
                "character/fighter/effect/animation/stomp/{name}.ani"
            ))
            .rate(1.);
            effect.target = Some(i);
            out.extend([effect.into(), Command::Local("connected", 1.)]);
        }
        Signal::Enter => out.push(Command::Local("connected", 0.)),
        Signal::Clock if t.value("connected") > 0. => {
            out.extend([Command::Pause(0.), Command::Next])
        }
        Signal::Update if t.value("connected") == 0. => {
            let windup = t.frame_start(2).min(if last { f64::INFINITY } else { 40. });
            let height = t.from.z.max(100.);
            let z = if t.elapsed < windup {
                (t.from.z + (height - t.from.z) * t.elapsed / windup).round()
            } else {
                (height - 1000. * ((t.elapsed - windup) / 1000.).powi(2))
                    .floor()
                    .max(0.)
            };
            out.push(altitude(t, z));
            if z == 0. {
                out.push(Command::Next)
            } else if t.elapsed >= t.limit {
                out.push(Command::Extend(100.));
            }
        }
        _ => {}
    }
}
fn falling(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let stomp = t.skill() == 17;
    let more = stomp && ((t.index + 1) / 2) < row(record(r.key), r.level, 1) as usize;
    if s == Signal::Button("A") && stomp {
        out.push(if more && t.frame < 13 {
            Command::Local("again", 1.)
        } else {
            Command::Refuse("window")
        });
    }
    if s != Signal::Update || t.frame >= 13 {
        return;
    }
    let (v, g) = if !stomp {
        (70., 1500.)
    } else if t.value("connected") == 0. {
        (0., 1400.)
    } else {
        let g = -2. * field(record(r.key), 0);
        (if more { (200. * g).sqrt() } else { 0. }, g)
    };
    let sec = (w.now() - t.start) / 1000.;
    let z = (t.from.z + (v - 0.5 * g * sec) * sec).round().max(0.);
    out.push(altitude(t, z));
    if stomp {
        out.push(Command::Move([
            (w.x_axis() * t.pose.dir) as f64 * 143. * w.dt() / 1000.,
            w.y_axis() as f64 * 57. * w.dt() / 1000.,
            0.,
        ]));
    }
    if sec * g < v {
        return;
    }
    if t.frame < 7 {
        out.push(Command::Seek(7));
    }
    if z == 0. {
        out.extend([Command::Seek(13), Command::StopAfter]);
        if stomp {
            out.push(Command::Cooldown(17, cost(w, r).cooldown));
        }
    } else if more && (w.held("A") || t.value("again") > 0.) {
        out.push(Command::Next);
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.origin.entity != 0 {
        return;
    }
    if t.skill() == 17 && s == Signal::Interrupt && t.frame < 13 {
        out.push(Command::Cooldown(17, cost(w, t.request()).cooldown));
    }
    match t.stage.name.as_str() {
        "fall" => falling(w, t, s, out),
        "stomp" | "last" => stomp(t, s, out),
        "spin" => spin(w, t, s, out),
        _ if t.skill() == 83 => upper(w, t, s, out),
        _ => {}
    }
}
