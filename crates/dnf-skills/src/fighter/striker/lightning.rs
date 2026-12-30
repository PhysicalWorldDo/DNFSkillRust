//! Two kick chains. Lightning Shift installs a new attack per dash.
//! Lightning Dance uses one attack table with separate recoil and hit clocks.
use super::*;
use dnf_sim::{
    control::SimRng,
    world::{edge, lane},
};
use std::f64::consts::PI;

fn choose(w: &World, r: Request, prev: Option<&Track>) -> Option<usize> {
    let p = w.actor().pose;
    let m = record(r.key);
    let mut list: Vec<_> = w
        .targets()
        .iter()
        .enumerate()
        .filter_map(|(i, target)| {
            let q = target.pose;
            let dist = (q.x - p.x).hypot(q.y - p.y);
            (target.hp > 0 && target.mode != "immune" && q.z <= field(m, 1) && dist <= field(m, 0))
                .then_some((i, dist, target.start_hp))
        })
        .collect();
    if let Some(t) = prev {
        if t.index == 6 {
            let highest = list.iter().map(|a| a.2).max()?;
            list.retain(|a| a.2 == highest);
            let roll = SimRng::new(w.seed() ^ t.origin.cast as u32).next_unit();
            return Some(list[(roll * list.len() as f64) as usize].0);
        }
        let used = |i| t.targets.contains(&i) || i == t.value("aim") as usize;
        if list.iter().any(|a| !used(a.0)) {
            list.retain(|a| !used(a.0));
        } else if let Some(a) = list.iter().find(|a| a.0 == t.value("aim") as usize) {
            return Some(a.0);
        }
    }
    list.into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|a| a.0)
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if r.key.id == 68 {
        let mut opener = Stage::new(283).armor().named("opener").hit(19, 1);
        if r.variant == 2 {
            opener = opener.strike(Strike::new(19, 1).pause(50.));
        }
        return Ok(vec![opener]);
    }
    let target = choose(w, r, None).ok_or("noTarget")?;
    let mut stages = vec![];
    for i in 0..8 {
        let mut a = Stage::new(231 + i)
            .armor()
            .hit(127 + i, i + 1)
            .on(When::Marker("stop move"), Command::Local("slide", 0.))
            .on(
                When::Marker("muscle ready"),
                Command::Local("cancelReady", 1.),
            );
        if i == 0 {
            a = a.enter(Command::Local("aim", target as f64));
        }
        stages.push(a);
    }
    Ok(stages)
}
fn shift_fx(name: &str) -> Effect {
    Effect::new(format!(
        "character/fighter/effect/animation/lightningshift/lightningshift{name}_00.ani"
    ))
}
fn strike(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let i = t.index;
    match s {
        Signal::Enter => {
            let q = w.targets()[t.value("aim") as usize].pose;
            let p = t.pose;
            let dir = if q.x == p.x {
                p.dir
            } else if q.x > p.x {
                1
            } else {
                -1
            };
            let x = q.x - dir as f64 * field(m, 2);
            let y = q.y + if i == 0 { 0. } else { 1. };
            let z = q.z + if i == 4 { field(m, 6) } else { 0. };
            if i < 7 && i != 5 {
                let mut dash = shift_fx("dasheffect01").behind().rate(1.).at(0., 1., -p.z);
                dash.face = Some(dir);
                out.push(dash.into());
            }
            out.extend([
                Command::Face(dir),
                Command::Position([x, y, z]),
                Command::Local("origin", x),
                Command::Local("slide", if matches!(i, 1 | 3 | 5) { 1. } else { 0. }),
            ]);
            if i == 7 {
                out.push(shift_fx("attack08effect").at(t.value("ox"), 1., -z).into());
            } else if (p.x - q.x).abs() > field(m, 7) {
                let mut trail = shift_fx("dasheffect02").at(0., 1., 53. - z);
                let degrees = ((lane(y) - p.y).atan2(edge(x) - p.x) * 180. / PI).trunc();
                trail.angle_rad = (degrees + if dir < 0 { 180. } else { 0. }) * PI / 180.;
                out.push(trail.into());
            }
        }
        Signal::Frame(f) => {
            let finish = i == 7;
            if let Some([x, y, z, ..]) = t.marker(
                f,
                if finish {
                    "create finish sub"
                } else {
                    "create normal sub"
                },
            ) {
                out.extend([
                    Command::Local("ox", *x),
                    Command::Local("oy", *y),
                    Command::Local("oz", *z),
                ]);
                if finish {
                    out.push(
                        shift_fx("hiteffect02hsmokeback")
                            .at(*x, *y - 1., -t.pose.z)
                            .rate(1.)
                            .behind()
                            .into(),
                    );
                }
            }
        }
        Signal::Update if t.value("slide") > 0. => {
            let sec = (t.elapsed - w.dt()).max(0.) * 0.001;
            let dx = ((field(m, 4) * t.rate).trunc() * sec
                + 0.5 * (field(m, 5) * t.rate).trunc() * sec * sec)
                .round();
            out.push(Command::Position([
                t.value("origin") + t.pose.dir as f64 * dx,
                t.pose.y,
                t.pose.z,
            ]));
        }
        Signal::Contact(_) if t.count == 1 => {
            let (x, y, z) = (t.value("ox"), t.value("oy"), t.value("oz"));
            out.push(shift_fx("hiteffect01").at(x, y + 1., z - t.pose.z).into());
            let id = if i == 7 { 109064738 } else { 109064737 };
            let key = format!("attack{}_sub", i + 1);
            let mut wave = Spawn::new(id, &key).at(x, y - 1., z);
            if i != 7 {
                wave = wave.motion(i).rate(t.rate);
                if let Some(atk) = w.library().object_attack(id, i + 1) {
                    wave = wave.strike(Strike::new(atk, key).pause(0.));
                }
            }
            for &index in &t.targets {
                wave = wave.on(When::Frame(0), Command::Remember(index));
            }
            out.push(wave.into());
        }
        Signal::Exit if i < 7 => {
            out.push(Command::Position([t.pose.x, t.pose.y, 0.]));
            out.push(if let Some(next) = choose(w, t.request(), Some(t)) {
                Command::Local("aim", next as f64)
            } else {
                Command::StopAfter
            });
        }
        _ => {}
    }
}

