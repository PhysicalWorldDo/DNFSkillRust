//! Queenly Finale locks to the first body contact. Facing is retained
//! even when the target is behind the caster.
use super::*;
const AIR: &str = "character/fighter/animation/finaleofthequeenstartair_neograppler.ani";
pub(super) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [start, drop, kick, finish] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    // Remove the sampled target's X offset and handoff samples belonging
    // to the previous animation. Keep the offstage height during the drop.
    start.dx = 0.;
    start.travel.clear();
    drop.travel.retain(|(_, p)| p[0] == 0.);
    kick.travel.clear();
    // All three wall-clock phases include a 90 ms stop. The finale
    // object starts on the same update as the last actor strike.
    let Some(blast) = finish.objects.first_mut().filter(|o| o.id == 109067759) else {
        return Err("invalidRule");
    };
    blast.layer.at = finish.attacks.first().ok_or("invalidRule")?.at;
    for phase in [start, kick, finish] {
        let [hit] = phase.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        hit.pause = 90.;
        hit.end = hit.end.map(|ms| ms - hit.pause);
        phase.ms = None;
    }
    Ok(())
}
pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let Some(t) = w.active() else { return Ok(()) };
    if t.stage.name == "grapplerBasic" && t.frame == 1 {
        p.interrupt = true;
    }
    if t.stage.name == "airWalkJump" && t.pose.z > 0. {
        w.library()
            .timed_motion(p.request.key, AIR, 1., None)
            .ok_or("missingMotion")?;
        p.interrupt = true;
        p.air = true;
        let start = &mut p.stages[0];
        start.motion = AIR.into();
        for (when, op) in &mut start.cues {
            if let Command::Install(hit) = op {
                hit.open = 180.;
                *when = When::Time(hit.open);
            }
        }
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Contact(i) if t.value("queenVictim") == 0. => {
            out.push(Command::Local("queenVictim", (i + 1) as f64))
        }
        Signal::Travel => {
            let mut p = t.from;
            p.z *= (1. - t.elapsed / 60.).max(0.);
            if t.elapsed >= t.limit
                && let Some(target) = (t.value("queenVictim") as usize)
                    .checked_sub(1)
                    .and_then(|i| w.targets().get(i))
            {
                p.x = target.pose.x;
                p.y = target.pose.y;
            }
            out.push(Command::Position([p.x, p.y, p.z]));
        }
        _ => {}
    }
}
