//! The direction is sampled once at cast start. A normal midair cast
//! enters JumpSpin immediately, while the box still needs its own ascent.
use super::*;

pub(in crate::live) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let air = w
        .active()
        .is_some_and(|a| a.skill() == 0 && a.stage.name == "airWalkJump" && a.pose.z > 0.);
    if !air && !w.held("down") {
        return Ok(());
    }
    plan.interrupt = air;
    plan.air = air;
    let boxed = plan.request.variant == 1;
    if air && !boxed {
        plan.stages.remove(0);
        // The remaining phases retain their original object and attack
        // cues. Their travel no longer uses the ground route's indices.
        for stage in &mut plan.stages {
            stage.name = "mineStay".into();
        }
        plan.stages[1].name = "mineDrop".into();
        return Ok(());
    }
    let start = &mut plan.stages[0];
    let motion = if boxed {
        "character/fighter/animation/dragonmineboxattackstart_jump.ani"
    } else {
        "character/fighter/animation/dragonminestraightjumpstart.ani"
    };
    let ms = if boxed { 184. } else { 95. };
    w.library()
        .timed_motion(plan.request.key, motion, 1.722, Some(ms))
        .ok_or("missingMotion")?;
    start.motion = motion.into();
    start.duration = Some(ms);
    start.name = if boxed { "mineBoxRise" } else { "mineRise" }.into();
    if boxed {
        for (at, op) in &mut start.cues {
            if let Command::Spawn(obj) = op {
                *at = When::Time(37.);
                obj.stage.motion =
                    "passiveobject/character/fighter/animation/dragonmine/tal/flyingbox_b.ani"
                        .into();
                // In-place release starts at the caster's hands. The box
                // reaches ground when the caster reaches the spin apex.
                let height = if air { 130. } else { 70. };
                let u = 37. / ms;
                let z = w.actor().pose.z;
                obj.offset = [0., 0., height - (220. - (220. - z) * (1. - u) * (1. - u))];
                obj.velocity = [0.; 3];
                obj.waypoints = (0..=10)
                    .map(|i| {
                        let f = f64::from(i) / 10.;
                        (148. * f, [0., 0., -height * f * f])
                    })
                    .collect();
            }
        }
    } else {
        plan.stages[2].name = "mineDrop".into();
        // The shorter vertical jump reaches the floor in 36–38 ms.
        plan.stages[2].duration = Some(37.);
    }
    Ok(())
}

pub(in crate::live) fn travel(t: &Track, out: &mut Vec<Command>) -> bool {
    let p = t.from;
    let u = (t.elapsed / t.limit).clamp(0., 1.);
    let z = match t.stage.name.as_str() {
        "mineStay" => p.z,
        "mineDrop" => p.z * (1. - u) * (1. - u),
        "mineRise" => 66. * u,
        "mineBoxRise" => 220. - (220. - p.z) * (1. - u) * (1. - u),
        _ => return false,
    };
    out.push(Command::Position([p.x, p.y, z]));
    true
}
