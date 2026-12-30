//! The travelling grenade only tests for impact. Damage belongs
//! to the air or floor explosion, on that same registered object.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation";
fn template(skill: u32) -> Option<(u32, &'static str)> {
    match skill {
        56 => Some((22219, "grenadenone")),
        57 => Some((22220, "grenadelight")),
        58 => Some((22221, "grenadewater")),
        _ => None,
    }
}

pub(in crate::live) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let (id, stem) = template(p.request.key.id).ok_or("invalidRule")?;
    let flight = format!("{DIR}/{stem}.ani");
    let Some(stage) = p.stages.last_mut() else {
        return Err("invalidRule");
    };
    let Some(b) = stage.cues.iter_mut().find_map(|(_, op)| match op {
        Command::Spawn(b) if b.id == id && b.stage.motion == flight => Some(b),
        _ => None,
    }) else {
        return Err("invalidRule");
    };
    b.stage = Stage::new(&flight)
        .named("rangerGrenade")
        .ms(600.)
        .on(When::Enter, Command::Local("aim", w.y_axis() as f64));
    b.waypoints.clear();
    b.velocity = [0.; 3];
    Ok(())
}
pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.value("burst") != 0. {
        let p = t.previous;
        out.push(Command::Position([p.x, p.y, p.z]));
        return;
    }
    let ms = w.now() - t.start;
    // The same fuse runs during a high throw and after a low throw has landed.
    let aim = t.value("aim") as i32;
    let (dx, vz) = match aim {
        -1 => (ms * 0.4, 0.5),
        1 => (
            (ms * 0.2).min(30.) + ((ms - 150.) * 0.04).clamp(0., 3.),
            -0.42,
        ),
        _ => (ms * 0.35, 0.15),
    };
    let x = t.from.x + f64::from(t.from.dir) * dx.round();
    let y = t.from.y;
    let z = (t.from.z + vz * ms - 0.0005 * ms * ms).round().max(0.);
    out.push(Command::Position([x, y, z]));
    let hitbox = bounds(
        [-12., -5., -12., 24., 10., 24.],
        VolumeOrigin::new(x, y, z, t.pose.dir),
    );
    let impact = ms >= 7.
        && w.targets().iter().any(|b| {
            let p = b.pose;
            b.hp > 0
                && dnf_sim::control::overlaps(
                    hitbox,
                    bounds(b.hurt(), VolumeOrigin::new(p.x, p.y, p.z, 1)),
                )
        });
    if ms < 565. && !impact {
        if t.elapsed >= 230. {
            out.push(Command::LoopClip);
        }
        return;
    }
    let Some((_, stem)) = template(t.skill()) else {
        return;
    };
    let layer = if z > 0. { "air" } else { "floor" };
    let visual = if t.skill() == 58 {
        // Both extra layers are present even when the grenade explodes in the air.
        for (depth, name) in [(-2, "dodge"), (-3, "normal")] {
            out.push(
                Effect::new(format!("{DIR}/grenadeicebombfloor{name}100.ani"))
                    .depth(depth)
                    .rate(1.)
                    .into(),
            );
        }
        "grenadeice"
    } else {
        stem
    };
    let burst = format!("{DIR}/{visual}bomb{layer}");
    let mut hit = Strike::new(
        format!("passiveobject/character/gunner/attackinfo/{stem}.atk"),
        "",
    )
    .pause(0.);
    hit.stagger = Some(1.);
    out.extend([
        Command::Local("burst", 1.),
        Command::ObjectMotion(format!("{burst}dodge.ani"), 1.),
        Effect::new(format!("{burst}normal.ani"))
            .depth(-1)
            .rate(1.)
            .into(),
        Command::Install(hit),
    ]);
}
