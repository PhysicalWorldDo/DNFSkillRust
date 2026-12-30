//! Independent remote attacks, their control effects and follow-up receivers.
use super::{
    spirit::{phase, spirit, strike},
    *,
};
use crate::common::{
    area::{gather, strongest},
    group::multi,
};

pub(super) fn summon(w: &World, r: Request) -> Vec<Command> {
    let v = r.variant;
    let d = |i| field(record(r.key), i);
    let speed = rate(w, r.key);
    let obj = match r.key.id {
        294 => {
            let mut cut = Spawn::new(109037715, "")
                .at(d(3) + if v == 1 { 75. } else { 0. }, -1., 0.)
                .motion([0, 2, 3][v as usize])
                .rate(if v == 1 { speed * 2. } else { speed });
            cut.stage.substep_while_idle = true;
            cut
        }
        298 => {
            let target = strongest(w, d(0) * if v == 2 { 1.5 } else { 1. });
            let mut p = w.actor().pose;
            if let Some(i) = target {
                p.x = w.targets()[i].pose.x;
                p.y = w.targets()[i].pose.y;
            } else {
                p.x += p.dir as f64 * d(2);
            }
            p.z = d(1);
            let mut strike = Spawn::new(109037667, "")
                .from(p)
                .motion(if v == 2 { 2 } else { 0 })
                .rate(speed * d(9) / 100.)
                .on(
                    When::Enter,
                    Command::Local("victim", target.map_or(-1., |i| i as f64)),
                );
            strike.stage.substep_while_idle = true;
            strike
        }
        301 => {
            let mut spin = Spawn::new(109037668, "")
                .at(if v == 1 { -d(5) - 600. } else { d(5) }, -1., 0.)
                .motion(if v == 1 { 3 } else { 0 })
                .rate(speed * if v == 1 { 1.5 } else { 1. });
            if v == 1 {
                spin.face = Some(-w.actor().pose.dir);
            }
            spin.stage.substep_while_idle = true;
            spin
        }
        _ => unreachable!(),
    };
    let mut ops = vec![spirit(obj).into()];
    if (r.key.id, v) == (301, 2) {
        let old = if w.has("phantomWind") {
            w.var("windHaste")
        } else {
            0.
        };
        ops.extend([
            Command::Buff("phantomWind", d(17)),
            Command::Set("windHaste", (old + 5.).min(d(16) * 5.)),
        ]);
    }
    ops
}

fn circle(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let v = t.variant();
    let r = t.request();
    let name = t.motion.clock.path.rsplit('/').next().unwrap_or_default();
    let scale = field(record(r.key), 1) / 100.;
    match (t.object, s) {
        (Some(109037715), Signal::Frame(f)) => {
            let fx = if name == "vsspinningslashatt1_body.ani" && f == if v == 1 { 0 } else { 4 } {
                Some("vsspinningslashatt1_01")
            } else if name == "vsspinningslashfinish_body.ani" && f == 0 {
                Some("vsspinningslashfinish_06")
            } else {
                None
            };
            if let Some(n) = fx {
                out.push(Effect::new(n).at(0., 1., 0.).scale(scale).into());
            }
        }
        (Some(109037715), Signal::Enter) if v != 2 => {
            let mut h = strike(w, t, if v == 1 { 2 } else { 0 }, "attack1");
            h.scale = scale;
            if v == 1
                && let Some(first) = anchor(t, "start attack")
            {
                // Observed spin contacts at 159, 267 and 375 ms at 321%.
                let n = multi(w, r, "attack1").0;
                h = h.pause(0.).pulses(n, 108. * 3.21 / t.rate);
                out.extend([Command::Install(h), Command::PulseStart(first)]);
            } else {
                out.push(Command::Install(h));
            }
        }
        (Some(109037715), Signal::Update) if t.value("stage") == 0. => {
            if v == 1
                && t.value("wind") == 0.
                && anchor(t, "start attack").is_some_and(|n| t.elapsed >= n)
            {
                let mut wind = Spawn::new(109049802, "")
                    .from(t.pose)
                    .at(10., -1., 0.)
                    .scale(scale * 0.9);
                wind.stage.substep_while_idle = true;
                out.extend([Command::Local("wind", 1.), wind.into()]);
            }
            if t.elapsed < t.limit {
                return;
            }
            if v == 2 {
                phase(w, t, 4, t.rate, out);
                let mut projectile = Spawn::new(109129178, 2)
                    .from(t.pose)
                    .at(0., 1., 0.)
                    .map_hit(|hit| hit.pause(30.))
                    .life(720.);
                projectile.stage.substep_while_idle = true;
                out.push(projectile.into());
            } else {
                let dx = field(record(r.key), 4) - if v == 1 { 100. } else { 0. };
                out.extend([Command::Move([dx, 0., 0.]), Command::Rebase]);
                phase(w, t, 1, t.rate, out);
                let mut finish = strike(w, t, if v == 1 { 3 } else { 1 }, "attack2");
                finish.scale = scale;
                out.push(Command::Install(finish));
            }
        }
        (Some(109129178), Signal::Update) => {
            // Samples advance about 54, 135 and 540 px after 40, 80 and
            // 210 active ms. After travelling the skill range the projectile
            // stays at the endpoint for the rest of its lifetime.
            let ms = t.elapsed;
            let dx = (ms + 0.008 * ms * ms).round().min(field(record(r.key), 20));
            out.push(Command::Move([dx, 0., 0.]));
        }
        (Some(109049802), Signal::Update) if t.value("stage") < 2. => {
            gather(w, out, t.pose.x, t.pose.y, 275., 400.);
            if t.elapsed < t.limit {
                return;
            }
            // Start, loop and end are successive motions of the same wind.
            // Its damage clock starts only when the first loop opens.
            let (n, ms) = multi(w, r, "darkwind");
            if t.value("stage") == 0. {
                phase(w, t, 1, 1., out);
                let mut hit = strike(w, t, 0, "darkwind")
                    .pause(0.)
                    .radius(225.)
                    .pulses(n, ms);
                hit.scene_clock = true;
                let start = w.now() - t.start;
                out.extend([
                    Command::Install(hit),
                    Command::PulseStart(start),
                    Command::Local("windStart", start),
                ]);
            } else if w.now() - t.start - t.value("windStart") >= (n - 1) as f64 * ms {
                out.push(Command::Close);
                phase(w, t, 2, 1., out);
            } else {
                phase(w, t, 1, 1., out);
            }
        }
        _ => {}
    }
}

