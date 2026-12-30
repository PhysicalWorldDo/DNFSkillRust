use super::*;
use crate::common::group::multi;
use dnf_sim::control::{VolumeOrigin, bounds, scale_box};

const FIRE_HEAD: u32 = 109049114;
const FIRE_POLE: u32 = 20024;

pub(super) fn plan(w: &World, r: Request, ms: f64) -> Vec<Stage> {
    let v = r.variant;
    let mut a = match r.key.id {
        21 => Stage::new(378).frame(
            2,
            Effect::new("character/swordman/effect/animation/icewave.ani"),
        ),
        22 => Stage::new(if v == 1 {
            379
        } else {
            match w.actor().weapon.as_str() {
                "heavy" => 370,
                "short" => 371,
                _ => 372,
            }
        }),
        32 => {
            let insight = learned(w, 334) > 0;
            if insight && w.x_axis() != 0 {
                // Action 109 enters the dash directly. Its own attack table
                // is installed before frame one, with no ground object.
                return vec![
                    Stage::new(348)
                        .rate(1.)
                        .strike(Strike::new(182, "attack").pause(10.))
                        .frame(1, Effect::new("releasewavedashfront_00"))
                        .frame(1, Effect::new("releasewavedashback_04").behind())
                        .frame(1, Effect::new("releasewavedashsmoke_00").depth(-2)),
                ];
            }
            let thunder = learned(w, 230) > 0;
            let mut emit = Spawn::new(20018, "attack")
                .motion(thunder as usize)
                .depth(-3)
                .map_hit(|s| s.pause(50.));
            emit.stage.substep_while_idle = true;
            let name = if thunder {
                "releasewavethunder"
            } else {
                "releasewavenormal"
            };
            // 7142 requests 70 ms (36 ms at the preset cast speed).
            let ready = if insight {
                70.
            } else {
                field(record(r.key), 3)
            };
            return vec![
                Stage::new(182).ms(ready / rate(w, r.key)),
                Stage::new(347)
                    .frame(2, Effect::new(format!("{name}front_00")).rate(1.))
                    .frame(2, Effect::new(format!("{name}back_00")).behind().rate(1.))
                    .on(When::Marker("create Passive Object"), emit),
            ];
        }
        _ => unreachable!(),
    };
    if r.key.id == 21 {
        a.first_delay = Some(ms);
    } else if v != 1 {
        // 7142 holds frame zero for ~123 ms of the adjusted 205 ms cast.
        // The following three frames lead into Create Wave at ~200 ms.
        a.first_delay = Some((ms * 0.6).trunc());
    }
    vec![a]
}

fn fire_wave(w: &World, t: &Track, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let (hits, interval) = multi(w, r, "attack");
    // FireWaveHead owns the attack table, target list and hit stop. Each
    // pole advances independently, including during the head's 50 ms pause.
    let mut head = Spawn::new(FIRE_HEAD, "attack")
        .at(0., 1., 0.)
        .hide()
        .life(f64::INFINITY)
        .pulses(hits, interval)
        .map_hit(|s| s.pause(50.));
    head.stage.order = 1; // collect this update's pole frames
    head.stage.substep_while_idle = true;
    out.push(head.into());
    for i in 0..3 {
        out.push(
            Spawn::new(FIRE_POLE, "")
                .at(field(m, 7) + i as f64 * field(m, 8), 1., 0.)
                .delay(10. + i as f64 * field(m, 6))
                .scale(field(m, i) / 100. * if r.variant == 2 { 1.2 } else { 1. })
                .into(),
        );
    }
}

