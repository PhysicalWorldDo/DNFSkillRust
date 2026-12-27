use super::*;
pub(super) fn contact(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    let target = &w.targets()[i];
    let Some(hit) = t.strike() else { return };
    if hit.key.is_empty() || target.hp <= 0 || target.control_immune || t.object == Some(25952) {
        return;
    }
    let rank = mastery(w);
    let skill = |id| record(t.request().key.profession().skill(id));
    let weapon = w.actor().weapon.as_str();
    let mut roll = |chance: f64, ms: f64, name| {
        if chance > 0. && ms > 0. {
            out.push(Command::Chance(
                chance / 1000.,
                vec![Command::Status(i, name, ms)],
            ));
        }
    };
    match weapon {
        "light" => {
            let m = skill(4);
            let v = |i| row(m, rank, i);
            match t.skill() {
                67 if rank >= 3 => roll(field(m, 5), field(m, 6), "shock"),
                11 if rank >= 3 && hit.key == "attack2" => roll(field(m, 9), field(m, 10), "shock"),
                9 if rank >= 7 && hit.key == "attack2" => {
                    if t.variant() == 2 && t.object == Some(30582) {
                        // In both 19 s light-sword captures, 30582 owns 34
                        // periodic writes after attack2 (501.587/501.620 ms
                        // mean spacing). The first is due on the next update.
                        let life = v(11);
                        let interval = 501.6;
                        out.push(Command::Chance(
                            v(9) / 1000.,
                            vec![
                                Command::Status(i, "shock", life),
                                Command::Periodic {
                                    target: i,
                                    key: "attack3",
                                    interval,
                                    delay: Some(w.dt()),
                                    duration: (life / 500.).floor() * interval,
                                },
                            ],
                        ));
                    } else {
                        roll(v(9), v(11), "shock");
                    }
                }
                // The blade or its delayed 20029 can start the train. The 239
                // twister has its own strikes and does not roll on each repeat.
                72 if rank >= 9 && matches!(t.object, None | Some(20029)) => {
                    let life = v(6);
                    if v(4) > 0. && life > 0. {
                        // 20029 is registered on this target's blade contact.
                        // Count its wait against the same periodic window: at
                        // Lv22 the actor fits 25 writes, the delayed blade 24.
                        let spent = if t.object == Some(20029) {
                            w.now() - t.start
                        } else {
                            0.
                        };
                        out.push(Command::Chance(
                            v(4) / 1000.,
                            vec![
                                Command::Status(i, "shock", life),
                                Command::Periodic {
                                    target: i,
                                    key: "attack4",
                                    interval: 501.5,
                                    delay: Some(w.dt()),
                                    duration: (life - spent).max(0.),
                                },
                            ],
                        ));
                    }
                }
                _ => {}
            }
        }
        "heavy" | "short" if t.skill() == 1 && rank >= 5 => {
            let (id, col) = if weapon == "short" { (12, 5) } else { (14, 4) };
            roll(
                row(skill(id), rank, col),
                row(skill(id), rank, col + 2),
                "stun",
            );
        }
        "katana" if rank >= field(skill(13), 7) as u32 => {
            let m = skill(13);
            let old = target.marks.get("wound");
            let stacks = old.map_or(1, |p| p.0 + 1);
            let until = if stacks % field(m, 8) as u32 == 0 {
                w.now() + field(m, 9)
            } else {
                old.map_or(w.now() + row(m, rank, 18), |p| p.1)
            };
            let ops = if stacks >= field(m, 10) as u32 {
                vec![
                    Command::Dispel(i, "wound"),
                    Command::Direct(i, "scar_boom_h".into()),
                ]
            } else {
                vec![Command::Mark {
                    target: i,
                    name: "wound",
                    stacks,
                    until,
                    expire_key: "scar_boom_s",
                }]
            };
            out.push(Command::Chance(row(m, rank, 14) / 100., ops));
        }
        _ => {}
    }
}