fn dance_fx(name: &str) -> Effect {
    Effect::new(format!(
        "character/fighter/effect/animation/lightningdance/{name}.ani"
    ))
}
fn sample(t: &Track, out: &mut Vec<Command>, after_hit: bool) -> u32 {
    let mut rng = SimRng::new(t.value("danceSeed") as u32);
    if after_hit {
        rng.next_u32();
    }
    let n = 1 + (rng.next_unit() * 3.) as u32;
    out.push(Command::Local("danceSeed", rng.state() as f64));
    n
}
fn relocate(w: &World, t: &Track, out: &mut Vec<Command>) {
    let vp = t.variant();
    let m = record(t.request().key);
    let count = row(m, t.request().level, 0) as i32 + [0, 4, -4][vp as usize];
    let index = t.value("step") as i32 + 1;
    let focus = t.value("focus") as usize;
    if index > count {
        out.push(Command::Finish);
        return;
    }
    let p = t.pose;
    let range = field(m, 0) + if vp == 1 { 210. } else { 0. };
    let mut targets: Vec<_> = w
        .targets()
        .iter()
        .enumerate()
        .filter_map(|(i, target)| {
            let q = target.pose;
            let dist = (q.x - p.x).hypot(q.y - p.y);
            (target.hp > 0
                && target.mode != "immune"
                && q.z <= field(m, 1)
                && (dist <= range || vp == 2 && i == focus))
                .then_some((i, dist))
        })
        .collect();
    if targets.is_empty() {
        out.push(Command::Finish);
        return;
    }
    if vp == 1 {
        targets.sort_by_key(|a| a.0 != t.value("first") as usize);
    } else {
        targets.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    let last = index == count;
    let target = if vp == 2 {
        Some(if targets.iter().any(|a| a.0 == focus) {
            focus
        } else {
            targets[0].0
        })
    } else if targets.len() == 1 {
        (index % 2 == 0 || focus != targets[0].0).then_some(targets[0].0)
    } else {
        let next = targets
            .iter()
            .position(|a| a.0 == focus)
            .map_or(0, |j| (j + 1) % targets.len());
        let mut id = targets[next].0;
        if last && vp == 1 {
            for &(i, _) in &targets {
                if w.targets()[i].start_hp > w.targets()[id].start_hp {
                    id = i;
                }
            }
        }
        Some(id)
    };
    let mut dir = p.dir;
    let (x, y) = if let Some(id) = target {
        let q = w.targets()[id].pose;
        if vp == 2 {
            dir = t.from.dir * if index % 2 == 1 { -1 } else { 1 };
        } else if q.x != p.x {
            dir = if q.x < p.x { -1 } else { 1 };
        }
        out.extend([
            Command::Local("focus", id as f64),
            Command::Local("targeted", 1.),
        ]);
        let offset = if vp == 2 { 110. } else { 64. };
        (q.x - dir as f64 * offset, q.y)
    } else {
        (t.from.x - dir as f64 * field(m, 0) * 0.5, t.from.y)
    };
    let motion = if target.is_none() {
        343
    } else if last {
        284
    } else if index % 2 == 1 {
        199
    } else {
        198
    };
    out.extend([
        Command::Local("step", index as f64),
        Command::Local("recoil", if target.is_none() { 1. } else { 0. }),
        Command::Face(dir),
        Command::Position([x, y, 0.]),
        Command::ObjectMotion(motion.to_string(), t.rate),
        Command::Defer,
    ]);
    if target.is_none() {
        let n = sample(t, out, t.value("targeted") > 0.);
        out.extend([
            dance_fx(&format!("lightningdancereturn_front{n}")).into(),
            dance_fx(&format!("lightningdancereturn_bottom{n}"))
                .behind()
                .into(),
        ]);
    }
    let (x, y) = (edge(x), lane(y));
    if vp != 2 && (x != p.x || y != p.y) {
        // Both ends extend past the actor. Only a recoil endpoint has a Y pad.
        // The line and the B impact always face right, even on a leftward kick.
        let pad = field(m, 14);
        let dx = x - p.x;
        let extension = if dx > 0. { pad } else { -pad };
        let span = dx + 2. * extension;
        let start_y = p.y + if t.value("recoil") > 0. { pad } else { 0. };
        let end_y = y + if target.is_none() { pad } else { 0. };
        let degrees = ((end_y - start_y).atan2(span) * 180. / PI).trunc();
        let mut line = dance_fx("speedlinea_00")
            .at((p.x - extension - x) * dir as f64, start_y - y, 53.)
            .draw_scale((span.abs() / 402.).max(0.3), 1.);
        line.angle_rad = -((degrees + 360.) % 360.) * PI / 180.;
        line.face = Some(1);
        out.push(Command::Local("lineAngle", line.angle_rad));
        out.push(line.into());
    } else {
        out.push(Command::Local("lineAngle", 0.));
    }
    out.push(voice("R_LIGHTNING_DANCE"));
}
fn dance(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let opener = t.value("step") == 0.;
    // Launch and contact occupy one update of each dash. Keep that
    // update out of the movement timer, separate from target hit stop.
    let interval = (field(record(t.request().key), 10) / t.rate - w.dt()).max(w.dt());
    match s {
        Signal::Enter => out.push(Command::Local(
            "danceSeed",
            (w.seed() ^ t.origin.cast as u32) as f64,
        )),
        Signal::Contact(i) => {
            if opener && t.count == 1 {
                let [x, y, z] = t.impact.map(f64::floor);
                out.extend([
                    Command::Local("focus", i as f64),
                    Command::Local("first", i as f64),
                    dance_fx("firsthiteffect_00")
                        .at((x - t.pose.x) * t.pose.dir as f64, y - t.pose.y, z)
                        .into(),
                    voice("FT_LIGHTNING_DANCE"),
                ]);
            } else if !opener {
                let n = sample(t, out, false);
                let m = record(t.request().key);
                let (x, z) = (field(m, 15), field(m, 16));
                let [sample] = w.effect_samples();
                let mut burst = dance_fx(&format!("hiteffecta{n}")).at(x, 0., z);
                burst.angle_rad = (sample * 360.).floor() * PI / 180.;
                let mut slash = dance_fx(&format!("hiteffectb{n}_00")).at(x, 0., z);
                slash.face = Some(1);
                slash.angle_rad = t.value("lineAngle");
                out.extend([Command::ConsumeSamples(1), burst.into(), slash.into()]);
            }
            if t.variant() == 2 {
                out.push(Command::Status(i, "shock", 10000.));
            }
        }
        Signal::Update if opener => {
            let lead = if t.variant() == 2 { 1. } else { 3. };
            if t.count > 0 && t.elapsed + w.dt() >= t.frame_start(3) + lead * interval {
                relocate(w, t, out);
            } else if t.count == 0 && t.variant() == 1 && t.elapsed >= t.limit {
                out.push(Command::Cooldown(68, (t.start + 3000. - w.now()).max(0.)));
            }
        }
        Signal::Update => {
            if t.value("targeted") > 0. {
                out.extend([
                    Command::Local("targeted", 0.),
                    Command::Targeted(
                        t.value("focus") as usize,
                        Strike::new(19, 1).pause(if t.variant() == 2 { 50. } else { 100. }),
                    ),
                ]);
            }
            let key = if t.value("recoil") > 0. {
                "away"
            } else {
                "toward"
            };
            let ms = t.value(key) + w.dt();
            out.push(Command::Local(key, ms % interval));
            if ms >= interval {
                relocate(w, t, out);
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    if t.skill() == 123 {
        strike(w, t, s, out)
    } else {
        dance(w, t, s, out)
    }
}
