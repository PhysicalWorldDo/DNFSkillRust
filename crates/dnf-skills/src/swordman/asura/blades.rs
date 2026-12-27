use super::*;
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
            let dash = learned(w, 334) > 0 && w.x_axis() != 0;
            let thunder = learned(w, 230) > 0;
            let emit = Spawn::new(20018, "attack")
                .motion(thunder as usize)
                .depth(-3)
                .map_hit(|s| s.pause(50.));
            let action = if dash {
                Stage::new(348)
                    .dx(175.)
                    .frame(1, Effect::new("releasewavedashfront_00"))
                    .frame(1, Effect::new("releasewavedashback_04").behind())
                    .frame(1, Effect::new("releasewavedashsmoke_00").depth(-2))
                    .exit(emit.clone())
            } else {
                let name = if thunder {
                    "releasewavethunder"
                } else {
                    "releasewavenormal"
                };
                Stage::new(347)
                    .frame(2, Effect::new(format!("{name}front_00")).rate(1.))
                    .frame(2, Effect::new(format!("{name}back_00")).behind().rate(1.))
            };
            return vec![
                Stage::new(182).ms(100. / rate(w, r.key)),
                action.on(When::Marker("create Passive Object"), emit),
            ];
        }
        _ => unreachable!(),
    };
    if r.key.id == 21 {
        a.first_delay = Some(ms);
    } else if v != 1 {
        a.first_delay = Some(0.);
    }
    vec![a]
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
                out.push(
                    Spawn::new(109126665, "attack")
                        .at(pos[0], 1., pos[2])
                        .map_hit(|s| s.pause(10.))
                        .into(),
                );
            } else if t.marker(f, "Create Wave").is_some() {
                if v == 2 {
                    out.extend([
                        Command::Buff("fireSpeed", 7500.),
                        Command::Set("fireTravel", 0.05 * w.var("brands").min(3.)),
                    ]);
                }
                if w.has("brand") {
                    out.push(brands(w, if v == 2 { -3. } else { 1. }));
                }
                for i in 0..3 {
                    out.push(
                        Spawn::new(20024, "attack")
                            .x(85. + 110. * i as f64)
                            .radius(115.)
                            .scale(if v == 2 { 1.3 } else { 1. })
                            .delay(150. * i as f64)
                            .into(),
                    );
                }
            }
        }
        (22, Some(_), Signal::Contact(i)) => burn(t, i, out),
        (22, Some(109126665), Signal::Update) => {
            let distance = if t.value("tail") > 0. {
                let u = t.fraction().min(1.);
                1. + 0.5 * u * (2. - u)
            } else if t.elapsed >= 300. {
                tail(w, t, 1, out);
                1.
            } else {
                t.elapsed / 300.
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
