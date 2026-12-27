//! Flow Mind. A stance can be interrupted by its own derivatives. The jump
//! reads A/X while airborne and chooses the slash or the return to stance.
use super::*;
use crate::common::group;

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let weapon = w.actor().weapon.as_str();
    let air = w.actor().pose.z > 0.;
    let m = record(r.key);
    let d = |i| field(m, i);
    let speed = |share: f64| (1000. + (w.actor().speed / 100. - 1.) * share).trunc() / 1000.;
    let neo = learned(w, 112) > 0;
    let scaled = |mut strike: Strike, i: usize| {
        strike.scale = d(i) / 100.;
        strike
    };
    Ok(match r.key.id {
        105 => vec![
            // Action 64 stays on cel 0 throughout the 6.2 s trial window.
            // Let a follow-up, cancellation or interruption end the stance.
            Stage::new(106)
                .named("流心架势")
                .manual_media()
                .rate(1.)
                .ms(f64::INFINITY)
                .enter(voice("SM_GUARD")),
        ],
        107 => {
            if air && weapon == "blunt" {
                return Err("groundOnly");
            }
            let key = if air
                && group::select(w, m, r.variant)
                    .is_some_and(|g| !g["weights"]["attack_a"].is_null())
            {
                "attack_a"
            } else {
                "attack1"
            };
            let n = group::multi(w, r, key).0;
            let ground_light = !air && weapon == "light";
            let mut strike = Strike::new(71, key).pulses(n, d(1));
            if ground_light {
                // The 50 ms collision clock runs during the ATK's 15 ms hit stop.
                strike.scene_clock = true;
            } else {
                strike = strike.pause(0.);
            }
            let mut a = Stage::new(if air { 109 } else { 107 })
                .manual_media()
                .rate(speed(d(20) * 10.))
                .strike(scaled(strike, 13))
                .arc(0., 0.);
            if !ground_light {
                a = a.dx(if air { 175. } else { 64. });
            }
            if air {
                a = a
                    .enter(voice("R_SM_FLOWMIND_ONE"))
                    .enter(Effect::new("fallstate_one_leap"))
                    .exit(Effect::new("fallstate_one_end"));
            }
            let two = matches!(weapon, "heavy" | "short");
            let mut b = Stage::new(108).manual_media().hit(72, 2);
            if neo {
                match weapon {
                    "heavy" => {
                        a = a.enter(
                            Effect::new(if air {
                                "flowmindlv95longswordonefallstart_fxbodyl"
                            } else {
                                "flowmindlv95longswordone_weapon"
                            })
                            .attach(),
                        );
                        if air {
                            b = b.enter(
                                Effect::new("flowmindlv95longswordonefallend_fxbodyl").attach(),
                            );
                        }
                        b = b.enter(
                            Spawn::new(109061919, "attack_soi_h")
                                .path("flowmindlv95longswordoneadd_slashl")
                                .pulses(3, 50.)
                                .frame_boxes(),
                        );
                    }
                    "short" => {
                        let (first, second, key, count) = if air {
                            (
                                "flowmindlv95shortswordonefallstart_onefallslash",
                                "flowmindlv95shortswordonefallend_onefallslashadd",
                                "attack_soi_s_a",
                                3,
                            )
                        } else {
                            (
                                "flowmindlv95shortswordone_stswslashonel",
                                "flowmindlv95shortswordoneadd_oneslashadd",
                                "attack_soi_s1",
                                1,
                            )
                        };
                        let spawn = |name: &str, k: &str| {
                            Spawn::new(109061806, k)
                                .path(name)
                                .x(45.)
                                .pulses(count, 50.)
                                .frame_boxes()
                        };
                        a = a.enter(spawn(first, key));
                        b = b.enter(spawn(second, "attack_soi_s2"));
                    }
                    "blunt" => {
                        a = a.enter(
                            Spawn::new(109061806, "attack_soi_b")
                                .path("flowmindlv95maceone_maceswing")
                                .x(68.),
                        )
                    }
                    _ => {}
                }
            }
            if two {
                vec![if r.variant == 0 { a.repeat() } else { a }, b]
            } else {
                vec![a.repeat()]
            }
        }
        108 => {
            if air && weapon != "blunt" {
                return Err("groundOnly");
            }
            let rate = speed(300.);
            let stage = |i| Stage::new(i).manual_media().rate(rate);
            let lateral = matches!(weapon, "short" | "katana");
            let mut jump = stage(110);
            if weapon == "light" {
                // The 300 ms light follows the sword into the landing.
                // Binding it to the jump stage would cut off its last cel.
                let mut ready = Effect::new("flowmindlv95beamswordtwoready_weapon")
                    .rate(1.)
                    .at(0., 1., 0.);
                ready.follow = true;
                jump = jump.enter(ready);
            }
            let mut slash = stage(if lateral { 113 } else { 114 })
                .arc(15., 0.)
                .dx(70.)
                .strike(scaled(
                    Strike::new(if lateral { 73 } else { 74 }, 1)
                        .pulses(if lateral { 2 } else { 1 }, 80.),
                    15,
                ));
            if neo {
                slash = match weapon {
                    "short" => slash.enter(
                        Spawn::new(109061806, "attack_soi_s")
                            .path("flowmindlv95shortswordtwo_twoslash")
                            .x(40.),
                    ),
                    "katana" => slash.enter(
                        Spawn::new(109061806, "attack_soi_b")
                            .path("flowmindlv95katanatwo_katanatwoslash")
                            .pulses(5, 50.)
                            .frame_boxes(),
                    ),
                    "blunt" => slash.enter(Effect::new("flowmindlv95macetwo_maceswing").attach()),
                    "light" => slash
                        .enter(Effect::new("flowmindlv95beamswordtwo_beamswordtwoslashl").attach()),
                    _ => slash,
                }
            }
            vec![
                jump,
                slash,
                stage(115).exit(Command::StopAfter),
                stage(112),
                // Action 64 retains Swift's rate and waits for input, without
                // casting or charging for Flowing Stance a second time.
                stage(106).named("流心架势").ms(f64::INFINITY),
            ]
        }
        109 => {
            let rate = speed(250.);
            let (n, interval) = group::multi(w, r, "attack1");
            // The light sword's 1 ms timer resumes after each 19 ms hit stop.
            let spacing = if weapon == "light" { interval } else { 20. };
            let mut slash = Stage::new(match weapon {
                "light" => 118,
                "katana" => 119,
                _ => 117,
            })
            .rate(rate)
            .manual_media()
            .strike(scaled(Strike::new(76, 1).pulses(n, spacing).pause(19.), 8));
            slash.first_delay = Some(d(1) / rate);
            if neo {
                slash = match weapon {
                    "heavy" => {
                        slash.enter(Effect::new("flowmindlv95longswordthree_weapon").attach())
                    }
                    "light" => {
                        let slot = w.library().object_attack(109061806, 9).unwrap_or("");
                        slash.enter(
                            Spawn::new(109061806, "attack1")
                                .path("flowmindlv95beamswordthree_beamswordthreeslashl")
                                .at(0., 1., 0.)
                                .rate(rate)
                                .strike(scaled(Strike::new(slot, 1).pause(0.), 8)),
                        )
                    }
                    "katana" => slash.enter(
                        Spawn::new(109061806, "attackn2")
                            .path("flowmindlv95katanathree_katanathreeslashl")
                            .pulses(4, 75.)
                            .frame_boxes(),
                    ),
                    _ => slash,
                }
            }
            let mut fall = Stage::new("jump").rate(1.).manual_media();
            fall.start_frame = 14;
            vec![Stage::new(116).manual_media().rate(rate), slash, fall]
        }
        110 => {
            if r.variant == 0 && w.active().is_none_or(|a| a.stage.motion != "106") {
                return Err("先按 Q 进入流心");
            }
            vec![
                Stage::new(105)
                    .manual_media()
                    .ms(250.)
                    .enter(voice("RYUSIM_READY"))
                    .enter(Effect::new("flow_mind_power_up_hit_effect").depth(2))
                    .exit(Command::Buff("force", -1.)),
                Stage::new(106).manual_media().ms(1200.),
            ]
        }
        _ => unreachable!(),
    })
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let weapon = w.actor().weapon.as_str();
    let d = |i| field(record(t.request().key), i);
    if t.object.is_some() {
        if t.skill() == 109 && weapon == "light" && s == Signal::Update {
            // The object updates before the actor. Registration takes the
            // actor's first risen pose as the origin for later displacements.
            if t.elapsed == 0. {
                return;
            }
            let p = w.actor().pose;
            if t.value("anchor") == 0. {
                out.extend([
                    Command::Local("anchor", 1.),
                    Command::Local("x", p.x),
                    Command::Local("z", p.z),
                ]);
            } else if w
                .active()
                .is_some_and(|a| a.origin.cast == t.origin.cast && a.index == 1)
            {
                out.push(Command::Position([
                    t.from.x + p.x - t.value("x"),
                    t.from.y,
                    p.z - t.value("z"),
                ]));
            } else {
                // The blade stays at its last rising pose during the fall.
                out.push(Command::Position([
                    t.previous.x,
                    t.previous.y,
                    t.previous.z,
                ]));
            }
        }
        return;
    }
    let forward = |dx: f64| t.from.x + t.pose.dir as f64 * dx.round();
    let height = || if weapon == "heavy" { 96. } else { d(0) };
    match (t.skill(), t.index, s) {
        (107, 0, Signal::Enter) if t.stage.motion == "107" && weapon == "light" => {
            // The last cel has no attack box. Its observed hold is 200 ms
            // even though the source ANI gives every cel the same 60 ms.
            out.push(Command::Limit(t.frame_start(8) + d(12)));
        }
        (107, 0, Signal::Travel) if t.stage.motion == "107" && weapon == "light" => {
            // The axis stops accelerating after a whole number of milliseconds.
            // Keep the residual velocity through recovery (one pixel at 118.8%).
            let (speed, accel) = (d(7), d(8));
            let ms = t.elapsed.min(t.limit);
            let time = ms / 1000.;
            let braking = ms.min((-1000. * speed / accel).trunc()) / 1000.;
            let dx = (speed * time + accel * braking * (time - 0.5 * braking)) * t.rate;
            out.push(Command::Position([forward(dx), t.pose.y, t.pose.z]));
        }
        (107, 0, Signal::Contact(i)) if weapon == "blunt" => {
            out.push(Command::Status(i, "stun", 2300.))
        }
        (108, 0, Signal::Button("A" | "X")) => out.push(Command::Local("slash", 1.)),
        (108, 0 | 3, Signal::Travel) => {
            let u = t.fraction();
            let up = t.index == 0;
            let x = forward(d(if up { 1 } else { 5 }) * u);
            let z = if up {
                t.from.z + (d(6) - t.from.z) * u * (2. - u)
            } else {
                t.from.z * (1. - u * u)
            };
            out.push(Command::Position([
                x,
                t.pose.y + w.y_axis() as f64 * w.dt() * 0.38,
                z.round(),
            ]));
        }
        (108, 0, Signal::Update) => {
            if t.fraction() > 0.35 && (t.value("slash") > 0. || t.variant() != 0 || w.held("A")) {
                out.push(Command::Next);
            } else if t.elapsed >= t.limit {
                out.push(Command::Goto(3));
            }
        }
        (108, 1, Signal::Contact(i)) if weapon == "light" => {
            out.push(Command::Status(i, "shock", 2300.))
        }
        (108, 1, Signal::Exit) if weapon == "blunt" => {
            let mut o = Spawn::new(20134, if learned(w, 112) > 0 { 4 } else { 3 }).x(65.);
            for i in &t.targets {
                o = o.on(When::Enter, Command::Remember(*i));
            }
            out.push(o.into());
        }
        (109, 1, Signal::Frame(0)) if t.stage.motion == "118" => {
            // Light sword evaluates the opening draw rules twice in the same
            // update. Replay only the draws, keeping the strike and summon single.
            for mut effect in w.library().draws(&t.motion.clock.path, 0) {
                effect.scale *= t.scale;
                out.push(Command::Effect(effect));
            }
        }
        (109, 1, Signal::Travel) => {
            let u = (t.elapsed * t.rate / d(1)).min(1.);
            out.push(Command::Position([
                forward(d(2) * u),
                t.pose.y,
                (height() * u * (2. - u)).round(),
            ]));
        }
        (109, 2, Signal::Travel) if t.frame == 14 => {
            let ms = (2. * height() / 1500.).sqrt() * 1000.;
            let u = ((t.elapsed - t.frame_start(14)) / ms).clamp(0., 1.);
            out.push(Command::Position([
                t.pose.x,
                t.pose.y,
                (height() * (1. - u * u)).round(),
            ]));
            if u >= 1. {
                out.push(Command::Seek(15));
            }
        }
        _ => {}
    }
}
