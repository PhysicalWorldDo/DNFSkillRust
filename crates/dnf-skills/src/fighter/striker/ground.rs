use super::*;

const DUST: &str = "character/fighter/effect/animation/damagelowkick/damagelowkick_";
fn kick_fx(suffix: &str, x: f64, y: f64, z: f64) -> Effect {
    Effect::new(format!("{DUST}{suffix}.ani"))
        .at(x, y, z)
        .rate(1.)
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    let d = |i| field(m, i);
    match r.key.id {
        2 => {
            let mut crouch = Stage::new(0).rate(1.).ms(v(0));
            if w.actor().gait.moving() && w.x_axis() != 0 {
                // Crouch inherits the unscaled walk or dash impulse once.
                let speed = if w.actor().gait == dnf_sim::world::Gait::Run {
                    286.
                } else {
                    143.
                };
                crouch = crouch.travel(Travel::Slide {
                    speed,
                    duration: -1000. * speed / v(1),
                });
            }
            let shoulder = Stage::new("dashAttack")
                .hit("dashInfo", 1)
                .enter(voice("R_FT_PAM_BREAST"));
            vec![crouch, shoulder]
        }
        4 => {
            let neo = learned(w, 122) > 0;
            let rate = speed(w, v(0));
            let stage = Stage::new(if neo { 302 } else { 1 }).rate(rate).hit(0, 1);
            vec![if neo { stage } else { stage.whole() }]
        }
        5 => vec![
            Stage::new(2)
                .armor()
                .hit(1, "attack")
                .rate(speed(w, v(0)))
                .frame(0, voice("FT_UPPER_READY"))
                .frame(1, voice("FT_UPPER_SWING"))
                .frame(1, voice("SWING_UPPER")),
        ],
        6 => vec![Stage::new(3).hit(2, 1).rate(speed(w, v(0)))],
        13 => vec![
            Stage::new(375).ms(d(0) / speed(w, 0.)),
            Stage::new(376).ms(d(1) / speed(w, 0.)),
        ],
        _ => unreachable!(),
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    let d = |i| field(m, i);
    if t.object.is_some() {
        if matches!(t.skill(), 4 | 6)
            && s == Signal::Update
            && let Some(a) = w.active().filter(|a| a.origin.cast == t.origin.cast)
        {
            for &i in &a.targets {
                out.push(Command::Remember(i));
            }
        }
        if t.skill() == 13
            && let Signal::Contact(i) = s
        {
            out.push(Command::Chance(
                v(0) / 1000.,
                vec![Command::Status(i, "blind", v(3))],
            ));
        }
        return;
    }
    match (t.skill(), s) {
        (2, Signal::Button("jump")) if t.index == 0 => out.push(Command::Finish),
        (2, Signal::Button("X")) if t.index == 0 => {
            out.extend([Command::Local("shoulder", 1.), Command::Next])
        }
        (2, Signal::Exit) if t.index == 0 && t.value("shoulder") == 0. => {
            out.extend([Command::Buff("standGuard", d(0)), Command::StopAfter])
        }
        (5, Signal::Update) if t.frame >= 2 => {
            // The slide starts 400 ms into the unscaled clip, while frame 2
            // is still visible. Use the motion clock so hit stop freezes it.
            let sec = (t.elapsed.min(t.limit) - 400. / t.rate).clamp(0., d(0)) * 0.001;
            let dx = (d(1) * t.rate).trunc() * sec + 0.5 * (d(2) * t.rate).trunc() * sec * sec;
            out.push(Command::Position([
                t.from.x + t.from.dir as f64 * dx.round(),
                t.pose.y,
                t.pose.z,
            ]));
        }
        (4 | 6, Signal::Frame(f)) => {
            if let Some(&[x, y, z, ..]) = t.marker(f, "create sub") {
                out.extend([
                    Command::Local("sub", 1.),
                    Command::Local("x", x),
                    Command::Local("y", y),
                    Command::Local("z", z),
                ]);
                if t.skill() == 6 {
                    out.push(kick_fx("dust", x, y, z).into());
                }
            }
        }
        (4 | 6, Signal::Contact(i)) => {
            if t.skill() == 4 {
                out.push(Command::Chance(
                    v(2) / 1000.,
                    vec![Command::Status(i, "slow", v(4))],
                ));
            }
            if t.value("sub") == 1. {
                let (x, y, z) = (t.value("x"), t.value("y"), t.value("z"));
                let mut obj = if t.skill() == 6 {
                    out.push(kick_fx("floorsmoke_00", x, y, z).behind().into());
                    let mut floor = Spawn::new(26802, "").depth(-2);
                    floor.stage.substep_while_idle = true;
                    floor
                } else {
                    Spawn::new(26803, "").motion(usize::from(learned(w, 122) > 0))
                };
                for &i in &t.targets {
                    obj = obj.on(When::Enter, Command::Remember(i));
                }
                out.push(
                    obj.at(x, y, z)
                        .strike(Strike::new("", "attack1_sub"))
                        .into(),
                );
                out.push(Command::Local("sub", 2.));
            }
        }
        (13, Signal::Frame(f)) if t.index == 1 => {
            if let Some(&[x, y, z, ..]) = t.marker(f, "create sand") {
                let mut sand = Spawn::new(21004, "")
                    .cue_on_spawn()
                    .strike(Strike::new("", "attack"))
                    .at(x, y, z)
                    .scale(d(2) / 100.);
                sand.stage.substep_while_idle = true;
                out.push(sand.into());
            }
        }
        _ => {}
    }
}