fn fire_fields(w: &World, head: &Track, out: &mut Vec<Command>) {
    let mut live = false;
    let mut boxes = Vec::new();
    for pole in w
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|p| p.origin.cast == head.origin.cast && p.object == Some(FIRE_POLE))
    {
        live = true;
        if let Some(frame) = pole.motion.clock.frames.get(pole.frame as usize) {
            let p = pole.pose;
            let at = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
            boxes.extend(
                frame
                    .attack_boxes
                    .iter()
                    .map(|b| bounds(scale_box(b.map(f64::from), pole.scale), at)),
            );
        }
    }
    if live {
        out.push(Command::Fields(boxes));
    } else {
        out.push(Command::Next);
    }
}
pub(super) fn burn(t: &Track, i: usize, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let duration = if t.skill() == 22 {
        row(m, r.level, 4)
    } else {
        field(m, 7)
    };
    out.extend([
        Command::Status(i, "burn", duration),
        Command::Periodic {
            target: i,
            key: "attack_burn",
            duration,
            interval: 500.,
            delay: Some(19.5),
        },
    ]);
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let v = t.variant();
    match (t.skill(), t.object, s) {
        (32, None, Signal::Enter) if t.index == 0 && w.has("brand") => {
            out.push(brands(w, field(record(t.request().key), 2)));
        }
        (32, None, Signal::Travel) if t.stage.motion == "348" => {
            // The frame-one move marker starts the Insight axis at 3500
            // units/s with -23000 units/s² and automatic stop.
            let insight = record(t.request().key.profession().skill(334));
            let speed = field(insight, 2);
            let accel = field(insight, 3);
            let seconds = ((t.elapsed - t.frame_start(1)) / 1000.).clamp(0., -speed / accel);
            let dx = ((speed + 0.5 * accel * seconds) * seconds).round();
            out.push(Command::Position([
                t.from.x + t.from.dir as f64 * dx,
                t.from.y,
                t.from.z,
            ]));
        }
        (21, None, Signal::Frame(2)) => {
            out.push(brands(w, 1.));
            let m = record(t.request().key);
            for i in 0..field(m, 6) as u32 {
                out.push(
                    Spawn::new(20002 + i.min(5), "attack")
                        .delay(i as f64 * field(m, 5))
                        .x(50. + 52. * i as f64)
                        .into(),
                );
            }
        }
        (21, Some(_), Signal::Contact(i)) => out.push(Command::Status(i, "freeze", 1100.)),
        (21, Some(_), Signal::Update)
            if t.value("tail") == 0. && t.elapsed >= t.motion.clock.duration_ms =>
        {
            tail(w, t, 1, out)
        }
        (22, None, Signal::Frame(f)) => {
            if let Some(pos) = t.marker(f, "Create Flame Sword") {
                out.push(brands(w, 2.));
                let mut sword = Spawn::new(109126665, "attack")
                    .at(pos[0], 1., pos[2])
                    .map_hit(|s| s.pause(10.));
                sword.stage.substep_while_idle = true;
                out.push(sword.into());
            } else if t.marker(f, "Create Wave").is_some() {
                if w.has("brand") {
                    if v == 2 {
                        let m = record(t.request().key);
                        let spent = w.var("brands").min(field(m, 11));
                        if spent > 0. {
                            out.extend([
                                Command::Buff("fireSpeed", field(m, 16)),
                                Command::Set("fireTravel", spent * field(m, 15) / 1000.),
                                brands(w, -spent),
                            ]);
                        }
                    } else {
                        out.push(brands(w, 1.));
                    }
                }
                fire_wave(w, t, out);
            }
        }
        (22, Some(FIRE_HEAD), Signal::Update) => fire_fields(w, t, out),
        (22, Some(FIRE_POLE), Signal::Update)
            if t.value("tail") == 0. && t.elapsed >= t.motion.clock.duration_ms =>
        {
            tail(w, t, 1, out)
        }
        (22, Some(object), Signal::Contact(i)) => {
            if object == FIRE_HEAD && t.count == 1 {
                out.push(Command::PulseStart(t.elapsed));
            }
            burn(t, i, out);
        }
        (22, Some(109126665), Signal::Update) => {
            // Flight lasts 300 ms from registration on both hit and miss.
            // The 10 ms hit stop only delays the loop's animation frames.
            let flight = w.now() - t.start;
            let distance = if t.value("tail") > 0. {
                let u = t.fraction().min(1.);
                1. + 0.5 * u * (2. - u)
            } else if flight >= 300. {
                tail(w, t, 1, out);
                1.
            } else {
                flight / 300.
            };
            out.push(Command::Position([
                t.from.x + t.from.dir as f64 * (distance * 200.).trunc(),
                t.from.y,
                t.from.z + (distance * 40.).trunc(),
            ]));
        }
        _ => {}
    }
}
