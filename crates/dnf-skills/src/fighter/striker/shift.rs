//! Muscle Shift. The destination pays its own costs and must first pass
//! the normal cast checks. Only a successful interrupt consumes a charge.
use super::*;
use crate::common::damage::rank;

fn recharge(w: &World) -> Option<f64> {
    if learned(w, 91) == 0 {
        return None;
    }
    let limit = rank(w, 91, 0) + rank(w, 27, 1);
    let period = (rank(w, 91, 2) + rank(w, 27, 11)).max(1.);
    let due = w.var("shiftDue").max(w.now());
    (((due - w.now()) / period).ceil() < limit).then_some(due + period)
}
fn open(t: &Track, dest: u32) -> bool {
    let marker = t.value("cancelReady") > 0.;
    match t.skill() {
        28 | 48 | 123 => marker,
        1 | 4 | 5 | 6 | 17 | 19 | 46 | 47 | 58 | 68 | 71 | 80 | 82 | 83 | 102 | 103 => {
            marker
                || t.value("contacted") > 0.
                || (t.skill() == 83
                    && matches!(dest, 17 | 58)
                    && t.stage.name == "rise"
                    && t.pose.z > 0.)
                || (t.elapsed > 0.
                    && matches!(
                        (t.skill(), t.variant(), t.stage.name.as_str()),
                        (47, 1, "punch")
                            | (82, 0, "barrage")
                            | (83, 0, "land")
                            | (102, 2, "heavyPunch")
                            | (103, 1, "whip")
                    ))
        }
        _ => false,
    }
}
pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    let t = w.active()?;
    let r = w.selection();
    if key != "shift" {
        return None;
    }
    match r.key.id {
        91 => linked(w, if t.skill() == 6 { 80 } else { 6 }, Some(0)).map(InputAction::Cast),
        452 => Some(InputAction::Cast(r)),
        82 if r.variant == 1 && t.stage.name == "basic" => Some(InputAction::Cast(r)),
        28 | 47 | 48 | 123 | 124 => Some(
            if !(t.value("cancelReady") > 0. || t.skill() == 47 && t.stage.name == "punch") {
                InputAction::Refuse("window")
            } else if recharge(w).is_none() {
                InputAction::Refuse("muscleShift")
            } else {
                InputAction::Interrupt("shift")
            },
        ),
        _ => None,
    }
}
pub(super) fn setup(w: &World, p: &mut Plan) {
    let Some(t) = w.active() else { return };
    let dest = p.request.key.id;
    if t.skill() == dest
        || !matches!(
            dest,
            1 | 4
                | 5
                | 6
                | 17
                | 19
                | 28
                | 46
                | 47
                | 48
                | 58
                | 68
                | 71
                | 80
                | 82
                | 83
                | 102
                | 103
                | 123
                | 124
        )
    {
        return;
    }
    let basic = t.stage.name == "basic" && dest == 82 && p.request.variant == 1 && w.held("shift");
    if !basic && (!open(t, dest) || w.selection().key.id == 452 && !w.held("shift")) {
        return;
    }
    if recharge(w).is_none() {
        return;
    }
    p.interrupt = true;
    p.cancel_reason = "shift";
    p.stages[0]
        .cues
        .push((When::Enter, Command::Local("shifted", 1.)));
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    match s {
        Signal::Interrupt if t.conclusion == Some("shift") => {
            if let Some(due) = recharge(w) {
                out.push(Command::Set("shiftDue", due));
            }
            if t.skill() == 47 && t.variant() == 2 && t.stage.name == "punch" {
                out.push(
                    Spawn::new(109128458, 2)
                        .from(t.pose)
                        .rate(t.value("base"))
                        .into(),
                );
            }
        }
        Signal::Contact(_) => {
            out.push(Command::Local("contacted", 1.));
            if t.value("shifted") > 0.
                && t.strike().is_some_and(|a| !a.key.is_empty())
                && let Some(b) = w.buffs().get("superArmor")
            {
                let skill = record(t.request().key.profession().skill(91));
                let ms = (b.until - w.now() + field(skill, 1)).min(field(skill, 2));
                out.extend([
                    Command::Local("shifted", 0.),
                    Command::Buff("superArmor", ms),
                ]);
            }
        }
        _ => {}
    }
}