fn spin(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object != Some(109037668) {
        return;
    }
    let r = t.request();
    let v = t.variant();
    let key = if v == 2 { "addwindattack" } else { "attack" };
    let d = |i| field(record(r.key), i);
    let scale = d(0) / 100. * if v == 1 { 1.3 } else { 1. };
    match s {
        Signal::Enter => {
            let mut hit = strike(w, t, 0, key);
            hit.scale = scale;
            out.push(Command::Install(hit));
        }
        Signal::Frame(f) => {
            let part = t.value("stage") as usize;
            if v == 1 && part == 2 && f == 0 {
                for (layer, depth) in [("lastwindfront_00", 1), ("lastwindbottom_00", -3)] {
                    out.push(
                        Effect::new(layer)
                            .rate(1.)
                            .at(190., 1., 0.)
                            .depth(depth)
                            .into(),
                    );
                }
            }
            if part == 0 && f == 2 || part > 0 && f == 0 {
                let name = [
                    "windspiritvsaeffect_11",
                    "windspiritvsbeffect_00",
                    "windspiritvsceffect_00",
                ][part];
                out.push(Effect::new(name).at(0., 2., 0.).scale(scale).into());
            }
        }
        Signal::Update => {
            // Each victim's follow-ups use elapsed spin time. Hit stop on
            // this or another target also freezes pending submissions.
            if !t.first_contact.is_empty() {
                let (n, ms) = multi(w, r, key);
                for (&i, &contact) in &t.first_contact {
                    for j in 1..n {
                        let at = contact + j as f64 * ms;
                        if at > t.active_ms || at <= t.active_ms - w.dt() {
                            continue;
                        }
                        let mut hit = Strike::new(-1, key).pause(0.);
                        hit.sound = t.table.as_ref().and_then(|a| a.sound.clone());
                        out.push(
                            Spawn::new(30582, "")
                                .strike(hit)
                                .lock(i)
                                .hide()
                                .life(1.)
                                .into(),
                        );
                    }
                }
            }
            let stage = t.value("stage") as usize;
            gather(w, out, t.pose.x, t.pose.y, 240., 400.);
            if stage >= 2 {
                return;
            }
            let dx = t.pose.dir as f64 * d(6);
            let start = anchor(t, "move").unwrap_or(t.limit);
            if t.elapsed >= start {
                let u = if t.elapsed >= t.limit {
                    1.
                } else {
                    ((t.elapsed - start) / d(7).min(t.limit - start)).min(1.)
                };
                out.push(Command::Position([
                    t.from.x + (dx * u * (2. - u) + 0.5).floor(),
                    t.pose.y,
                    t.pose.z,
                ]));
            }
            if t.elapsed >= t.limit {
                out.extend([Command::Rebase, Command::Local("stage", (stage + 1) as f64)]);
                if let Some(p) = w
                    .library()
                    .object_motion(109037668, stage + 1 + if v == 1 { 3 } else { 0 })
                {
                    out.push(Command::ObjectMotion(p.into(), t.rate));
                }
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match t.skill() {
        294 => circle(w, t, s, out),
        301 => spin(w, t, s, out),
        298 => super::sudden::event(w, t, s, out),
        _ => {}
    }
}
