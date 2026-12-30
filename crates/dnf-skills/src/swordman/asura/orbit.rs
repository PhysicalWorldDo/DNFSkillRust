//! Immobility Wave. The visible sphere, repeated damage and final burst are
//! independent objects. Only the first two forms keep the actor channeling.
use super::*;
use crate::common::group::multi;
const SPHERE: u32 = 109064057;
const DAMAGE: u32 = 109073692;
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if w.var("brands") <= 0. {
        return Err("brands");
    }
    let mut p = vec![Stage::new(321)];
    if r.variant != 2 {
        p.extend([Stage::new(322).ms(f64::INFINITY), Stage::new(323)]);
    }
    if r.variant == 1 {
        for a in &mut p {
            a.invincible = true;
        }
    }
    Ok(p)
}
fn start(w: &World, t: &Track, out: &mut Vec<Command>) {
    let Some(at) = t.marker(0, "CreateWaveSpinAreaObject") else {
        return;
    };
    let v = t.variant();
    let data = |i| field(record(t.request().key), i);
    // VP2 scales the entire rotation, leaving the final half-interval
    // intact. The damage object's individual pulses use whole milliseconds.
    let speed = if v == 2 { data(15) / 100. } else { 1. };
    let tail = data(2) / 2.;
    let rotation = (data(2) * data(3) + tail) * speed;
    let interval = ((rotation - tail) / data(3)).floor();
    let span = interval * data(3);
    let fall = 300. * speed;
    let wind = rotation - fall;
    let power = 1. + data(3 + w.var("brands") as usize) / 100.;
    let mut p = t.pose;
    p.x += p.dir as f64 * at[0];
    p.z = data(1);
    p.dir = 1;
    consume(w, out);
    let mut orbit = Stage::timer("orbit", f64::INFINITY);
    orbit.substep_while_idle = v == 2;
    out.extend([
        Command::Local("sent", 1.),
        Spawn::new(SPHERE, "")
            .from(p)
            .motion((learned(w, 230) > 0) as usize)
            .life(300. + wind + fall + 400.)
            .scale(0.001)
            .on(When::Enter, Command::Local("fall", fall))
            .into(),
        orbit
            .enter(Command::Position([p.x, p.y, p.z]))
            .enter(Command::Face(1))
            .enter(Command::Local("fall", fall))
            .enter(Command::Local("wind", wind))
            .enter(Command::Local("tranceAt", 700. * speed))
            .enter(Command::Local("power", power))
            .enter(Command::Local("span", span))
            .enter(Command::Local("interval", interval))
            .timeline(),
    ]);
}
fn scale(t: &Track) -> f64 {
    if t.variant() == 1 { 1.2 } else { 1. }
}
fn fx(w: &World, t: &Track, name: &str, depth: i32) -> Effect {
    let kind = if learned(w, 230) > 0 {
        "blueball"
    } else {
        "ball"
    };
    let mut fx = Effect::new(format!("wavespinarea{kind}{name}_00"))
        .rate(1.)
        .depth(depth)
        .at(0., depth as f64, 0.)
        .scale(scale(t));
    fx.face = Some(1);
    fx
}
fn sphere(w: &World, t: &Track, out: &mut Vec<Command>) {
    let age = w.now() - w.dt() - t.start;
    if age <= 1e-7 {
        return;
    }
    if t.value("born") == 0. {
        out.extend([
            Command::Local("born", 1.),
            fx(w, t, "starteffect", 1).into(),
        ]);
    } else if t.value("floors") == 0. {
        out.push(Command::Local("floors", 1.));
        let floor = if learned(w, 230) > 0 {
            "light/holdfloor"
        } else {
            "holdfloor"
        };
        for target in w.targets() {
            let x = target.pose.x - t.pose.x;
            let y = target.pose.y - t.pose.y;
            if target.hp > 0 && x.abs() <= 200. * scale(t) && y.abs() <= 70. * scale(t) {
                out.push(
                    Effect::new(format!(
                        "character/swordman/effect/animation/wavespinarea/{floor}.ani"
                    ))
                    .at(x, y, -t.pose.z)
                    .rate(1.)
                    .depth(-3)
                    .into(),
                );
            }
        }
    }
    let fall = t.value("fall");
    let left = if t.value("shrink") > 0. {
        fall - (age - t.value("shrink"))
    } else {
        fall
    };
    if left > 1e-7 {
        let percent = (age / 300.).min(1.).min(left / fall);
        out.push(Command::Scale(
            (((percent * 100. + 1e-7).trunc() / 100.) * scale(t)).max(0.001),
        ));
    }
}
fn timeline(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let age = t.elapsed - w.dt();
    let factor = scale(t);
    let get = |id| {
        w.objects()
            .iter()
            .find(|o| o.track.origin.cast == t.origin.cast && o.track.object == Some(id))
            .map(|o| &o.track)
    };
    match s {
        Signal::Update if age >= 300. - 1e-7 => {
            if t.value("attack") == 0. {
                out.push(Command::Local("attack", age));
                out.push(
                    Spawn::new(DAMAGE, "attack")
                        .from(t.pose)
                        .frame_boxes()
                        .scale(factor)
                        .life(t.value("span"))
                        .pulses(multi(w, t.request(), "attack").0, t.value("interval"))
                        .on(When::Enter, Command::Local("power", t.value("power")))
                        .into(),
                );
                return;
            }
            let dt = age - t.value("attack");
            let early = w.active().is_some_and(|actor| {
                actor.origin.cast == t.origin.cast && actor.value("detonate") != 0.
            });
            if !early && dt >= t.value("tranceAt") && t.value("trance") == 0. {
                out.extend([
                    Command::Local("trance", 1.),
                    fx(w, t, "tranceeffect", -1).into(),
                ]);
            }
            if (early || dt >= t.value("wind")) && t.value("shrink") == 0. {
                out.extend([
                    Command::Local("shrink", age),
                    fx(w, t, "endeffect", 1).into(),
                ]);
                if let Some(o) = get(SPHERE) {
                    out.push(Command::Object(
                        o.origin.entity,
                        vec![Command::Local("shrink", age)],
                    ));
                }
            }
            if t.value("shrink") > 0. && age - t.value("shrink") >= t.value("fall") - 1e-7 {
                out.push(Command::Next);
            }
        }
        Signal::Exit => {
            if let Some(o) = get(DAMAGE) {
                // End on the next object update, retaining the removal event.
                out.push(Command::Object(
                    o.origin.entity,
                    vec![Command::Limit(o.elapsed)],
                ));
            }
            if let Some(o) = get(SPHERE) {
                if t.value("shrink") == 0. || w.actor().hp == 0 {
                    out.push(Command::RemoveEntity(o.origin.entity));
                } else {
                    out.push(Command::Object(
                        o.origin.entity,
                        vec![Command::Limit(o.elapsed + 300.)],
                    ));
                }
            }
            if w.actor().hp == 0 {
                return;
            }
            if t.value("shrink") == 0. {
                out.push(fx(w, t, "endeffect", 1).into());
            }
            let mut burst = Spawn::new(109073693, "finish")
                .motion(if learned(w, 230) > 0 { 2 } else { 0 })
                .from(t.pose)
                .at(0., 3., 0.)
                .scale(factor)
                .on(When::Enter, Command::Local("power", t.value("power")));
            burst.stage.substep_while_idle = true;
            out.push(burst.into());
            let (sin, cos) = (w.effect_samples::<1>()[0] * std::f64::consts::TAU).sin_cos();
            out.push(Command::ConsumeSamples(1));
            for (x, y, z) in [
                (52. * cos, 35. * cos, -58. * sin),
                (87. * cos, -52. * cos, 58. * sin),
                (200. * cos, -60. * sin, 0.),
            ] {
                let point = |a: f64| (a * factor + 0.5).floor();
                out.push(
                    fx(w, t, "boombdodge", 1)
                        .at(point(x), point(y), point(z))
                        .into(),
                );
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.stage.name == "orbit" {
        return timeline(w, t, s, out);
    }
    match (t.object, t.index, s) {
        (None, 0 | 1, Signal::Button("jump")) if t.variant() != 2 => {
            // The sphere continues to hit while shrinking. VP2 has already
            // released the caster, so the same input performs a normal jump.
            out.push(Command::Local("detonate", 1.));
        }
        (None, 0, Signal::Update) if t.value("sent") == 0. => start(w, t, out),
        (None, 0 | 1, Signal::Update) if w.timer("orbit").is_none() && t.variant() != 2 => {
            out.extend([Command::Goto(2), Command::Next])
        }
        (None, 1, Signal::Update) if t.elapsed >= t.motion.clock.duration_ms => out.extend([
            Command::Seek(0),
            Command::ClockAt(t.elapsed - t.motion.clock.duration_ms),
        ]),
        (Some(SPHERE), _, Signal::Update) => sphere(w, t, out),
        (Some(DAMAGE), _, Signal::Contact(i)) => out.push(Command::Status(i, "overpower", 1200.)),
        _ => {}
    }
}
