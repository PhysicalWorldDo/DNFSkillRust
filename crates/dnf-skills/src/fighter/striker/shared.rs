//! Shared fighter actions with summoned decoys, a guided projectile,
//! and the held target path of Suplex.
use super::*;
use dnf_sim::{
    Pose,
    world::{edge, lane},
};
const APPEAR: &str = "character/fighter/animation/kensinbodystart_body.ani";
const GUARD: &str = "character/fighter/animation/kensinbodyloop_body.ani";
const VANISH: &str = "character/fighter/animation/kensinbodyend_body.ani";

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let d = |i| field(record(r.key), i);
    // Selecting a spell from the bar preserves the actor's physical speed.
    // Both spells use the profession's casting speed independently of it.
    let cast = if w.var("castSpeed") > 0. {
        w.var("castSpeed") / 100.
    } else {
        1.508
    };
    match r.key.id {
        8 => vec![
            Stage::new(303).rate(cast).ms(200. / cast),
            Stage::new(304)
                .rate(cast)
                .ms(d(0) / cast)
                .enter(voice("FT_KENSIN")),
        ],
        9 => {
            let mut grab = Strike::new(3, "");
            grab.sound = Some(String::new());
            vec![
                Stage::new(4)
                    .armor()
                    .invincible()
                    .strike(grab)
                    .ms(d(0))
                    .enter(Effect::new(
                        "character/fighter/effect/animation/suplex/grabtry_00.ani",
                    )),
                Stage::new(5).whole().armor().invincible(),
            ]
        }
        12 => vec![
            Stage::new(280).rate(cast).ms(250. / cast),
            Stage::new(281).rate(1.).ms(d(0)),
        ],
        _ => unreachable!(),
    }
}
pub(super) fn projectile(w: &World) -> InputAction {
    let p = w.actor().pose;
    let front = |q: Pose| (q.x - p.x) * p.dir as f64;
    let shield = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|o| {
            if o.object != Some(914) || o.stage.motion != GUARD || front(o.pose) <= 0. {
                return false;
            }
            w.library().damage_boxes(GUARD, o.frame).iter().any(|b| {
                let dy = p.y - o.pose.y;
                let dz = 60. - o.pose.z;
                dy >= b[1] && dy <= b[1] + b[4] && dz >= b[2] && dz <= b[2] + b[5]
            })
        })
        .max_by(|a, b| front(a.pose).total_cmp(&front(b.pose)));
    if let Some(shield) = shield {
        InputAction::Apply(vec![Command::Object(
            shield.origin.entity,
            vec![Command::ObjectMotion(VANISH.into(), 1.)],
        )])
    } else {
        InputAction::Incoming(1)
    }
}
fn illusion(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let v = |i| row(record(r.key), r.level, i);
    match (t.object, t.index, s) {
        (None, 1, Signal::Enter) => {
            for i in 0..v(0) as usize {
                let angle = std::f64::consts::TAU * i as f64 / v(0);
                let mut p = t.pose;
                p.x = edge(p.x + p.dir as f64 * (v(2) * angle.cos()).trunc());
                p.y = lane(p.y + (35. * angle.sin()).trunc());
                let mut o = Spawn::new(914, "")
                    .path(APPEAR)
                    .from(p)
                    .depth(if p.y < t.pose.y { -1 } else { 1 });
                o.stage.summon = true;
                out.push(o.into());
            }
        }
        (Some(914), _, Signal::Enter) => out.push(Command::Local("expires", w.now() + v(1))),
        (Some(914), _, Signal::Update) if t.stage.motion != VANISH => {
            if w.now() >= t.value("expires") {
                out.push(Command::ObjectMotion(VANISH.into(), 1.));
            } else if t.elapsed >= t.limit {
                out.push(Command::ObjectMotion(GUARD.into(), 1.));
            }
        }
        _ => {}
    }
}
fn suplex(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    let victim = t.value("held");
    if t.index == 0 {
        match s {
            Signal::Contact(i) if victim == 0. && w.targets()[i].grabbable() => {
                out.extend([
                    Command::Status(i, "grab", f64::INFINITY),
                    Command::Local("held", (i + 1) as f64),
                ]);
            }
            Signal::Update if victim > 0. => out.push(Command::Next),
            Signal::Exit if victim == 0. => out.push(Command::StopAfter),
            Signal::Interrupt if victim > 0. => out.push(Command::Release(victim as usize - 1)),
            _ => {}
        }
        return;
    }
    if victim == 0. || t.value("slam") > 0. {
        return;
    }
    let i = victim as usize - 1;
    let p = t.pose;
    let target = &w.targets()[i];
    if target.hp <= 0 || !target.statuses.contains_key("grab") {
        if s == Signal::Update {
            out.extend([Command::Conclude("targetLost"), Command::Finish]);
        }
        return;
    }
    let Some(marker) = t
        .motion
        .markers
        .iter()
        .find(|m| m.tag == "Create Shock Wave")
    else {
        return;
    };
    let &[x, y, z, ..] = marker.values.as_slice() else {
        return;
    };
    match s {
        Signal::Frame(f) if f == marker.frame => {
            let at = Pose {
                x: edge(p.x + x * p.dir as f64),
                y: p.y + y,
                z,
                dir: p.dir,
            };
            out.extend([
                Command::Local("slam", 1.),
                Command::MoveTarget(i, [at.x, at.y, 0.]),
                Command::Direct(i, "attack1".into()),
                Command::Release(i),
            ]);
            let scale = field(record(t.request().key), 2) / 100.;
            out.push(
                Spawn::new(109115274, "")
                    .strike(Strike::new("", 2))
                    .from(at)
                    .depth(-2)
                    .scale(scale)
                    .on(When::Enter, Command::Remember(i))
                    .into(),
            );
            for (suffix, depth) in [("back_00", -1), ("front_03", 1)] {
                out.push(
                    Effect::new(format!(
                        "passiveobject/character/fighter/animation/suplex/suplexeff{suffix}.ani"
                    ))
                    .at(x, y, z)
                    .rate(1.)
                    .scale(scale)
                    .depth(depth)
                    .into(),
                );
            }
        }
        Signal::Update => {
            let angle =
                std::f64::consts::PI * (t.elapsed / t.frame_start(marker.frame as usize)).min(1.);
            out.push(Command::MoveTarget(
                i,
                [
                    p.x + p.dir as f64 * x.abs() * angle.cos(),
                    p.y,
                    x.abs() * angle.sin(),
                ],
            ));
        }
        Signal::Exit | Signal::Interrupt => out.extend([
            Command::MoveTarget(i, [target.pose.x, target.pose.y, 0.]),
            Command::Release(i),
        ]),
        _ => {}
    }
}
fn nen(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    let d = |i| field(m, i);
    match (t.object, s) {
        (None, Signal::Frame(f)) if t.index == 1 && t.marker(f, "shoot").is_some() => {
            let slot = w.library().object_attack(21002, 1).unwrap_or("");
            let mut orb = Spawn::new(21002, "")
                .strike(Strike::new(slot, 1))
                .at(93., 0., 63.)
                .scale(v(4) / 100.)
                // The final 200 ms still show a moving orb in an empty room.
                .life(v(0) + 200.)
                .on(
                    When::Enter,
                    Command::Local("x", t.pose.x + 93. * t.pose.dir as f64),
                )
                .on(When::Enter, Command::Local("y", t.pose.y));
            orb.stage.substep_while_idle = true;
            out.extend([voice("FT_NENTAN"), orb.into(), voice("R_NEN_TAN_S")]);
        }
        (Some(21002), Signal::Update) if t.value("burst") == 0. => {
            if t.elapsed <= 0. {
                return;
            }
            let dir = t.pose.dir as f64;
            let (x, y) = (t.value("x"), t.value("y"));
            let range = v(8) / 100.;
            let dy = w
                .targets()
                .iter()
                .filter(|q| {
                    q.hp > 0
                        && q.mode != "immune"
                        && dir * (q.pose.x - x) > 0.
                        && (y - q.pose.y).abs() < d(2)
                })
                .min_by(|a, b| (a.pose.x - x).abs().total_cmp(&(b.pose.x - x).abs()))
                .map_or(0., |q| {
                    ((q.pose.y - y) / (dir * (q.pose.x - x))).clamp(-range, range)
                });
            let dist = d(1) * w.dt() / 1000.;
            let (x, y) = (x + dir * dist, y + dy * dist);
            if dir < 0. && x <= 176. {
                out.push(Command::Finish);
                return;
            }
            out.extend([
                Command::Position([x, y, t.pose.z]),
                Command::Local("x", x),
                Command::Local("y", y),
            ]);
        }
        (Some(21002), Signal::Update) => out.push(Command::Position([
            t.value("x"),
            t.value("y"),
            t.value("z"),
        ])),
        (Some(21002), Signal::Contact(i)) => {
            if t.value("burst") == 0. {
                let p = w.targets()[i].pose;
                let z = (t.pose.z - 1.).max(0.);
                out.extend([
                    Command::Local("burst", 1.),
                    Command::Local("x", p.x),
                    Command::Local("y", p.y),
                    Command::Local("z", z),
                    Command::Position([p.x, p.y, z]),
                    Command::ObjectMotion("energyballexp".into(), 1.),
                ]);
            }
            out.push(Command::Chance(
                v(2) / 1000.,
                vec![
                    Command::Status(i, "shock", v(5)),
                    Command::Periodic {
                        target: i,
                        key: "attack2",
                        interval: 500.,
                        delay: Some(w.dt()),
                        duration: v(5),
                    },
                ],
            ));
        }
        _ => {}
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match t.skill() {
        8 => illusion(w, t, s, out),
        9 => suplex(w, t, s, out),
        12 => nen(w, t, s, out),
        _ => {}
    }
}
