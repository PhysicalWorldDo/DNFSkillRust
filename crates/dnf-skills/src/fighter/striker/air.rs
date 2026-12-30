//! Rising Fist, Tornado Kick and Air Walk share the CHR jump landing.
//! Vertical impulses continue through hit stop. The spin's horizontal
//! movement and hit windows advance on the animation clock.
use super::*;
use crate::common::cost::cost;
use crate::fighter::jump::{GRAVITY, LIFT, REBOUND, height};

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
                    match w.active() {
                        Some(t) if t.skill() == 0 && !w.has("leap") => {
                            kick = kick
                                .enter(Command::Local("takeoff", t.start + 100.))
                                .enter(Command::Local("vz", LIFT));
                        }
                        Some(t) if t.skill() == 83 && t.stage.name == "rise" => {
                            kick = kick
                                .enter(Command::Local("riseStart", t.start))
                                .enter(Command::Local("takeoff", t.start + 60.))
                                .enter(Command::Local("z0", 100.));
                        }
                        _ => {
                            kick = kick
                                .enter(Command::Local("takeoff", w.now()))
                                .enter(Command::Local("z0", w.actor().pose.z));
                        }
                    }
                }
                let mut recovery = fall();
                recovery.contact_interval = 5.;
                stages.extend([kick, recovery]);
            }
            stages
        }
        58 => {
            let mut spin = Stage::new(24).named("spin").hit(16, 1);
            if let Some(t) = w
                .active()
                .filter(|t| t.skill() == 83 && t.stage.name == "rise")
            {
                spin = spin.enter(Command::Local("riseStart", t.start));
            } else {
                spin = spin.enter(Command::Move([0., 0., (30. - w.actor().pose.z).max(0.)]));
            }
            for i in [1, 2] {
                let mut wind = Effect::new(format!(
                    "character/fighter/effect/animation/whirlwindkick{i}.ani"
                ))
                .attach()
                .depth(if i == 1 { -1 } else { 1 });
                wind.group = Some(58);
                wind.hold_last = true;
                spin = spin.enter(wind);
            }
            let mut recovery = fall();
            recovery.contact_interval = 5.;
            vec![spin, recovery]
        }
        83 => rising(w, r),
        _ => unreachable!(),
    })
}
fn rising(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let rate = speed(w, row(m, r.level, 3));
    if r.variant == 2 {
        let mut blast = Spawn::new(109128460, 2).pulses(4, 100.).frame_boxes();
        blast.stage.substep_while_idle = true;
        return vec![
            Stage::new(347)
                .named("blast")
                .rate(speed(w, 0.))
                .strike(Strike::new(150, ""))
                .on(
                    When::Marker("set upper attack"),
                    Command::Install(Strike::new(151, "").pause(80.)),
                )
                .on(When::Marker("create hurricane"), blast),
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
        .rate(rate)
        .enter(wind("2tornado_00", 1, 0., rate, scale))
        .on(When::Marker("attraction stop"), Command::Local("pull", 0.));
    let land =
        Stage::new(212)
            .named("land")
            .rate(rate)
            .enter(wind("3tornado_00", 1, 0., rate, scale));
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
        let mut wave = Spawn::new(26807, 2)
            .x(50.)
            .scale(if high { 1.5 } else { 1. })
            .delay(w.dt());
        wave.stage.substep_while_idle = true;
        out.push(wave.into());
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
        Signal::Clock | Signal::Update => {
            // Both variants stay at the apex until the landing state.
            let height = field(m, 0) * if high { 2. } else { 1. };
            let z = (height * ((w.now() - t.start) / 60.).min(1.).powi(2)).round();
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
        Signal::Button("jump") => out.extend([
            Command::ClearLayers(Some(58)),
            Command::Pause(0.),
            Command::Close,
            Command::Local("cancelSpin", 1.),
            Command::Next,
        ]),
        Signal::Update if t.value("cancelSpin") > 0. => {}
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
                    t.pose.y + w.y_axis() as f64 * field(m, 1) * t.rate * w.dt() / 1000.,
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
fn air_walk(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let kick = t.stage.name != "fall";
    let last = t.stage.name == "last";
    let more = (t.index / 2 + 1) < row(record(r.key), r.level, 1) as usize;
    let connected = t.value("connected") > 0.;
    match s {
        Signal::Enter if kick => out.push(Command::Local("connected", 0.)),
        Signal::Enter if connected => {
            out.extend([
                Command::Local("takeoff", w.now()),
                Command::Local("z0", t.pose.z),
                Command::Local("vz", if more { REBOUND } else { 0. }),
                Command::Seek(1),
            ]);
        }
        Signal::Enter if t.pose.z > 0. => out.push(Command::Seek(12)),
        Signal::Enter => {
            out.extend([
                Command::Seek(13),
                Command::StopAfter,
                Command::Cooldown(17, cost(w, r).cooldown),
            ]);
        }
        Signal::Button("A") if !kick => {
            out.push(if more && t.frame < 13 {
                Command::Next
            } else {
                Command::Refuse("window")
            });
        }
        Signal::Contact(i) if kick => {
            let name = if last { "lasthit" } else { "hit" };
            let mut effect = Effect::new(format!(
                "character/fighter/effect/animation/stomp/{name}.ani"
            ))
            .rate(1.);
            effect.target = Some(i);
            out.extend([
                effect.into(),
                Command::Local("connected", 1.),
                Command::Next,
            ]);
        }
        Signal::Clock if kick && connected => out.push(Command::Pause(0.)),
        Signal::Update if t.frame < 13 => {
            // Changing the pose never resets the arc. Only a successful
            // stomp gives the caster another upward impulse.
            let sec = (w.now() - t.value("takeoff")) / 1000.;
            let v = t.value("vz");
            let rise = t.value("riseStart");
            let z = if rise > 0. && t.index == 0 && sec < 0. {
                (100. * ((w.now() - rise) / 60.).min(1.).powi(2)).round()
            } else {
                height(t.value("z0"), v, sec)
            };
            out.push(altitude(t, z));
            if !kick {
                out.push(Command::Move([
                    (w.x_axis() * t.pose.dir) as f64 * 143. * w.dt() / 1000.,
                    w.y_axis() as f64 * 57. * w.dt() / 1000.,
                    0.,
                ]));
            }
            if z == 0. && sec * GRAVITY >= v {
                if kick {
                    out.push(Command::Next);
                } else {
                    out.extend([
                        Command::Seek(13),
                        Command::StopAfter,
                        Command::Cooldown(17, cost(w, r).cooldown),
                    ]);
                }
            } else if !kick && sec * GRAVITY >= v {
                if t.frame < 7 {
                    out.push(Command::Seek(7));
                }
                // Preserve the queued Rising Fist chain. A normal jump
                // requires a fresh press for every additional kick.
                if rise > 0. && more && w.held("A") {
                    out.push(Command::Next);
                }
            }
        }
        _ => {}
    }
}
fn falling(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s != Signal::Update || t.frame >= 13 {
        return;
    }
    let sec = (w.now() - t.start) / 1000.;
    let z = height(t.from.z, 80., sec);
    out.push(altitude(t, z));
    if sec * GRAVITY < 80. {
        return;
    }
    if t.frame < 7 {
        out.push(Command::Seek(7));
    }
    if z == 0. {
        out.extend([Command::Seek(13), Command::StopAfter]);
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
        _ if t.skill() == 17 => air_walk(w, t, s, out),
        "fall" => falling(w, t, s, out),
        "spin" => spin(w, t, s, out),
        _ if t.skill() == 83 => upper(w, t, s, out),
        _ => {}
    }
}
