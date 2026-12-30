//! Vajra's normal cloud and the continuous crimson volley.
use super::*;
use crate::common::{
    area::{strongest, strongest_in_reach},
    group::multi,
};
const RED: u32 = 109126668;
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let a = Stage::new(148)
        .rate((rate(w, r.key) * 1200.).trunc() / 1000.)
        .frame(0, Effect::new("vajra_start_eff_a").rate(1.));
    let stage = if r.variant == 2 {
        let delay = w
            .library()
            .object_motion(RED, 0)
            .and_then(|path| w.library().motion(r.key, path, 1.))
            .map_or(0., |m| m.clock.duration_ms)
            + field(m, 11);
        a.enter(
            Spawn::new(RED, "")
                .follow()
                .at(0., 0., 350.)
                .on(When::Enter, Command::Local("crimson", 1.)),
        )
        .enter(
            Stage::timer("redCloud", f64::INFINITY)
                .enter(Command::Local("round", delay))
                .enter(Command::Local("due", delay))
                .timeline(),
        )
    } else {
        let life = if r.variant == 1 {
            f64::INFINITY
        } else {
            field(m, 0)
        };
        let mut timer = Stage::timer("vajra", life)
            .enter(Command::Local("round", w.var("nextWave") + field(m, 9)));
        timer.substep_while_idle = true;
        a.enter(Spawn::new(38003, "").follow().at(0., 0., 350.))
            .enter(timer.timeline())
    };
    vec![stage]
}

fn normal(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let p = w.actor().pose;
    let target = strongest(w, 700.);
    let mut at = target.map_or(p, |i| w.targets()[i].pose);
    at.dir = p.dir;
    match s {
        Signal::Update if t.elapsed >= t.value("due") && w.flag("waveAttack") => {
            let m = record(r.key);
            if !w.objects().iter().any(|o| {
                o.track.origin.cast == t.origin.cast
                    && o.track.object == Some(38003)
                    && o.track.value("tail") > 0.
            }) {
                return;
            }
            let Some(i) = strongest_in_reach(w, field(m, 32), field(m, 32)) else {
                out.push(Command::Local("due", t.elapsed + field(m, 8)));
                return;
            };
            let [skin, x, z] = w.effect_samples::<3>();
            let mut start = p;
            start.x += (x * 100.).floor() - 50.;
            start.y -= 1.;
            start.z = 350. + (z * 10.).floor();
            let end = w.targets()[i].pose;
            let bolt = Spawn::new(38004, 1)
                .from(start)
                .motion(1 + (skin * 3.) as usize)
                .map_hit(|h| h.pause(0.))
                .on(When::Enter, Command::Local("bolt", 1.))
                .on(When::Enter, Command::Local("dropX", end.x))
                .on(When::Enter, Command::Local("dropY", end.y));
            out.extend([Command::ConsumeSamples(3), bolt.into()]);
            let index = t.value("index") as u32 + 1;
            if index < multi(w, r, "attack1").0 {
                out.extend([
                    Command::Local("index", index as f64),
                    Command::Local("due", t.elapsed + field(m, 8)),
                ]);
            } else {
                let due = t.value("round").max(t.elapsed + field(m, 8));
                out.extend([
                    Command::Local("index", 0.),
                    Command::Local("due", due),
                    Command::Local("round", due + field(m, 9)),
                ]);
            }
        }
        Signal::Exit => {
            out.push(Command::RemoveObjects(38003));
            if w.actor().hp > 0 {
                let (n, ms) = multi(w, r, "finish3");
                out.extend([
                    Spawn::new(38004, "finish1").from(at).radius(140.).into(),
                    Spawn::new(38017, "finish2")
                        .from(at)
                        .radius(190.)
                        .delay(270.)
                        .into(),
                    Spawn::new(38018, "finish3")
                        .from(at)
                        .radius(230.)
                        .delay(520.)
                        .pulses(n, ms)
                        .into(),
                ]);
            }
        }
        _ => {}
    }
}

