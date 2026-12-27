//! The 369 companion is already in the room when 346 is pressed. Only the
//! pose of that resident changes. Direct FX are independent world tracks.
use super::*;
use dnf_sim::world::World;
use serde_json::Value;

pub(crate) const KEY: SkillKey = SkillKey::new(3, 5, 346);
pub(crate) const IDLE: &str = "character/mage/animation/madstaysinistersmilingeyes_04.ani";
pub(crate) const BODY: [&str; 4] = [
    "character/mage/animation/terribleroarstart_mad.ani",
    "character/mage/animation/terribleroarwavestart_mad.ani",
    "character/mage/animation/terribleroarwaveroof_madbig.ani",
    "character/mage/animation/terribleroarwaveend_mad.ani",
];
const HIT: &str = "terribleroarwaveroof_hit01_00.ani";

// Each marker is relative to its own phase. Compare absolute clocks so the
// first sample at a boundary already uses the new cel, including a 3 -> 0
// wrap during WaveRoof. There are 19 markers with a bag and 22 without.
fn marker(body: &[Value], start: f64, time: f64) -> Option<(usize, u32, f64)> {
    let i = body.partition_point(|p| {
        p["at"]
            .as_f64()
            .is_some_and(|ms| resident::deadline(start, ms) <= time)
    });
    let phase = body.get(i.checked_sub(1)?)?;
    let offset = phase["at"].as_f64()?;
    let (entry, at) = resident::latest(phase["frames"].as_array()?, start, offset, time)?;
    Some((i, u32::try_from(entry[1].as_u64()?).ok()?, at))
}

pub(super) fn sample(w: &World) -> Option<Resident> {
    let key = w.selection().key;
    if key.profession() != KEY.profession() || w.actor().hp <= 0 {
        return None;
    }
    let end = w.var("liveRoarEnd");
    let now = w.time();
    if end <= 0. || w.objects().iter().any(|o| o.track.object == Some(26710)) {
        return None;
    }
    if now >= end {
        // All three receipts return directly to MadStay frame 0. Do not
        // rewind the actor, or stop effects that outlast the body.
        let a = w.actor();
        return (w.active().is_none() && a.gait == Gait::Idle && key == KEY).then(|| Resident {
            separate: None,
            pose: Pose {
                x: a.pose.x + 70. * f64::from(a.pose.dir),
                y: a.pose.y + 1.,
                ..a.pose
            },
            path: IDLE,
            frame: None,
            elapsed: now - end,
        });
    }
    let live = &six_profession_catalog().find(KEY)?.manifest["live"];
    let route = if w.flag("liveRoarEmpty") {
        &live["empty"]
    } else {
        live
    };
    let body = route["roar"]["body"].as_array()?;
    let (phase, frame, at) = marker(body, w.var("liveRoarStart"), now)?;
    // Scheduled variables advance at simulation ticks. Only a marker inside
    // the display clock's pending fraction can lead those variables.
    let (phase, frame) = if at > w.now() {
        (phase, frame)
    } else {
        (
            w.var("liveRoarBody") as usize,
            w.var("liveRoarFrame") as u32,
        )
    };
    let dir = w.var("liveRoarDir");
    Some(Resident {
        // Hit01 and its children already draw from the direct FX at y=255.
        separate: (phase == 3).then_some(HIT),
        pose: Pose {
            x: w.var("liveRoarX") + 70. * dir,
            y: w.var("liveRoarY") + 1.,
            z: w.var("liveRoarZ"),
            dir: dir as i32,
        },
        path: *BODY.get(phase.checked_sub(1)?)?,
        frame: Some(frame),
        elapsed: now - at,
    })
}

#[cfg(test)]
mod tests;
