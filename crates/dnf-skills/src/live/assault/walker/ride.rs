use super::*;

fn shot(air: bool) -> Command {
    let hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/at_sowalkernormalattack.atk",
        "",
    )
    .area([-39., -30., -44., 54., 36., 50.])
    .pause(0.)
    .once();
    let mut bullet = Spawn::new(490018460, "")
        .path(format!("{DIR}/atsowalkeranormalattackbullet_00.ani"))
        .at(
            if air { 103. } else { 143. },
            0.,
            if air { 184. } else { 113. },
        )
        .life(if air { 399. } else { 154. })
        .strike(hit);
    bullet.velocity = [1100., 0., 0.];
    bullet.into()
}

pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    if w.active().is_some() {
        return None;
    }
    let mut r = w.selection();
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let stage = match key {
        "jump" => Stage::new(format!("{ACTOR}ajump_body.ani"))
            .named("walkerJump")
            .rate(1.)
            .ms(1600.),
        "X" => Stage::new(format!("{ACTOR}anormalattack_body.ani"))
            .named("walkerGun")
            .rate(1.84)
            .ms(16.)
            .on(When::Time(9.), shot(false)),
        _ => return None,
    };
    let mut p = Plan::new(r, "walkerControl", 1., vec![stage]);
    p.free = true;
    p.weapon_pause = 0.;
    Some(InputAction::Play(p))
}

pub(super) fn jump(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    match signal {
        Signal::Button("jump") if t.value("secondJump") == 0. && age >= 120. => {
            out.extend([
                Command::Local("secondJump", age),
                Command::Local("jumpHeight", t.pose.z),
            ]);
        }
        Signal::Button("X") if t.value("airGun") == 0. && t.pose.z > 0. => {
            out.extend([
                Command::Local("airGun", age),
                Command::ObjectMotion(format!("{ACTOR}ajumpattack_body.ani"), 1.824),
                Command::Limit(2400.),
            ]);
        }
        Signal::Button("X" | "jump") => out.push(Command::Local("walkerRepeat", 1.)),
        Signal::Update if t.value("airGun") > 0. => {
            let elapsed = age - t.value("airGun");
            for (at, flag) in [(8., "airOne"), (71., "airTwo")] {
                if elapsed >= at && t.value(flag) == 0. {
                    out.extend([Command::Local(flag, 1.), shot(true)]);
                }
            }
            if elapsed >= 126. && !t.stage.motion.ends_with("attackready_body.ani") {
                out.extend([
                    Command::ObjectMotion(format!("{ACTOR}ajumpattackready_body.ani"), 1.824),
                    Command::Limit(2400.),
                ]);
            }
        }
        Signal::Travel => {
            let u = age
                - if t.value("secondJump") > 0. {
                    t.value("secondJump")
                } else {
                    120.
                };
            let z = t.value("jumpHeight") + u.max(0.) * (0.68 - 0.00060 * u.max(0.));
            out.push(Command::Position([t.pose.x, t.pose.y, z.max(0.)]));
            if u > 0. && z <= 0. {
                out.push(Command::Finish);
            }
        }
        _ => {}
    }
}
