//! CN 56.8.12.0, AT Priest branch 5. The actor stores the learned levels.
//! A zero explicitly supplied in the scenario must not pick the first row.
use super::{Command, Plan, Track, World};
use crate::profile::{field, record, row};
use dnf_catalog::SkillKey;
use dnf_sim::world::Actor;

pub(crate) fn value(actor: &Actor, id: u32, column: usize) -> f64 {
    let level = actor.passives.get(&id).copied().unwrap_or(0);
    if level == 0 {
        return 0.;
    }
    let skill = record(SkillKey::new(14, 5, id));
    row(skill, level.min(skill.maximum), column)
}

/// AggressiveCancelData.etc, keyed by skill, independent of the VP selected.
pub(crate) fn aggressive(id: u32) -> bool {
    matches!(id, 297 | 300 | 305 | 309 | 311 | 312 | 313)
}

pub(super) fn adjust_cost(w: &World, plan: &mut Plan) {
    if plan.free {
        return;
    }
    let id = plan.request.key.id;
    // 7142 skill panels: equipment and Tension combine in single precision.
    // 294 at rank 48 takes 188 MP from 200 (integer rates give 189).
    // Keep the fraction through both rates: 315 takes 1594, not 1593.
    // The three CN SKLs without [weapon effect type] [physical] still
    // receive Tension. Grab Blow's rank-53 cost is 109 * 0.9 = 98 MP.
    let loadout = if w.actor().weapon == "job14.5" && !matches!(id, 288 | 291 | 299) {
        1.05_f32
    } else {
        1.
    };
    let tension = 1. + value(w.actor(), 285, 3) as f32 / 1000.;
    plan.cost.mp = (plan.cost.mp as f32 * loadout * tension) as i64;
    // Independent stacks spend a fraction on every cast. The two VP
    // panels show 417 -> 208 and 1079 -> 539 MP, but cubes are whole
    // items (1 -> 1 and 3 -> 2). Split follow-ups have no extra stack.
    if plan.cost.charges > 1 {
        let count = plan.cost.charges as i64;
        plan.cost.mp /= count;
        plan.cost.cubes = (plan.cost.cubes + count - 1) / count;
    }
    if w.actor().passives.get(&285).copied().unwrap_or(0) == 0 {
        return;
    }
    if !aggressive(id) && !matches!(id, 307 | 313 | 316) {
        let discount = field(record(SkillKey::new(14, 5, 285)), 0);
        plan.cost.cooldown *= (1000. - discount) / 1000.;
    }
}

const SPIRIT: &str = "bodySpiritBecomeOne";
const SPIRIT_BASE: &str = "infighterSpiritBaseSpeed";

pub(super) fn prepare_spirit(w: &World, out: &mut Vec<Command>) {
    // The #29 icon is present in the 7142 preset before and after casting
    // 299. PRE58 and PRE59 match on 302/303/304/308 within 10 ms.
    let skill = record(SkillKey::new(14, 5, 299));
    out.push(Command::Set(
        SPIRIT_BASE,
        row(skill, skill.level, 1) / 1000.,
    ));
    if !w.flag("unprepared") {
        apply_spirit(w, out);
    }
}

pub(super) fn apply_spirit(w: &World, out: &mut Vec<Command>) {
    let actor = w.actor();
    if actor.passives.get(&299).copied().unwrap_or(0) == 0 {
        return;
    }
    // The PvE static duration is zero. Refresh the same state and
    // replace both level columns together, including after a manual cast.
    out.extend([
        Command::Buff(SPIRIT, -1.),
        Command::Set("bodySpiritPower", value(actor, 299, 0) / 1000.),
        Command::Set("bodySpiritSpeed", value(actor, 299, 1) / 1000.),
    ]);
}

pub(super) fn spirit_delta(w: &World) -> f64 {
    // Measured ANI rates include the preset Lv10 attack-speed points.
    // Extrapolate only the difference for non-preset ranks.
    let active = if w.has(SPIRIT) {
        w.var("bodySpiritSpeed")
    } else {
        0.
    };
    active - w.var(SPIRIT_BASE)
}

pub(super) fn spirit_speed(w: &World, t: &Track) -> f64 {
    if t.rate > 0. {
        spirit_delta(w) / t.rate
    } else {
        0.
    }
}

pub(crate) struct Modifiers {
    pub(crate) skill_factor: f64,
    pub(crate) physical_factor: f64,
}

// [increase grow type skill damage] supplies the *column*, not the bonus.
// Holy Fist Training is a physical attack modifier and must not also be
// applied to the skill's damage percentage.
pub(crate) fn modifiers(w: &World) -> Modifiers {
    let a = w.actor();
    let mut skill_factor = 1.;
    for (id, column) in [(284, 0), (306, 1), (310, 0), (314, 0)] {
        skill_factor *= 1. + value(a, id, column) / 1000.;
    }
    if w.has(SPIRIT) {
        skill_factor *= 1. + w.var("bodySpiritPower");
    }
    Modifiers {
        skill_factor,
        physical_factor: 1. + value(a, 296, 2) / 1000.,
    }
}

// Matched 7142 walks land at 95 in 501.91 ms (K17) and 102 in
// 515.33 ms (K15, released). Calibrate the two Lv1 +100 SKL columns
// against the same actor. Other ranks extrapolate the recorded rows.
pub(crate) fn walk_speed(w: &World) -> f64 {
    let a = w.actor();
    let mut bonus = value(a, 285, 0);
    if w.flag("infighterAggressive") {
        bonus += value(a, 285, 1);
    }
    180. + bonus / 10.
}

pub(crate) fn critical(actor: &Actor) -> f64 {
    value(actor, 306, 0) / 1000.
}

pub(crate) fn accuracy(w: &World) -> f64 {
    value(w.actor(), 296, 0) / 1000.
}

pub(crate) fn evasion(w: &World) -> f64 {
    // The second column is displayed in hundredths of a percentage point.
    value(w.actor(), 296, 1) / 10000.
}
