//! G-38. The ordinary device waits for its host to be attacked.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/g-38arg";

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    let [cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let grenade = Spawn::new(25701, "")
        .path(format!("{DIR}/g-38argthrow.ani"))
        .at(50., -1., 82.)
        .life(40000.);
    cast.cues.push((When::Time(28.), grenade.into()));
    Ok(())
}

fn change(out: &mut Vec<Command>, name: &str, rate: f64) {
    out.extend([
        Command::ObjectMotion(format!("{DIR}/{name}.ani"), rate),
        Command::Limit(40000.),
    ]);
}

pub(super) fn trigger(w: &World, target: usize, out: &mut Vec<Command>) {
    if w.objects().iter().any(|o| {
        o.track.object == Some(25701)
            && o.track.variant() == 0
            && o.track.value("host") == target as f64 + 1.
            && o.track.active_ms >= 1000.
    }) {
        out.push(Command::Set("smartGrenadeHit", w.now()));
        out.push(Command::Set("smartGrenadeHost", target as f64 + 1.));
    }
}

pub(super) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let ms = w.now() - t.start;
    let dx = f64::from(t.from.dir);
    let talisman = t.variant() == 1;
    let landed = t.from.x + 193. * dx;
    let y = t.from.y;
    if ms >= 40000. {
        out.push(Command::Finish);
        return;
    }
    if ms < 350. {
        out.push(Command::Position([
            t.from.x + 0.55 * ms * dx,
            y,
            82. - 0.00056 * ms * ms,
        ]));
        return;
    }
    let moving = if talisman {
        "talisman/g-38argmove_talisman"
    } else {
        "g-38argmove"
    };
    if t.stage.motion.ends_with("g-38argthrow.ani") {
        change(out, moving, 0.8);
    }
    if ms < 550. {
        out.push(Command::Position([landed, y, 14.]));
        return;
    }
    let host = t.value("host") as usize;
    if host == 0 {
        let idle = if talisman {
            "talisman/g-38argnonattack2_talisman"
        } else {
            "g-38argnonattack2"
        };
        if !t.stage.motion.contains("nonattack2") {
            change(out, idle, 1.);
        }
        out.push(Command::Position([landed, y, 14.]));
        // Forward bag is 143px from landing. Reverse bag at 343px is not acquired.
        let distance = |p: Pose| (p.x - landed).hypot(p.y - y);
        if let Some((i, _)) = w
            .targets()
            .iter()
            .enumerate()
            .filter(|(_, b)| b.hp > 0 && b.mode != "immune" && distance(b.pose) <= 250.)
            .min_by(|(_, a), (_, b)| distance(a.pose).total_cmp(&distance(b.pose)))
        {
            out.extend([
                Command::Local("host", i as f64 + 1.),
                Command::Local("approach", ms),
            ]);
        }
        return;
    }
    let Some(target) = w.targets().get(host - 1).filter(|b| b.hp > 0) else {
        out.push(Command::Finish);
        return;
    };
    let p = target.pose;
    let at = ms - t.value("approach");
    let u = (at / 225.).clamp(0., 1.);
    let v = ((at - 225.) / 225.).clamp(0., 1.);
    out.push(Command::Position([
        landed + (p.x - landed) * u * (2. - u),
        y + (p.y + 1. - y) * u,
        p.z + 14. + 102. * v * (2. - v),
    ]));
    if at < 450. {
        if t.stage.motion.contains("nonattack2") {
            change(out, moving, 0.8);
        }
        return;
    }
    if talisman {
        if at >= 1260. && !t.stage.motion.contains("explosion_08") {
            change(out, "talisman/explosion_08_talisman", 1.);
            out.extend([
                Command::Scale(1.1),
                Command::Limit(895.),
                Command::Install(
                    Strike::new("passiveobject/character/gunner/attackinfo/g38arg.atk", "")
                        .area([-123., -50., -103., 234., 100., 233.])
                        .window(0., 395.)
                        .pause(0.),
                ),
            ]);
        } else if t.stage.motion.contains("g-38argmove") {
            change(out, "talisman/g-38argready_talisman", 1.);
        }
        return;
    }
    let hit = w.var("smartGrenadeHit");
    if hit > t.start + 990. && hit > t.value("reacted") && w.var("smartGrenadeHost") == host as f64
    {
        out.push(Command::Local("reacted", hit));
        change(out, "g-38argattack", 1.);
        let target = host - 1;
        let shot = Spawn::new(25702, "")
            .path(format!("{DIR}/shot01.ani"))
            .at(0., 1., 86.)
            .life(730.)
            .strike(Strike::contact_only())
            .lock(target);
        let damage = Spawn::new(30582, "")
            .hide()
            .at(0., 1., 86.)
            .life(8.)
            .strike(Strike::new(-1, "").pause(0.))
            .lock(target);
        let area = Spawn::new(30576, "")
            .hide()
            .at(0., 1., 86.)
            .life(400.)
            .strike(Strike::contact_only().area([-65., -45., -50., 130., 90., 100.]))
            .target(target);
        out.extend([
            Command::Schedule(hit + 10., vec![shot.into()]),
            Command::Schedule(hit + 21., vec![damage.into(), area.into()]),
        ]);
    } else if t.stage.motion.contains("g-38argmove")
        || t.stage.motion.ends_with("/g-38argattack.ani") && t.elapsed >= 320.
    {
        change(out, "g-38argnonattack", 1.);
    }
}
