//! Block Buster EX samples direction at takeoff, after the ready pose.
use super::*;

pub(in crate::live) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    plan.interrupt = w
        .active()
        .is_some_and(|t| t.stage.name == "brawlerBasic" && t.index == 0 && t.frame == 1);
    plan.stages[1].name = "blockJump".into();
    if plan.request.variant != 1 {
        return Ok(());
    }
    if w.active()
        .is_some_and(|t| t.stage.name == "airWalkJump" && t.pose.z > 0.)
    {
        let motion = "character/fighter/animation/blockbusterexairready_body.ani";
        w.library()
            .timed_motion(plan.request.key, motion, 1.722, Some(113.))
            .ok_or("missingMotion")?;
        plan.interrupt = true;
        plan.air = true;
        plan.stages[0].motion = motion.into();
        plan.stages[0].duration = Some(113.);
    }
    // The moving brick owns the five projectiles, including those fired
    // after the actor has recovered. Use its pose for each spawn.
    for (_, op) in &mut plan.stages[1].cues {
        if let Command::Spawn(block) = op
            && block.id == 21102
        {
            for n in 0..5 {
                const BURST: &str = "passiveobject/character/fighter/animation/blockbusterex/throwexplosion/explosion_01.ani";
                let mut blast = Spawn::new(21121, "").path(BURST).scale(1.56).rate(1.);
                blast.stage.duration = Some(961.);
                let mut hit = Strike::new(
                    "passiveobject/character/fighter/attackinfo/blockbusterexexplosion.atk",
                    "",
                )
                .pause(0.);
                hit.stagger = Some(2.);
                // The wide sprite reaches past its damaging core. With
                // the fixed bag 188 px connects, the 197 px burst misses.
                hit.scale = 4. / 3. / 1.56;
                blast.stage.cues.push((When::Enter, Command::Install(hit)));
                block
                    .stage
                    .cues
                    .push((When::Time(299. + n as f64 * 121.), blast.into()));
            }
        }
    }
    Ok(())
}

pub(in crate::live) fn jump(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) -> bool {
    match s {
        Signal::Enter => {
            let dir = t.pose.dir * w.x_axis();
            let dx = if w.held("down") || dir < 0 {
                0.
            } else if dir > 0 {
                146.
            } else {
                48.
            };
            out.push(Command::Local("blockDx", dx));
            false
        }
        Signal::Travel => {
            let u = (t.elapsed / 149.).clamp(0., 1.);
            let p = t.from;
            let z = if p.z > 0. {
                p.z * (1. - u * u)
            } else {
                400. * u * (1. - u)
            };
            out.push(Command::Position([
                p.x + p.dir as f64 * t.value("blockDx") * u,
                p.y,
                z,
            ]));
            true
        }
        _ => false,
    }
}
