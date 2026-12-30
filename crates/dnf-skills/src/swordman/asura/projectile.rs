use super::*;
use crate::common::group::multi;

pub(super) fn plan(w: &World, r: Request, ms: f64) -> Result<Vec<Stage>, &'static str> {
    if r.key.id == 2 {
        if w.var("brands") <= 0. {
            return Err("brands");
        }
        return Ok(vec![
            Stage::new(47)
                .frame(
                    0,
                    Effect::new("character/swordman/effect/animation/reflectguard/charge.ani")
                        .attach(),
                )
                .frame(
                    4,
                    Effect::new("character/swordman/effect/animation/reflectguard/slash.ani"),
                ),
        ]);
    }
    let thunder = learned(w, 230) > 0;
    let mut charge = Stage::new(342).whole().ms(ms);
    if learned(w, 51) > 0 && learned(w, 334) == 0 {
        charge = charge
            .hold(0.25, 500.)
            .enter(Effect::new(if thunder { "346" } else { "345" }).attach());
    }
    let slash = Stage::new(if thunder { 344 } else { 343 })
        .strike(Strike::new(if thunder { 205 } else { 204 }, "").pause(30.));
    Ok(vec![
        charge,
        if instant_charge(w) {
            slash
        } else {
            slash.whole()
        },
    ])
}

fn instant_charge(w: &World) -> bool {
    learned(w, 51) > 0 && learned(w, 334) > 0
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    match (t.skill(), t.object, s) {
        (2, None, Signal::Frame(4)) => {
            let data = record(r.key);
            let (n, interval) = multi(w, r, "attack");
            let power = 1. + row(data, r.level, 3 + w.var("brands") as usize) / 100.;
            consume(w, out);
            out.push(
                Spawn::new(20032, "attack")
                    .frame_boxes()
                    .pulses(n, interval)
                    .life(field(data, 1) * field(data, 2))
                    .on(When::Enter, Command::Local("power", power))
                    .into(),
            );
        }
        (2, Some(20032), Signal::Contact(i)) => {
            if t.count == 1 {
                out.extend([
                    Command::Local("stuck", 1.),
                    Command::Local("anchor", t.pose.x),
                ]);
            }
            out.push(Command::Status(i, "slow", 650.));
        }
        (2, Some(20032), Signal::Update) => {
            let x = if t.value("stuck") > 0. {
                t.value("anchor")
            } else {
                t.from.x + t.from.dir as f64 * t.elapsed * field(record(r.key), 0) / 1000.
            };
            out.push(Command::Position([x, t.from.y, t.from.z]));
            if t.value("tail") == 0. && t.elapsed >= t.limit {
                let mut p = t.pose;
                p.x = x;
                out.extend([
                    Command::Local("stuck", 1.),
                    Command::Local("anchor", x),
                    Command::Close,
                ]);
                tail(w, t, 1, out);
                if w.actor().hp > 0 {
                    out.push(
                        Spawn::new(20048, "finish")
                            .from(p)
                            .on(When::Enter, Command::Local("power", t.value("power")))
                            .into(),
                    );
                }
            }
        }
        (50, None, Signal::Exit) if t.index == 0 => out.push(Command::Local("charge", t.held)),
        (50, None, Signal::Update) if t.index == 1 && t.value("sent") == 0. => {
            let Some(at) = t.marker(0, "create Grand Wave") else {
                return;
            };
            let charged = learned(w, 51) > 0 && (learned(w, 334) > 0 || t.value("charge") >= 300.);
            let id = match (learned(w, 230) > 0, charged) {
                (true, true) => 38007,
                (true, false) => 38006,
                (false, true) => 20008,
                _ => 20019,
            };
            if charged && w.has("brand") {
                // Insight grants one additional manifestation on top of
                // Asura Spirit Crescent's full-charge reward.
                out.push(brands(w, if instant_charge(w) { 2. } else { 1. }));
            }
            out.push(Command::Local("sent", 1.));
            let mut wave = Spawn::new(id, if charged { "ChargeAttack" } else { "attack" })
                .at(at[0], at[1], at[2])
                .map_hit(|s| s.pause(50.));
            // 7142 first contact is one collision step after registration.
            // Keep that clock after the actor returns to idle as well.
            if instant_charge(w) {
                wave.stage.substep_while_idle = true;
            } else {
                wave = wave.next_update();
            }
            out.push(wave.into());
        }
        (50, Some(_), Signal::Clock)
            if t.value("tail") == 0. && w.now() - t.start - w.dt() >= 500. - 1e-7 =>
        {
            tail(w, t, 1, out)
        }
        (50, Some(_), Signal::Update) => {
            let key = &t.strike().unwrap().key;
            let speed = if key == "ChargeAttack" { 570. } else { 575. };
            out.push(Command::Position([
                t.from.x + t.from.dir as f64 * (t.active_ms * speed / 1000.).trunc(),
                t.from.y,
                t.from.z,
            ]));
            if !t.first_contact.is_empty() {
                let (n, interval) = multi(w, r, key);
                for (&i, &at) in &t.first_contact {
                    let count = t.contacts(i);
                    if count < n
                        && t.active_ms + 1e-7 >= at + interval * count as f64
                        && w.targets()[i].hp > 0
                    {
                        out.push(Command::Rehit(i));
                    }
                }
            }
        }
        _ => {}
    }
}
