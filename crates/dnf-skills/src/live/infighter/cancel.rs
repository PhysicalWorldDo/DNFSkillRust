//! Body-ANI recovery windows. The class skill and the release-only
//! interrupt have distinct markers. Directional and target-specific
//! motion offsets must never open a general shortcut window.
use super::{Plan, Track, World, passive};
use crate::profile::learned;

pub(super) const RECOVERY: &str = "infighterRecovery";
const WEAVING: u32 = 288;

fn reached(t: &Track, tag: &str) -> bool {
    t.motion
        .markers
        .iter()
        .any(|m| m.tag == tag && m.frame <= t.frame)
}

fn recovery(w: &World, t: &Track) -> bool {
    if passive::aggressive(t.skill()) {
        // AggressiveCancelData.etc and the seven [special feature] rows.
        // A normal attack filling the gauge cannot acquire the window
        // retroactively. Violent Crush VP1 always plays the red slam.
        let released = t.value("infighterAggressiveCast") != 0.
            || ((t.skill(), t.variant()) == (309, 1) && w.flag("infighterAggressive"));
        return released && reached(t, "Aggressive CancelOffset");
    }
    reached(t, "WillOfFistCancelTiming")
}

pub(super) fn prepare(w: &World, plan: &mut Plan) {
    let Some(t) = w.active() else { return };
    let from = t.skill();
    let to = plan.request.key.id;
    if from == to || learned(w, 284) == 0 || matches!(from, 0 | 169 | 170 | 174) {
        return;
    }
    // K205 backD and K209 dBack199/212: the sway starts while the
    // second punch is still stopped. Its direction was chosen relative
    // to the combo's facing, before the held arrow can turn the body.
    if from == 292 && to == WEAVING {
        plan.keep_facing = true;
    } else if t.freeze > 0.
        && (from, to) != (293, 292)
        && !(from == 304 && reached(t, "WillOfFistCancelTiming"))
    {
        // K217 G → D at +162 ms can leave the turning jab during its
        // 30 ms stop. K256/K258/K259: the last straight also allows a
        // new shortcut during contact freeze, with or without VP2.
        // Its two earlier punches retain the separate VP queue.
        return;
    }
    // Weaving's own follow-up and the VP shortcuts are handled by their
    // controllers. An ordinary hand-off still goes through World::cast,
    // so failed level, target, cost and cooldown checks leave the body alone.
    if to == WEAVING && (matches!(from, 291 | 307 | 313 | 316) || passive::aggressive(from)) {
        return;
    }
    if recovery(w, t) {
        plan.interrupt = true;
        plan.cancel_reason = RECOVERY;
    } else if from == WEAVING || to == WEAVING {
        plan.interrupt = true;
        plan.cancel_reason = "weaving";
    }
}
