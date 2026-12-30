//! In the air the first motion is already the palm strike. Preserve the
//! launch height and lower each floor cue to the ground under its volley.
use super::*;

pub(in crate::live) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let height = w.actor().pose.z;
    if height <= 0. {
        return Ok(());
    }
    if p.stages.len() != 4 {
        return Err("invalidRule");
    }
    p.air = true;
    p.interrupt = w
        .active()
        .is_some_and(|t| t.skill() == 0 && t.stage.name == "airWalkJump");
    let jump = p.stages.remove(0);
    let palm = &mut p.stages[0];
    palm.arc = None;
    palm.travel = Travel::Linear(0.);
    for (_, op) in &mut palm.cues {
        match op {
            Command::Effect(fx) => fx.offset[2] = -height,
            Command::Spawn(o) if o.id == 26236 => o.offset[2] = -height,
            Command::Spawn(o) if matches!(o.id, 26235 | 26237 | 109129315) => {
                for (_, pos) in &mut o.waypoints {
                    pos[2] *= if o.id == 26235 {
                        (height - 3.).max(0.) / 197.
                    } else {
                        height / 200.
                    };
                }
            }
            _ => {}
        }
    }
    for (_, op) in jump.cues {
        if let Command::Spawn(mut clone) = op
            && clone.id == 109129314
        {
            clone.stage.motion =
                "character/fighter/animation/lightdragonthirteennenhitillusion_body.ani".into();
            clone.stage.duration = Some(852.);
            clone.waypoints.clear();
            clone.stage.cues.retain_mut(|(at, op)| match op {
                Command::Effect(fx) if fx.name.ends_with("nenhitillusion_02.ani") => {
                    *at = When::Enter;
                    true
                }
                Command::Local(..) => true,
                _ => false,
            });
            palm.cues.push((When::Enter, Command::Spawn(clone)));
        }
    }
    let dive = &mut p.stages[1];
    dive.travel = Travel::Linear(if p.request.variant == 2 { 209. } else { 220. });
    dive.arc = Some((0., 0.));
    Ok(())
}
