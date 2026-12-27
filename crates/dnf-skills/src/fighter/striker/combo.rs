use super::*;
const SHADOW: &str = "character/fighter/effect/animation/chaindestruction/new/";
const ELBOW: &str = "character/fighter/effect/animation/oneelbowchainhit/vp/oneelbowchainhitvp";

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if r.key.id == 103 {
        return Ok(elbow(r.variant));
    }
    let (a, mut b) = if r.variant == 1 {
        let p = w.actor().pose;
        let dir = if w.x_axis() == 0 { p.dir } else { w.x_axis() };
        let i = w
            .targets()
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let dx = (t.pose.x - p.x) * dir as f64;
                (t.hp > 0
                    && t.mode != "immune"
                    && dx > 0.
                    && dx <= 600.
                    && (t.pose.y - p.y).abs() <= 80.)
                    .then_some((i, dx))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or("noTarget")?
            .0;
        (
            Stage::new(267)
                .named("track")
                .whole()
                .armor()
                .enter(Command::Local("target", i as f64)),
            Stage::new(268),
        )
    } else {
        (
            Stage::new(187)
                .named("sweep")
                .whole()
                .armor()
                .hit(103, 1)
                .enter(Effect::new(format!("{SHADOW}chaindestruction01_ottom_01.ani")).behind()),
            Stage::new(188)
                .hit(104, 2)
                .on(When::Marker("three"), Command::Install(Strike::new(105, 3))),
        )
    };
    b = b
        .named("roundhouse")
        .whole()
        .armor()
        .on(
            When::Marker("finish"),
            Command::Install(Strike::new(106, "")),
        )
        .on(
            When::Marker("muscle ready"),
            Command::Local("cancelReady", 1.),
        );
    if r.variant == 2 {
        b = b.on(
            When::Marker("chain destruction vp muscle ready"),
            Command::Local("cancelReady", 1.),
        );
    }
    Ok(vec![a, b, Stage::new(189).whole().named("recover")])
}
fn layer(name: &str) -> Effect {
    Effect::new(format!("{ELBOW}{name}.ani"))
}
fn elbow(v: u32) -> Vec<Stage> {
    let mut a = Stage::new([177, 216, 352][v as usize])
        .whole()
        .armor()
        .named("sweep")
        .on(When::Marker("two"), Command::Install(Strike::new(99, 2)))
        .on(When::Marker("three"), Command::Install(Strike::new(100, 3)));
    if v != 1 {
        a = a.hit(98, 1);
    }
    let mut fin = Stage::new([178, 217, 354][v as usize])
        .whole()
        .armor()
        .named("whip")
        .hit(101, 4);
    if v != 2 {
        return vec![a, fin];
    }
    a = a.enter(layer("start_04")).enter(layer("start_00").behind());
    let dash = Stage::new(353)
        .whole()
        .armor()
        .named("dash")
        .enter(layer("backdasheffect_01"))
        .enter(layer("backdash_00"));
    fin = fin
        .enter(layer("finish_07"))
        .enter(layer("finish_00").behind());
    vec![a, dash, fin]
}
fn chain(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let v = t.variant();
    match s {
        Signal::Enter if t.stage.name == "dash" && w.x_axis() == t.pose.dir => {
            out.push(Command::Local("bypass", 1.))
        }
        Signal::Update if t.stage.name == "dash" => {
            let mut distance = field(m, 11);
            if t.value("bypass") == 0. {
                for target in w.targets() {
                    let dx = (target.pose.x - t.from.x) * t.pose.dir as f64;
                    if dx >= 0.
                        && target.hp > 0
                        && target.mode != "immune"
                        && (target.pose.y - t.from.y).abs() <= 36.
                    {
                        distance = distance.min((dx - 40.).max(0.));
                    }
                }
            }
            out.push(Command::Position([
                t.from.x + t.pose.dir as f64 * distance * t.fraction(),
                t.pose.y,
                0.,
            ]));
            if t.elapsed >= t.limit && t.value("bypass") > 0. {
                out.push(Command::Face(-t.pose.dir));
            }
        }
        Signal::Update => {
            if v == 1 && t.index == 0 && t.frame >= 1 && t.strike().is_none() {
                for (i, target) in w.targets().iter().enumerate() {
                    let p = target.pose;
                    let dx = t.pose.x + t.pose.dir as f64 * field(m, 7) - p.x;
                    let dy = t.pose.y - p.y;
                    if dx.abs() <= field(m, 8) * 1.1 && dy.abs() <= field(m, 10) * 1.05 {
                        let a = w.dt() * 0.8;
                        out.push(Command::PullTarget(
                            i,
                            [
                                p.x + dx.clamp(-a, a),
                                p.y + dy.clamp(-a * 0.5, a * 0.5),
                                p.z,
                            ],
                        ));
                    }
                }
            }
            if v != 2 && w.x_axis() == t.pose.dir {
                out.push(Command::Move([field(m, 0) * w.dt() / 1000., 0., 0.]));
            }
        }
        Signal::Contact(i) => {
            let slot = t
                .strike()
                .and_then(|s| s.slot.parse::<u32>().ok())
                .unwrap_or(98);
            if slot == 98 {
                if w.targets()[i].fixed || w.targets()[i].mode == "armor" {
                    out.push(Command::Status(i, "slow", row(m, t.request().level, 4)));
                }
                return;
            }
            if v == 1 && slot < 101 && !w.targets()[i].fixed {
                out.push(Command::Status(i, "stun", 400.));
            }
            if t.value("sent") == slot as f64 {
                return;
            }
            let (x, z) = [(63., 47.), (85., 66.), (134., 66.)][(slot - 99) as usize];
            let mut wave = Spawn::new(26493 + slot - 99, format!("attack{}_sub", slot - 97))
                .at(x, 0., z)
                .delay(w.dt());
            for &victim in &t.targets {
                wave = wave.on(When::Frame(0), Command::Remember(victim));
            }
            out.extend([Command::Local("sent", slot as f64), wave.into()]);
        }
        _ => {}
    }
}
fn shadow(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let d = |i| field(m, i);
    let vp = t.variant();
    let dir = t.pose.dir as f64;
    let land = t.stage.name == "recover";
    match s {
        Signal::Exit if t.stage.name == "track" => {
            let target = &w.targets()[t.value("target") as usize];
            if target.hp <= 0 {
                out.push(Command::StopAfter);
            } else {
                out.push(Command::Position([
                    target.pose.x - dir * 80.,
                    target.pose.y,
                    0.,
                ]));
            }
        }
        Signal::Enter if (t.index == 1 && vp != 1 || land) && w.x_axis() != -t.pose.dir => {
            let col = if land {
                6
            } else if w.x_axis() == t.pose.dir {
                2
            } else {
                0
            };
            let reduced = col == 0 && vp == 2 || land && vp != 0;
            let v = d(col) - if reduced { 150. } else { 0. };
            let a = d(col + 1)
                + if reduced {
                    if land { 50. } else { 200. }
                } else {
                    0.
                };
            out.extend([Command::Local("vx", v), Command::Local("ax", a)]);
        }
        Signal::Update if t.index > 0 => {
            let v = t.value("vx");
            let a = t.value("ax");
            let sec = t.elapsed / 1000.;
            let u = if land {
                sec.min(t.limit / 1000.)
            } else {
                sec.min((-v / a).abs())
            };
            let x = if v != 0. && (land || t.value("finish") == 0.) {
                t.from.x
                    + dir * ((v * t.rate).trunc() * u + 0.5 * (a * t.rate).trunc() * u * u).round()
            } else {
                t.pose.x
            };
            let z = if land {
                (t.from.z * (1. - t.elapsed / t.frame_start(2)).max(0.).powi(2)).round()
            } else if vp != 1 && t.value("finish") == 0. {
                ((d(4) - if vp == 2 { 30. } else { 0. }) * sec
                    + 0.5 * (d(5) - if vp == 2 { 200. } else { 0. }) * sec * sec)
                    .round()
                    .max(0.)
            } else {
                t.pose.z
            };
            out.push(Command::Position([x, t.pose.y, z]));
        }
        Signal::Contact(_) => {
            let slot = t.strike().unwrap().slot.parse::<usize>().unwrap();
            if t.value("flash") == slot as f64 {
                return;
            }
            let index = 9 + (slot - 103) * 2;
            let x = d(index);
            let z = d(index + 1) + if vp == 2 && slot == 106 { 15. } else { 0. };
            let name = if slot == 106 {
                "atk04front".to_owned()
            } else {
                format!("atk0{}", slot - 102)
            };
            out.extend([
                Command::Local("flash", slot as f64),
                Effect::new(format!("{SHADOW}{name}.ani"))
                    .at(x, 1., z)
                    .rate(1.)
                    .into(),
            ]);
            if slot == 106 {
                out.extend([
                    Command::Local("finish", 1.),
                    Spawn::new(26572, 4)
                        .at(x, -1., z)
                        .scale(if vp == 2 { 1.4 } else { 1. })
                        .delay(w.dt())
                        .into(),
                ]);
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    if t.skill() == 28 {
        shadow(w, t, s, out)
    } else {
        chain(w, t, s, out)
    }
}