fn ground(w: &World, i: usize, n: u32, out: &mut Vec<Command>) {
    if w.targets()[i].hp == 0 {
        return;
    }
    let layers = if n == 1 {
        [
            ("vajra_drop_bot_lightning", -3, 1.),
            ("vajra_bullet_finish", 1, 1.92),
        ]
    } else {
        [("vajracpattack_00", 1, 1.), ("vajracpbottom_00", -3, 1.)]
    };
    for (name, z, r) in layers {
        let mut e = Effect::new(name).rate(r).depth(z);
        e.target = Some(i);
        e.crimson = n == 1;
        out.push(e.into());
    }
    let mut hit = Strike::new(-1, n).pause(0.);
    hit.sound = Some(String::new());
    out.push(
        Spawn::new(30582, "")
            .strike(hit)
            .lock(i)
            .life(65.)
            .hide()
            .into(),
    );
}
fn red(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if matches!(s, Signal::Exit) {
        out.push(Command::RemoveObjects(RED));
        return;
    }
    if !matches!(s, Signal::Update) || t.elapsed < t.value("due") {
        return;
    }
    let Some(cloud) = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(RED) && o.track.value("tail") > 0.)
    else {
        return;
    };
    let r = t.request();
    let d = |i| field(record(r.key), i);
    if !w.flag("waveAttack") {
        let due = t.elapsed + d(8);
        out.extend([
            Command::Local("round", due),
            Command::Local("due", due),
            Command::Local("index", 0.),
        ]);
        return;
    }
    let k = multi(w, r, "attack1").0;
    let mut index = t.value("index") as u32;
    let mut round = t.value("round");
    let mut ops = vec![];
    let mut random = [0.; 3];
    let mut sequence = w.effect_sequence();
    let mut used = 0;
    for (i, target) in w.targets().iter().enumerate() {
        if target.hp == 0 || (target.pose.x - w.actor().pose.x).abs() >= d(32) {
            continue;
        }
        if index == 0 && ops.is_empty() {
            let mut e = Effect::new("vajra_maincloud_eff_a");
            e.crimson = true;
            ops.push(e.into());
        }
        if index < k {
            for sample in &mut random {
                *sample = sequence.next().unwrap();
            }
            used += 3;
            let suffix = ["a", "b", "c"][(random[0] * 3.) as usize];
            let mut e = Effect::new(format!("vajra_bullet_main_{suffix}"))
                .rate(1.)
                .at(
                    (random[1] * 100.).floor() - 50.,
                    -1.,
                    (random[2] * 10.).floor(),
                );
            e.glide = Some((i, d(11)));
            e.crimson = true;
            ops.push(e.into());
            out.push(
                Stage::timer("fallingBolt", d(11))
                    .enter(Command::Local("victim", i as f64))
                    .timeline(),
            );
        } else {
            ground(w, i, 2, out);
        }
    }
    out.push(Command::ConsumeSamples(used));
    out.push(Command::Object(cloud.track.origin.entity, ops));
    index += 1;
    if index >= k + multi(w, r, "attack2").0 {
        round += d(9);
        index = 0;
    }
    let offset = if index < k {
        index as f64 * d(8)
    } else {
        d(2) + (index - k) as f64 * d(8)
    };
    out.extend([
        Command::Local("round", round),
        Command::Local("index", index as f64),
        Command::Local("due", round + offset),
    ]);
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match t.stage.name.as_str() {
        "vajra" => return normal(w, t, s, out),
        "redCloud" => return red(w, t, s, out),
        "fallingBolt" if matches!(s, Signal::Exit) => {
            return ground(w, t.value("victim") as usize, 1, out);
        }
        _ => {}
    }
    match (t.object, s) {
        (Some(38004), Signal::Update) if t.value("bolt") != 0. => {
            let age = w.now() - t.start;
            let m = record(t.request().key);
            let u = (t.elapsed / field(m, 11)).min(1.);
            let origin = t.from;
            let lerp = |a: f64, b: f64| {
                if t.value("tail") != 0. {
                    b
                } else {
                    a + (b - a) * u
                }
            };
            out.push(Command::Position([
                lerp(origin.x, t.value("dropX")),
                lerp(origin.y, t.value("dropY")),
                lerp(origin.z, 0.),
            ]));
            if t.value("tail") == 0. && age >= field(m, 2) {
                tail(w, t, 5, out);
                let slot = w.library().object_attack(38004, 1).unwrap_or_default();
                out.push(Command::Install(Strike::new(slot, 2).pause(0.)));
            }
        }
        (Some(38003), Signal::Update) if t.value("lit") == 0. && t.elapsed >= 290. => {
            out.push(Command::Local("lit", 1.));
            out.push(
                Effect::new("vajra_maincloud_eff_b")
                    .behind()
                    .attach()
                    .into(),
            );
        }
        (Some(RED | 38003), Signal::Update) if t.value("tail") == 0. && t.elapsed >= t.limit => {
            tail(w, t, 1, out);
            out.extend([
                Command::ClockAt(t.elapsed - t.limit),
                Command::Limit(f64::INFINITY),
            ]);
        }
        (Some(_), Signal::Contact(i))
            if t.strike()
                .is_some_and(|s| !matches!(s.key.as_str(), "finish1" | "finish2")) =>
        {
            let r = t.request();
            out.push(Command::Electric(i, row(record(r.key), r.level, 7)));
        }
        _ => {}
    }
}
