//! Extreme Overkill (0:3:85). The sword stays with the actor until the
//! finishing swing or the linked Blood Majin Strike consumes it.
use super::*;
use crate::profile::{field, rate, record, row};

const SWORD: &str = "hellbenterSword";
const ERUPTION: u32 = 20052;
const BLADE: u32 = 1;
const MARK: u32 = 2;

fn art(name: &str) -> Effect {
    Effect::new(format!(
        "character/swordman/effect/animation/hellbenter/{name}.ani"
    ))
    .rate(1.)
}

fn layer(name: &str, group: u32, sustain: bool) -> Effect {
    let mut e = art(name);
    e.bound = true;
    e.hold_last = sustain;
    e.group = Some(group);
    if group == BLADE { e.behind() } else { e }
}

fn sword(duration: f64) -> Command {
    // A timer owns the layers so walking, turning or attacking doesn't
    // release them along with Cast2. A recast also cancels pending layers.
    Stage::timer(SWORD, duration)
        .enter(layer("completesword1", BLADE, true))
        .enter(layer("completesword2", BLADE, false))
        .enter(layer("completeflash1", BLADE, false))
        .enter(layer("completeflash2", BLADE, false))
        .at(350., layer("buffmark1", MARK, false))
        .at(400., layer("completesword3", BLADE, true))
        .at(850., layer("buffmark2", MARK, true))
        .at(850., layer("buffmark3", MARK, true))
        .timeline()
}

pub(super) fn consume_sword(stage: Stage) -> Stage {
    stage
        .enter(Command::Set("bloodSwordArmed", 0.))
        .enter(Command::RemoveBuff("hellbenter"))
        .enter(Command::EndTimer(SWORD))
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let skill = record(r.key);
    let speed = rate(w, r.key);
    let boost = row(skill, r.level, 7) / 1000.;
    if r.finish {
        // The automatic swing samples the same boosted rate as the manual
        // one, even though update_status has just expired the buff.
        let swing = if w.has("hellbenter") {
            speed
        } else {
            speed + boost
        };
        let mut body = consume_sword(Stage::new(75).rate(swing));
        if w.timer(SWORD).is_some_and(|t| t.elapsed >= 350.) {
            for layer in ["buffmark2", "buffmark3"] {
                let mut e = art(layer).at(0., 0., 120.).attach();
                e.hold_last = true;
                body = body.enter(e);
            }
        }
        return vec![body];
    }
    let cast = speed + 0.038;
    let duration = row(skill, r.level, 11);
    vec![
        Stage::new(287).rate(cast).ms(field(skill, 0) / cast),
        Stage::new(288)
            .rate(cast)
            .enter(Command::Buff("hellbenter", duration))
            .enter(Command::Set("bloodSwordArmed", 1.))
            .enter(sword(duration))
            .frame(1, Command::Retime(1, speed + boost))
            .frame(9, Command::Next),
    ]
}

fn erupt(w: &World, t: &Track, ops: &mut Vec<Command>) {
    let skill = record(t.request().key);
    let span = field(skill, 15);
    let interval = field(skill, 14);
    let first = t.value("until") == 0.;
    let remaining = if first {
        span
    } else {
        t.value("until") - w.now()
    };
    if remaining <= 0. {
        ops.extend([
            Command::Close,
            Command::ObjectMotion("hellbenterend_00".into(), 1.),
            Effect::new("hellbenterendfloor_07").depth(-3).into(),
            Command::Shake {
                duration: 200.,
                power: 20.,
            },
        ]);
        return;
    }
    if first {
        ops.extend([
            Command::Local("until", w.now() + span),
            Command::Shake {
                duration: span,
                power: 2.,
            },
        ]);
    } else {
        // Both 1200 ms boundaries have a final contact on the old loop
        // and a new one on the next update. 13 + 13 + 1 contacts in all.
        ops.push(Command::Recheck);
    }
    let slot = w.library().object_attack(ERUPTION, 1).unwrap_or_default();
    let mut hit = Strike::new(slot, "finish").pause(0.).pulses(13, interval);
    hit.relay = true;
    let mut floor = Effect::new("hellbenterloopfloor_06").depth(-3);
    floor.life = Some(remaining.min(1200.));
    ops.extend([
        Command::ObjectMotion("hellbenterloop_00".into(), 1.),
        Command::Install(hit),
        Command::Defer,
        floor.into(),
    ]);
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    match (t.object, s) {
        (None, Signal::Update) if t.stage.name == SWORD => {
            // Timers run after motion. Anchor both groups to this update's
            // actor pose, including a turn during X or a different skill.
            let mut p = w.actor().pose;
            p.z += 120.;
            ops.push(Command::PlaceLayers(MARK, p));
            p.x -= 60. * p.dir as f64;
            // Approximate the small vertical travel visible in the idle frames.
            p.z += 4. * (t.elapsed * std::f64::consts::TAU / 1400.).cos();
            ops.push(Command::PlaceLayers(BLADE, p));
        }
        (None, Signal::Button("A")) if !t.request().finish => {
            ops.push(Command::Local("finishQueued", 1.));
        }
        (None, Signal::Exit) if t.index == 1 && t.value("finishQueued") != 0. => {
            let mut r = t.request();
            r.finish = true;
            ops.push(Command::Schedule(w.now(), vec![Command::Cast(r)]));
        }
        (None, Signal::Frame(3)) if t.request().finish => {
            let skill = record(t.request().key);
            ops.extend([
                Command::Retime(3, 1.),
                Command::Limit(t.frame_start(3) + field(skill, 23)),
                Spawn::new(ERUPTION, "attack")
                    .x(field(skill, 11) / 2.)
                    .relay()
                    .into(),
            ]);
        }
        (Some(ERUPTION), Signal::Enter) => {
            ops.extend([
                Effect::new("hellbenterstartfloor_00").depth(-3).into(),
                Effect::new("hellbenterstartb_00").behind().into(),
                art("hellbenterstarta_01").into(),
            ]);
        }
        (Some(ERUPTION), Signal::Update)
            if t.strike().is_some_and(|s| !s.closed)
                && (t.elapsed >= t.limit
                    || t.value("until") != 0. && w.now() >= t.value("until")) =>
        {
            erupt(w, t, ops);
        }
        (Some(30582), Signal::Contact(i)) => {
            let first = t.strike().is_some_and(|s| s.key == "attack");
            ops.push(Command::Status(
                i,
                "overpower",
                if first { 700. } else { 150. },
            ));
        }
        _ => {}
    }
}
