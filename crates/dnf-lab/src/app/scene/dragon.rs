//! 12:4:129 commands the already-present 26360 owned by 131. The resident
//! has a movement clock separate from its ANI frame changes.
use super::*;
use dnf_sim::world::World;
use resident::latest;

pub(super) const KEY: SkillKey = SkillKey::new(12, 4, 129);
pub(super) const STAY: &str =
    "passiveobject/character/knight/animation/summonastr/summonastr_astrac_stay.ani";
const BREATH: &str =
    "passiveobject/character/knight/animation/dragonbreath/dragonbreath_astrac.ani";

pub(super) fn sample(w: &World) -> Option<Resident> {
    let key = w.selection().key;
    if key.profession() != KEY.profession() || w.actor().hp <= 0 {
        return None;
    }
    let end = w.var("liveDragonEnd");
    if end <= 0. || w.objects().iter().any(|o| o.track.object == Some(26360)) {
        return None;
    }
    let now = w.time();
    if now >= end {
        let a = w.actor();
        if key != KEY || w.active().is_some() || a.gait != Gait::Idle {
            return None;
        }
        // End is the first frame 0 after two complete return loops. Preserve
        // its measured height before handing back to the normal idle drift.
        let elapsed = now - end;
        let z = if elapsed < 80. {
            w.var("liveDragonDZ")
        } else {
            idle::dragon_height(elapsed)
        };
        return Some(Resident {
            separate: None,
            pose: Pose {
                x: a.pose.x - 55. * f64::from(a.pose.dir),
                y: a.pose.y + 1.,
                z: a.pose.z + z,
                ..a.pose
            },
            path: STAY,
            frame: None,
            elapsed,
        });
    }

    let start = w.var("liveDragonStart");
    let live = &six_profession_catalog().find(KEY)?.manifest["live"];
    let route = if w.flag("liveDragonEmpty") {
        &live["empty"]
    } else {
        live
    };
    let body = route["dragon"]["body"].as_array()?;
    let mut state = w.var("liveDragonState") as u32;
    let mut frame = w.var("liveDragonFrame") as u32;
    let mut position = [
        w.var("liveDragonDX"),
        w.var("liveDragonDY"),
        w.var("liveDragonDZ"),
    ];
    let mut elapsed = now - start;

    // The first idle sample precedes state 4. From then on only advance the
    // scheduled values for markers in the pending part of a simulation step.
    if let Some(phase) = body.iter().rev().find(|p| {
        p["at"]
            .as_f64()
            .is_some_and(|t| resident::deadline(start, t) <= now)
    }) {
        let at = phase["at"].as_f64()?;
        if resident::deadline(start, at) > w.now() {
            state = phase["state"].as_u64()? as u32;
        }
        let (cel, changed) = latest(phase["frames"].as_array()?, start, at, now)?;
        elapsed = now - changed;
        if changed > w.now() {
            frame = cel[1].as_u64()? as u32;
        }
        let (xyz, moved) = latest(phase["positions"].as_array()?, start, at, now)?;
        if moved > w.now() {
            position = [xyz[1].as_f64()?, xyz[2].as_f64()?, xyz[3].as_f64()?];
        }
    }
    let dir = w.var("liveDragonDir");
    Some(Resident {
        // Both static layers come from the ANI itself. Its frame 5 offset
        // does not establish a separate fire object or a direct visual.
        separate: None,
        pose: Pose {
            x: w.var("liveDragonX") + dir * position[0],
            y: w.var("liveDragonY") + position[1],
            z: w.var("liveDragonZ") + position[2],
            dir: dir as i32,
        },
        path: match state {
            3 | 4 => STAY,
            7 => BREATH,
            _ => return None,
        },
        frame: Some(frame),
        elapsed,
    })
}

#[cfg(test)]
mod tests;
