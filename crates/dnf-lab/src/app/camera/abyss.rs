//! Slash of Hell moves the 7142 camera even when the sword misses.
use super::*;
use dnf_sim::world::World;

const KEY: SkillKey = SkillKey::new(0, 2, 96);

pub(super) fn pan(mut trial: Trial, room: &RoomScript, w: &World) -> Option<Pan> {
    let (cast, start, result) = w.last_cast()?;
    let actor = w.actor();
    if cast.key != KEY || !matches!(cast.variant, 0 | 2) || actor.hp <= 0 {
        return None;
    }

    let now = w.time();
    let mut focus = actor.pose;
    let dir = f64::from(focus.dir);
    let until = match (w.active(), result) {
        (Some(t), None)
            if t.request().key == KEY
                && t.variant() == cast.variant
                && t.start == start
                && t.stage.motion == "178" =>
        {
            now
        }
        (None, Some("complete")) => {
            // A walk, turn or recovery can start a new idle pose without
            // another paid cast. Never restart the sweep from that pose.
            let end = w.var("slashOfHellReturnAt");
            if end <= start
                || end != actor.pose_since
                || actor.gait.moving()
                || dir != w.var("slashOfHellFacing")
            {
                return None;
            }
            end
        }
        _ => return None,
    };

    // Landmarks travel at 1 world unit/ms and hold 398 px left at 1.59375x.
    // A 300-unit excursion through the 50-unit half-band leaves 80 px
    // after the focus returns. Reconstruct both legs even on a sparse seek.
    // Clip only the final projection so the left wall releases late.
    let outward = (until - start).clamp(0., 300.);
    let remaining = (outward - (now - until)).max(0.);
    trial.observe(focus.x + dir * outward);
    focus.x += dir * remaining;
    Some(trial.pan(room, focus))
}
