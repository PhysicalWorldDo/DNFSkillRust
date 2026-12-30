//! 2:3:264 moves one of the two HS-1 units owned by passive 119.
//! The RX-60 and its collision timer do not supply a visible body here.
use super::*;
use dnf_sim::world::World;
use resident::{deadline, latest};
use serde_json::Value;

pub(super) const KEY: SkillKey = SkillKey::new(2, 3, 264);
pub(super) const HAPPY: &str =
    "passiveobject/character/gunner/animation/hs1/lv95passive/hs-1_3rd_04_happy_body.ani";
pub(super) const HOLOGRAM: &str =
    "passiveobject/character/gunner/animation/hs1/lv95passive/hs-1_3rd_08_hologram_body.ani";

fn observed(track: &Value, start: f64, now: f64, origin: Pose) -> Option<(usize, Resident)> {
    let slot = usize::try_from(track["slot"].as_u64()?).ok()?;
    if slot > 1 || now >= deadline(start, track["end"].as_f64()?) {
        return None;
    }
    let phase = track["body"].as_array()?.iter().rev().find(|p| {
        p["at"]
            .as_f64()
            .is_some_and(|at| deadline(start, at) <= now)
    })?;
    let path = match phase["state"].as_u64()? {
        8 => HAPPY,
        2 => HOLOGRAM,
        _ => return None,
    };
    // A passive_after can advance the position without changing the cel.
    // Keep the child's clock anchored to the frame marker, not the last move.
    let at = phase["at"].as_f64()?;
    let (cel, changed) = latest(phase["frames"].as_array()?, start, at, now)?;
    let (xyz, _) = latest(phase["positions"].as_array()?, start, at, now)?;
    Some((
        slot,
        Resident {
            path,
            pose: Pose {
                x: origin.x + f64::from(origin.dir) * xyz[1].as_f64()?,
                y: origin.y + xyz[2].as_f64()?,
                z: origin.z + xyz[3].as_f64()?,
                ..origin
            },
            frame: Some(u32::try_from(cel[1].as_u64()?).ok()?),
            elapsed: now - changed,
            separate: None,
        },
    ))
}

pub(super) fn sample(w: &World) -> Option<(usize, Resident)> {
    // Time zero is a valid input. Reset clears both ends of the interval.
    let start = w.var("liveHS1Start");
    let end = w.var("liveHS1End");
    let now = w.time();
    if end <= start || now < start || now >= end || w.actor().hp <= 0 {
        return None;
    }
    let live = &six_profession_catalog().find(KEY)?.manifest["live"];
    let route = if w.flag("liveHS1Empty") {
        &live["empty"]
    } else {
        live
    };
    let origin = Pose {
        x: w.var("liveHS1X"),
        y: w.var("liveHS1Y"),
        z: w.var("liveHS1Z"),
        dir: w.var("liveHS1Dir") as i32,
    };
    let (slot, mut unit) = observed(&route["delegated"]["hs1"], start, now, origin)?;
    if !w.flag("liveHS1Alternate") || slot == 0 {
        return Some((slot, unit));
    }
    // Keep the frame markers and remap the low slot's excursion to the
    // high one. In the left-facing sample the assistant is still turning.
    let dir = f64::from(origin.dir);
    let home = if unit.path == HAPPY && origin.dir < 0 {
        -20.
    } else {
        45.
    };
    let u = (((unit.pose.x - origin.x) * dir + 55.) / 215.).clamp(0., 1.);
    unit.pose.x = origin.x + dir * (home + (180. - home) * u);
    unit.pose.y = origin.y - 10. + 20. * u;
    unit.pose.z += 20. * (1. - u);
    Some((0, unit))
}

pub(super) fn draw<'a>(
    view: &mut StageView<'a>,
    body: &'a MotionScript,
    actor: Pose,
    ms: f64,
    selected: Option<(usize, Resident)>,
) {
    let drift = match ms.rem_euclid(800.) as u32 {
        172..317 => -1.,
        572..717 => 1.,
        _ => 0.,
    };
    let mut pair = [(45., 101.), (-55., 81.)].map(|(x, z)| Resident {
        pose: Pose {
            x: actor.x + x * f64::from(actor.dir),
            y: actor.y - 10.,
            z: actor.z + z + drift,
            ..actor
        },
        path: HOLOGRAM,
        frame: None,
        // 2:3:33 restarts just after entering frame 20 of the longer ANI.
        elapsed: ms.rem_euclid(1500.),
        separate: None,
    });
    if let Some((slot, motion)) = selected {
        pair[slot] = motion;
    }
    // Preserve slot order at equal depth. A unit moving to y+10 passes
    // in front of the actor without disturbing the other resident.
    pair.sort_by(|a, b| a.pose.y.total_cmp(&b.pose.y));
    let mut units = pair.into_iter().peekable();
    while let Some(unit) = units.next_if(|u| u.pose.y < actor.y) {
        view.resident_layer(unit);
    }
    view.ground_layer(body, actor, ms, 1.);
    for unit in units {
        view.resident_layer(unit);
    }
}

#[cfg(test)]
mod tests;
