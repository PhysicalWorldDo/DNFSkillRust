//! Shock Wave Area and Indra's Net. Ring strikes belong to each receiver.
use super::*;
use crate::common::{area::strongest_in_reach, group::multi};
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    if r.key.id == 57 {
        return vec![
            Stage::new(327).frame(
                0,
                Effect::new("normal/skin/shockwaveareanewskinbottom_10").depth(-3),
            ),
            Stage::new(328).rate(1.).ms(field(record(r.key), 4)),
        ];
    }
    let mut a = Stage::new(131)
        .rate(rate(w, r.key) * 1.5)
        .frame(0, Effect::new("indaramangnewskinfront_00").at(0., 1., 0.))
        .frame(0, Effect::new("indaramangnewskinbottom_04").depth(-3));
    if r.variant == 1 {
        a = a.frame(
            8,
            Effect::new("lastexplosionbottom_00")
                .depth(-3)
                .rate(1.)
                .at(300., 0., 0.),
        );
    }
    if r.variant == 2 {
        a = a.enter(Command::Cooldown(57, 0.));
    }
    vec![a]
}
fn receiver(i: usize, key: &str) -> Spawn {
    let mut hit = Strike::new(-1, key).pause(0.);
    hit.sound = Some(String::new());
    Spawn::new(30582, "").strike(hit).lock(i).life(65.).hide()
}
fn shock_field(w: &World, t: &Track, pos: &[f64], out: &mut Vec<Command>) {
    let thunder = learned(w, 230) > 0;
    let v = t.variant();
    let mut p = t.pose;
    // Direct casts in all three forms use the actor's marker, even on a miss.
    p.x += p.dir as f64 * pos[0];
    p.y += pos[1];
    p.z += pos[2];
    let scale = if v == 1 { 1.25 } else { 1. };
    let mode = if thunder { "awaken" } else { "normal" };
    out.push(Effect::new(format!("passiveobject/character/swordman/animation/shockwavearea/{mode}/wave/shockwaveareanewbottom_06.ani"))
        .at(pos[0], pos[1] + 1., pos[2]).rate(1.).depth(-3).scale(scale).into());
    let mut o = Spawn::new(109073695, "attack1")
        .motion(thunder as usize)
        .from(p)
        .scale(scale);
    if v == 2 {
        o = o.map_hit(|mut h| {
            h.key.clear();
            h.sound = Some(String::new());
            h.pause(0.)
        });
    }
    out.push(o.into());
}
fn ring(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let i = t.value("receiver") as usize;
    if w.targets()[i].hp == 0 || w.actor().hp == 0 {
        return;
    }
    match s {
        Signal::Trigger("pulse") => out.push(receiver(i, "attack2").into()),
        Signal::Exit => {
            let height = (w.targets()[i].hurt()[5] * 0.7).round();
            let mode = if learned(w, 230) > 0 {
                "awaken"
            } else {
                "normal"
            };
            for (name, z) in [("front_05_01", 1), ("back_00_01", -1)] {
                let mut e=Effect::new(format!("character/swordman/effect/animation/shockwavearea/new/{mode}/ring/shockwavearearingexplosion{name}.ani"))
                    .at(0.,0.,height).rate(1.).depth(z).scale(height/70.);
                e.target = Some(i);
                e.face = Some(1);
                out.push(e.into());
            }
            out.push(receiver(i, "finish").into());
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.stage.name == "shockRing" {
        return ring(w, t, s, out);
    }
    if t.stage.name == "indra" {
        let i = t.value("receiver") as usize;
        if w.actor().hp == 0 || w.targets()[i].hp == 0 {
            return;
        }
        match s {
            Signal::Trigger("pulse") => out.push(receiver(i, "attack").into()),
            Signal::Exit => {
                for (layer, depth) in [("front_05", 1), ("back_01", -1)] {
                    let mut fx = Effect::new(format!(
                        "passiveobject/character/swordman/animation/indaramang/indaramangsphereexplosion{layer}.ani"
                    )).depth(depth).rate(1.);
                    fx.target = Some(i);
                    out.push(fx.into());
                }
                out.push(receiver(i, "finish").into());
            }
            _ => {}
        }
        return;
    }
    let r = t.request();
    let v = t.variant();
    let data = |i| field(record(r.key), i);
    match (t.skill(), t.object, s) {
        (57, None, Signal::Frame(f)) => {
            if let Some(pos) = t.marker(f, "CreateShockWaveAreaObject") {
                shock_field(w, t, pos, out);
            }
        }
        (57, Some(30582), Signal::Contact(i)) if t.strike().is_some_and(|s| s.key == "attack2") => {
            out.push(Command::Status(i, "overpower", 1200.))
        }
        (57, Some(109073695), Signal::Contact(i)) => {
            out.push(Command::Status(i, "overpower", 1200.));
            let mut timer = Stage::timer("shockRing", if v == 1 { 0. } else { data(1) })
                .enter(Command::Local("receiver", i as f64));
            if v == 1 {
                out.push(brands(w, 5.));
            } else {
                timer.substep_while_idle = true;
                timer = timer.pulses("pulse", 0., data(3), multi(w, r, "attack2").0);
            }
            out.push(timer.timeline());
        }
        (234, None, Signal::Frame(f)) if t.marker(f, "create Explosion").is_some() => {
            out.push(Command::Local("sent", 1.));
            if v == 1 {
                let mut field = Spawn::new(109070314, "finish")
                    .x(data(5))
                    .scale(1.2)
                    .map_hit(|h| h.pause(10.));
                field.stage.substep_while_idle = true;
                out.push(field.into());
            } else {
                let behind = if v == 2 { data(8) } else { 30. };
                if let Some(i) = strongest_in_reach(w, 600., behind) {
                    let (n, interval) = multi(w, r, "attack");
                    let mut timer = Stage::timer("indra", data(6) + data(2))
                        .enter(Command::Local("receiver", i as f64))
                        .pulses("pulse", data(6), interval, n);
                    timer.substep_while_idle = true;
                    out.push(timer.timeline());
                }
            }
        }
        (234, Some(_), Signal::Enter)
            if v == 2 && t.strike().is_some_and(|s| s.key == "finish") =>
        {
            out.push(Command::Local("spent", w.var("brands")));
            consume(w, out);
        }
        (234, Some(_), Signal::Contact(i)) => {
            out.push(Command::Electric(i, row(record(r.key), r.level, 11)));
            if v == 1 {
                out.push(brands(w, 5.));
            }
            if v == 2 {
                let hold = if t.strike().is_some_and(|s| s.key == "attack") {
                    data(2)
                } else {
                    t.value("spent") * data(14)
                };
                if hold > 0. {
                    out.push(Command::Status(i, "overpower", hold));
                }
            }
        }
        _ => {}
    }
}
