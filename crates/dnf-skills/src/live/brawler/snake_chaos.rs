//! Snake Chaos uses the victim of the opening fog as its destination.
//! Neither the facing direction nor a previous dash fixes that position.
use super::*;

const VICTIM: &str = "snakeChaosVictim";
pub(in crate::live) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    p.stages[1].travel = Travel::Linear(0.);
    let ready = &mut p.stages[0];
    ready.cues.push((When::Enter, Command::Set(VICTIM, 0.)));
    if w.active()
        .is_some_and(|a| a.stage.name == "airWalkJump" && a.pose.z > 0.)
    {
        const AIR: &str = "character/fighter/animation/snakechaosreadyb_body.ani";
        w.library()
            .timed_motion(p.request.key, AIR, 1., ready.duration)
            .ok_or("missingMotion")?;
        p.air = true;
        p.interrupt = true;
        ready.motion = AIR.into();
        for (at, op) in &mut ready.cues {
            if let Command::Spawn(fog) = op {
                *at = When::Time(441.);
                fog.offset[2] = -w.actor().pose.z;
            }
        }
    }
    Ok(())
}

pub(in crate::live) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) -> bool {
    if let Some(object) = t.object {
        if object == 109064789
            && t.value("livePhase") == 0.
            && let Signal::Contact(i) = s
            && w.var(VICTIM) == 0.
            && w.active()
                .is_some_and(|a| a.origin.cast == t.origin.cast && a.index == 0)
        {
            out.push(Command::Set(VICTIM, (i + 1) as f64));
        }
        return false;
    }
    let victim = (w.var(VICTIM) as usize).checked_sub(1);
    match (t.index, s) {
        (0, Signal::Travel) => {
            let mut p = t.from;
            if t.elapsed >= t.limit {
                p.z = 0.;
                if let Some(target) = victim.and_then(|i| w.targets().get(i)) {
                    p.x = target.pose.x;
                    p.y = target.pose.y + 1.;
                }
            }
            out.push(Command::Position([p.x, p.y, p.z]));
            return true;
        }
        (1, Signal::Update) => {
            // These two short-lived auxiliary objects are created only
            // for the marked target. Keep them separate from the eight
            // area pulses that start in the next part of the motion.
            out.retain_mut(|op| {
                if let Command::Spawn(obj) = op
                    && obj.id == 30582
                {
                    let Some(i) = victim else {
                        return false;
                    };
                    let mut hit = Strike::new("", "").pause(0.);
                    hit.direct = Some(i);
                    obj.stage.cues.push((When::Enter, Command::Install(hit)));
                }
                true
            });
        }
        _ => {}
    }
    false
}
