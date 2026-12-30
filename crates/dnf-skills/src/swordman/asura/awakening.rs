use super::*;
use crate::common::group::multi;
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    match r.key.id {
        243 => vec![
            Stage::new(155)
                .rate(1.)
                .frame(
                    5,
                    Effect::new("lightninggodback_29").behind().at(350., 1., 0.),
                )
                .frame(
                    5,
                    Effect::new("lightninggodbottom_03")
                        .depth(-3)
                        .at(350., 1., 0.),
                ),
        ],
        335 => {
            let p = w.actor().pose;
            let factor = |k: f64| (1000. + (rate(w, r.key) - 1.) * k).trunc() / 1000.;
            vec![
                Stage::new(279)
                    .rate(factor(200.))
                    .enter(Command::Local("originX", p.x))
                    .enter(Command::Local("originY", p.y)),
                Stage::new(280).rate(factor(500.)),
                Stage::new(281),
                Stage::new(282)
                    .rate(factor(600.))
                    .enter(Spawn::new(109061704, "finish").from(p).x(130.)),
            ]
        }
        338 => {
            let mut a = Stage::new(317).rate(1.).invincible();
            for (f, name, depth) in [
                (0, "startbacksun_03", -2),
                (0, "startbottom_38", -3),
                (0, "startcover_29", 2),
                (25, "attackbacklightning_25", -1),
                (25, "attackbottom_01", -3),
                (25, "attackfront_00", 1),
                (71, "endbottom_11", -3),
                (71, "endcover_25", 2),
                (93, "explosionbottom_09", -3),
                (93, "explosioncover_05", 2),
                (93, "explosionfront_13", 1),
            ] {
                a = a.frame(f, Effect::new(name).depth(depth));
            }
            if let Some(cue) = w.library().cue(r.key, "voice", 1) {
                a = a.frame(45, Command::Voice(cue.to_owned()));
            }
            vec![a]
        }
        _ => unreachable!(),
    }
}

fn trace(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    let x = t.value("originX");
    let y = t.value("originY");
    let dir = t.pose.dir as f64;
    let at = |dx: f64, dy: f64| Command::Position([x + dir * dx, y + dy, 0.]);
    match (t.index, s) {
        (1, Signal::Enter) => {
            let r = t.request();
            let m = record(r.key);
            let mut p = t.from;
            p.x = x;
            p.y = y;
            let count = multi(w, r, "attack").0;
            let interval = field(m, 13);
            out.push(
                Spawn::new(109063162, "attack")
                    .from(p)
                    .x(field(m, 14))
                    .frame_boxes()
                    .life(f64::from(count) * interval)
                    .pulses(count, interval)
                    .into(),
            );
        }
        (1, Signal::Frame(f)) => {
            if f != 0
                && t.motion
                    .markers
                    .iter()
                    .any(|m| m.frame == f && m.tag.to_ascii_lowercase().starts_with("traceback"))
            {
                out.push(
                    Effect::new(format!("traceback_{f:02}"))
                        .behind()
                        .at(0., -1., 0.)
                        .into(),
                );
            }
            if let Some(p) = t.marker(f, "move") {
                out.push(at(130. + p[0], p[1]));
            }
        }
        (2, Signal::Frame(0)) => {
            let mut front = Effect::new("tracefront_02").at(0., -1., 0.).rate(1.);
            front.face = Some(-t.pose.dir);
            out.extend([
                at(-97., -5.),
                Effect::new("traceendback").at(0., -1., 0.).behind().into(),
                front.into(),
            ]);
        }
        (2, Signal::Frame(f)) if t.marker(f, "stopMove").is_some() => {
            out.push(Command::Local("stopped", 1.))
        }
        (2, Signal::Travel) if t.value("stopped") == 0. => {
            out.push(at(-97. + (t.elapsed * 0.7).trunc().min(90.), -5.))
        }
        (3, Signal::Frame(0)) => {
            let dx = (x - t.pose.x) * dir + 130.;
            let dy = y - t.pose.y;
            out.extend([
                Effect::new("endbottom_05")
                    .at(dx, dy, 0.)
                    .rate(1.)
                    .depth(-3)
                    .into(),
                Effect::new("endback_01")
                    .at(dx, dy - 1., 0.)
                    .rate(1.)
                    .behind()
                    .into(),
            ]);
        }
        _ => {}
    }
}

fn god(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    const JUDGMENT: u32 = 109116383;
    let m = record(t.request().key);
    let dx = field(m, 0);
    match (t.object, s) {
        (None, Signal::Frame(f)) => {
            if t.marker(f, "Create Lightning God").is_some() {
                out.push(Spawn::new(25631, "").at(dx, 1., 0.).into());
            }
            if t.marker(f, "start Hold").is_some() {
                let mut judgment = Spawn::new(JUDGMENT, "")
                    .at(dx, 1., 0.)
                    .life(f64::INFINITY)
                    .strike(Strike::new("", "").pause(0.));
                judgment.stage.substep_while_idle = true;
                out.push(judgment.into());
            }
        }
        (Some(25631), Signal::Frame(f)) => {
            let finish = t.marker(f, "start Finish").is_some();
            if !finish && t.marker(f, "start Attack").is_none() {
                return;
            }
            let n = if finish { 2 } else { 1 };
            let Some(p) = w.library().object_motion(JUDGMENT, n) else {
                return;
            };
            let Some(a) = w.library().object_attack(JUDGMENT, n) else {
                return;
            };
            let Some(o) = w
                .objects()
                .iter()
                .find(|o| o.track.object == Some(JUDGMENT) && o.track.origin.cast == t.origin.cast)
            else {
                return;
            };
            let mut h = Strike::new(a, if finish { "finish" } else { "attack" }).pause(0.);
            let mut ops = vec![Command::ObjectMotion(p.into(), 1.)];
            if finish {
                h = h.pulses(field(m, 2) as u32, field(m, 1));
                ops.push(Effect::new("lightninggodhit_00").at(0., 1., 0.).into());
            }
            ops.extend([
                Command::Install(h),
                Command::Limit(if finish {
                    field(m, 1) * field(m, 2)
                } else {
                    f64::INFINITY
                }),
            ]);
            out.push(Command::Object(o.track.origin.entity, ops));
        }
        (Some(JUDGMENT), Signal::Contact(i)) => {
            if t.strike().is_some_and(|h| h.key != "finish") {
                out.push(Command::Status(i, "overpower", 1200.));
            }
            out.push(Command::Electric(i, field(m, 13)));
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.object, s) {
        (243, _, _) => god(w, t, s, out),
        (335, _, _) => trace(w, t, s, out),
        (338, None, Signal::Frame(f)) => {
            for (n, (tag, key)) in [
                ("createSwordShockWaveAttack", "attack1"),
                ("createSwordThunderAttack", "attack2"),
                ("createWaveExplosionAttack", "attack3"),
                ("createThunderExplosionAttack", "finish"),
            ]
            .into_iter()
            .enumerate()
            {
                if t.marker(f, tag).is_some() && t.value(tag) == 0. {
                    let (count, ms) = multi(w, t.request(), key);
                    out.extend([
                        Command::Local(tag, 1.),
                        Spawn::new(109061935 + n as u32, key)
                            .x(140.)
                            .pulses(count, ms)
                            .frame_boxes()
                            .into(),
                    ]);
                }
            }
        }
        _ => {}
    }
}
