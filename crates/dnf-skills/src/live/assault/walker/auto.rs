use super::*;

fn pose(t: &Track, name: &str, out: &mut Vec<Command>) {
    if !t.stage.motion.ends_with(name) {
        out.extend([
            Command::ObjectMotion(format!("{DIR}/{name}"), 1.),
            Command::Limit(f64::INFINITY),
        ]);
    }
}

pub(super) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let age = t.active_ms;
    if age < 690. {
        return;
    }
    let mut x = if t.value("walkerX") == 0. {
        t.from.x
    } else {
        t.value("walkerX")
    };
    let mut y = if t.value("walkerY") == 0. {
        t.from.y
    } else {
        t.value("walkerY")
    };
    let mut face = if t.value("walkerDir") == 0. {
        t.from.dir
    } else {
        t.value("walkerDir") as i32
    };
    if t.variant() == 0 && age >= 30000. {
        if w.has("walkerRide") {
            out.extend([
                Command::RemoveBuff("walkerRide"),
                Command::Buff("invincible", 266.),
            ]);
        }
        out.extend([
            Command::Show,
            Command::Position([x, y, 0.]),
            Command::Face(face),
        ]);
        pose(t, "atsowalkerend_03.ani", out);
        if age >= 31195. {
            out.push(Command::Finish);
        }
        return;
    }
    let stage = w.active().map(|t| t.stage.name.as_str());
    if w.has("walkerRide") || matches!(stage, Some("walkerOn" | "walkerOff")) {
        let p = w.actor().pose;
        out.extend([
            Command::Local("walkerX", p.x),
            Command::Local("walkerY", p.y),
            Command::Local("walkerDir", p.dir as f64),
            Command::Position([p.x, p.y, 0.]),
            Command::Hide,
            Command::Local("walkerNext", age + 10.),
            Command::Local("walkerStarted", 1.),
        ]);
        return;
    }
    if t.hidden {
        out.push(Command::Show);
    }
    if w.var("walkerStopped") != 0. {
        out.extend([
            Command::Local("walkerStarted", 1.),
            Command::Local("walkerNext", age + 25.),
            Command::Position([x, y, 0.]),
            Command::Face(face),
        ]);
        pose(t, "atsowalkerbstand_00.ani", out);
        return;
    }
    let target = w
        .targets()
        .iter()
        .filter(|q| q.hp > 0 && q.mode != "immune")
        .min_by_key(|q| (q.pose.x - x).hypot(q.pose.y - y) as u32);
    let mut motion = "atsowalkerbstand_00.ani";
    if let Some(q) = target {
        let dx = q.pose.x - x;
        let dy = q.pose.y - y;
        face = if dx < 0. { -1 } else { 1 };
        if dx.abs() > 280. || dy.abs() > 60. {
            motion = "atsowalkerbwalk_00.ani";
            let step = 0.2 * (age - t.value("walkerClock").max(696.)).clamp(0., 20.);
            x += f64::from(face) * (dx.abs() - 280.).clamp(0., step);
            y += dy.clamp(-step, step);
            out.extend([
                Command::Local("walkerX", x),
                Command::Local("walkerY", y),
                Command::Local("walkerStarted", 1.),
            ]);
        } else if age >= 696. && age >= t.value("walkerNext") {
            motion = "atsowalkerbnormalattack_00.ani";
            let mut origin = q.pose;
            origin.dir = face;
            let mut hit = Strike::new(
                "passiveobject/character/gunner/attackinfo/at_sowalkeraiattack.atk",
                "",
            )
            .area([-120., -60., -120., 240., 120., 240.])
            .pause(0.);
            hit.pulses = 4;
            hit.interval = 80.;
            let unit = Spawn::new(490018450, "")
                .path(format!("{DIR}/aiattack/aiattackdummy.ani"))
                .from(origin)
                .at(0., 0., 111.)
                .life(324.)
                .strike(hit);
            // Two simultaneous dummy registrations only when the enemy
            // is in range at deployment. Pursuit and dismount start singly.
            if t.value("walkerStarted") == 0. && age < 710. {
                out.push(unit.clone().into());
            }
            let next = t.value("walkerNext");
            out.extend([
                unit.into(),
                Command::Local("walkerStarted", 1.),
                Command::Local("walkerShot", age),
                Command::Local(
                    "walkerNext",
                    if next > 0. && age - next < 10. {
                        next + 701.
                    } else {
                        age + 701.
                    },
                ),
            ]);
        } else if t.value("walkerShot") > 0. && age - t.value("walkerShot") < 245. {
            motion = "atsowalkerbnormalattack_00.ani";
        }
    }
    out.extend([
        Command::Local("walkerDir", face as f64),
        Command::Face(face),
        Command::Local("walkerClock", age),
        Command::Position([x, y, 0.]),
    ]);
    pose(t, motion, out);
}
