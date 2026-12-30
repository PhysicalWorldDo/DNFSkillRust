//! Radiant Wing Driver. The reach only selects a victim. Two direct
//! cannons flank the area hit, the last one outliving the actor.
use super::*;
use crate::fighter::jump::{GRAVITY, LIFT, height};
const AIR: &str = "character/fighter/animation/shiningwingsflaptryair.ani";
const RISE: &str = "character/fighter/animation/shiningwingsflapattackstart03_body.ani";
const LAND: &str = "character/fighter/animation/shiningwingsflapattackstart03end_body.ani";
const FLOOR: &str = "passiveobject/character/fighter/animation/shiningwingsflap/shiningwingsflapattackeffect05floor_00.ani";

pub(super) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [reach, finish] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    if reach.attacks.len() != 1 || reach.attacks[0].slot != "140" || finish.objects.len() != 7 {
        return Err("invalidRule");
    }
    reach.attacks.clear();
    let assistant = finish
        .objects
        .iter_mut()
        .find(|o| o.id == 109054655)
        .ok_or("invalidRule")?;
    // The imported demo ended while the replacement layer was still active.
    assistant.layer.ms = Some(1783.);
    assistant.fx.first_mut().ok_or("invalidRule")?.ms = Some(1783.);
    Ok(())
}

pub(super) fn prepare(
    w: &World,
    plan: &mut Plan,
    cast: &Cast,
    air: bool,
) -> Result<(), &'static str> {
    plan.air = air;
    plan.interrupt = air;
    let p = w.actor().pose;
    let victim = if air {
        // Both orientations catch the stationary bag during a jump.
        plan.stages[0] = Stage::new(AIR).rate(plan.rate).ms(11.);
        victim_at(w, p, [-120., -35., -180., 240., 70., 265.])
    } else {
        victim_at(w, p, [-22., -35., -5., 130., 70., 130.])
    };
    let Some(i) = victim else {
        if air {
            return leg_suplex::fall(
                w,
                plan,
                Stage::new(AIR).rate(plan.rate),
                "character/fighter/animation/jump.ani",
            );
        }
        plan.stages.truncate(1);
        plan.stages[0].duration = Some(300.);
        return Ok(());
    };
    if air {
        let lead = w.active().ok_or("missingLead")?;
        let speed = if lead.stage.name == "airWalkJump" {
            LIFT - GRAVITY * (w.now() - lead.start - 100.) / 1000.
        } else {
            545.
        };
        plan.stages[0].cues.extend([
            (When::Enter, Command::Local("wingAt", w.now())),
            (When::Enter, Command::Local("wingZ", p.z)),
            (When::Enter, Command::Local("wingV", speed)),
        ]);
        plan.stages[1] = Stage::new(RISE).ms(275.).rate(plan.rate);
        plan.stages.push(Stage::new(LAND).ms(906.).rate(plan.rate));
    }
    let finish = plan.stages.last_mut().unwrap();
    // Rebuild the object cues once, including the two liveTail timers.
    // Bind both direct pulses before recovery, while the victim is known.
    finish
        .cues
        .retain(|(_, op)| !matches!(op, Command::Spawn(_) | Command::Timeline(_)));
    for (index, obj) in cast.stages[1].objects.iter().enumerate() {
        let mut spawn = obj.spawn(w, 1, index, None, false);
        if spawn.id == 30582 {
            let mut strike = Strike::new("", "").pause(0.);
            strike.direct = Some(i);
            spawn
                .stage
                .cues
                .push((When::Enter, Command::Install(strike)));
        }
        let mut at = obj.layer.at;
        if air {
            at -= 409.;
            match spawn.id {
                109064741 => {
                    spawn = Spawn::new(109054652, "").path(FLOOR).rate(plan.rate);
                    spawn.stage.duration = Some(488.);
                    spawn.offset = [0., 0., 1.];
                }
                109054653 | 109054654 | 109054655 | 109064740 => {
                    spawn.offset[0] -= if obj.layer.reverse { -63. } else { 63. };
                    spawn.offset[2] -= 1.;
                }
                _ => {}
            }
        }
        cue(finish, 0., at, spawn.into());
    }
    Ok(())
}
pub(super) fn travel(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.stage.motion != AIR && t.stage.motion != RISE {
        return;
    }
    let sec = (w.now() - t.value("wingAt")) / 1000.;
    let z = if t.stage.motion == RISE && t.elapsed >= t.limit - w.dt() {
        0.
    } else {
        height(t.value("wingZ"), t.value("wingV"), sec)
    };
    out.push(Command::Position([t.from.x, t.from.y, z]));
}
