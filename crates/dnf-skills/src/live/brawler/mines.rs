//! Six separate landings share one target counter per cast.
use super::*;

pub(in crate::live) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [throw] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    if throw.fx.len() != 4 || throw.objects.len() != 6 {
        return Err("invalidRule");
    }
    // Frame zero already creates the first pair. The explosion's own ANI
    // also creates A and C, leaving only the B replacement in this list.
    throw.fx.drain(..2);
    for (i, mine) in throw.objects.iter_mut().enumerate() {
        if mine.id != 109086666
            || mine.fx.len() != 7
            || mine.attacks.len() < 7
            || !mine.fx[4].motion.ends_with("/explosionb_00.ani")
        {
            return Err("invalidRule");
        }
        mine.fx.truncate(5);
        let explode = 405. + 50. * i as f64;
        mine.fx[4].at = explode;
        mine.fx[4].ms = Some(900.);
        mine.layer.ms = Some(explode + 900.);
        if let Some((at, _)) = mine.path.last_mut() {
            *at = explode + 900.;
        }
        // Defining the start of a window from the first registered hit
        // would bake a specific bag's position and pauses into every cast.
        mine.attacks.truncate(7);
        for (j, strike) in mine.attacks.iter_mut().enumerate() {
            let start = explode + if j == 0 { 60. } else { 50. + 50. * j as f64 };
            let (_, boxes) = strike.windows.pop().ok_or("invalidRule")?;
            strike.windows = vec![(start, boxes)];
            strike.at = start;
            strike.end = Some(explode + 100. + 50. * j as f64);
        }
    }
    Ok(())
}

pub(in crate::live) fn prepare(w: &World, r: Request, plan: &mut Plan) {
    plan.interrupt = w
        .active()
        .is_some_and(|a| a.stage.name == "brawlerBasic" && a.index == 0 && a.frame == 1);
    if r.variant != 2
        || !w
            .active()
            .is_some_and(|a| a.stage.name == "airWalkJump" && a.pose.z > 0.)
    {
        return;
    }
    // No actor action in midair. Register all six now and let the original
    // jump continue. The same horizontal pattern lands from a greater height.
    plan.parallel = true;
    let extra = w.actor().pose.z;
    for (_, op) in plan.stages.remove(0).cues {
        if let Command::Spawn(mut obj) = op {
            for (_, delta) in &mut obj.waypoints {
                delta[2] *= (53. + extra) / 53.;
            }
            obj.stage
                .cues
                .push((When::Enter, Command::Local("airMine", 1.)));
            plan.autonomous.push(Command::Spawn(obj));
        }
    }
    resolve_cues(w.actor().pose, &mut plan.autonomous);
}

pub(in crate::live) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if matches!(s, Signal::Contact(_)) {
        // Each accepted hit delays disposal, not the next damage check.
        out.push(Command::Extend(20.));
    }
    // Install and Remember run in order after the current signal. Check
    // siblings on the first opening tick as well as during a live window.
    if s != Signal::Update || (t.strike().is_none() && !out.iter().any(|op|matches!(op,Command::Install(_)))) {
        return;
    }
    let limit = if t.value("airMine") > 0. { 1 } else { 7 };
    // All damage checks close before the first mine expires. The world
    // temporarily removes the current track while running this callback.
    for i in 0..w.targets().len() {
        let others = w
            .objects()
            .iter()
            .map(|o| &o.track)
            .filter(|o| o.origin.cast == t.origin.cast && o.object == t.object)
            .map(|o| o.contacts(i))
            .sum::<u32>();
        if others + t.contacts(i) >= limit {
            out.push(Command::Remember(i));
        }
    }
}
