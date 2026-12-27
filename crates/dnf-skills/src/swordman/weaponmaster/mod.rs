//! Weapon Master. Weapon-specific moves and timing layer on top of
//! shared swordman actions, using the same world and contact code.
use crate::{profile::*, swordman::shared};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

mod charge;
mod dance;
mod dragon;
mod flow;
mod guard;
mod handling;
mod marks;
mod meteor;
pub(crate) mod s025_khazan;
mod status;
mod tempest;
mod ultimate;
mod weapon;
pub(crate) use guard::incoming;

pub(crate) fn mastery(w: &World) -> u32 {
    learned(
        w,
        match w.actor().weapon.as_str() {
            "light" => 4,
            "short" => 12,
            "katana" => 13,
            "heavy" => 14,
            "blunt" => 15,
            _ => return 0,
        },
    )
}
fn voice(name: &str) -> Command {
    Command::Voice(name.to_string())
}
pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    match r.key.id {
        113 => Ok(vec![ultimate::invisible()]),
        // Only the first link shares Tempest's cooldown in both directions.
        114 if r.variant == 0 && w.cooldown(86) > 0. => Err("cooldown"),
        114 => Ok(vec![ultimate::exterminate(r)]),
        236 => Ok(meteor::plan(w, r)),
        235 => Ok(marks::mind(w, r)),
        258 => marks::flash(w, r),
        86 => Ok(tempest::plan(w, r)),
        245 => Ok(vec![handling::plan()]),
        73 => Ok(dance::plan(w, r)),
        72 => Ok(dragon::plan(w, r)),
        68 => Ok(charge::crash(w, r)),
        97 => Ok(charge::wave(w, r)),
        98 => Ok(charge::burst(w, r)),
        9 | 67 => weapon::plan(w, r),
        105 | 107..=110 => flow::plan(w, r),
        3 | 7 | 38 | 49 => guard::plan(w, r),
        _ => shared::practice::plan(w, r),
    }
}
pub(crate) fn configure(w: &World, p: &mut Plan) {
    let id = p.request.key.id;
    if id == 8 {
        p.cost.on_end = true;
    }
    for (i, a) in p.stages.iter_mut().enumerate() {
        match id {
            8 => {
                a.manual_media = true;
                a.cues.extend([
                    (When::Enter, voice("R_SM_ATK")),
                    (When::Enter, voice("R_WAVE_CAST_SWORD_WHOOSH")),
                ]);
            }
            46 => {
                a.manual_media = true;
                if i == 0 {
                    a.cues.extend([
                        (When::Enter, voice("SM_UPPER_SLASH")),
                        (When::Frame(2), voice("UPPER_SLASH_01")),
                    ]);
                    if w.actor().weapon == "short" {
                        a.cues.push((
                            When::Enter,
                            Effect::new("shortweaponupperslash").attach().into(),
                        ));
                    }
                } else {
                    a.cues.extend([
                        (When::Enter, voice("SM_UPPERSLASH_ADD")),
                        (
                            When::Enter,
                            Effect::new("shortweaponupperslashafter").attach().into(),
                        ),
                        (When::Frame(1), Effect::new("upperslash2").attach().into()),
                        (When::Frame(1), voice("UPPER_SLASH_02")),
                    ]);
                }
            }
            _ => {}
        }
    }
}
pub(crate) fn cancel(t: &Track, id: u32) -> bool {
    match t.skill() {
        9 => t.variant() == 2 && t.index == 1 && t.elapsed > 110. && !matches!(id, 86 | 245 | 114),
        97 => t.variant() == 1 && t.value("wave") > 0.,
        98 => t.variant() == 2 && t.index == 3 && id == 68 && t.elapsed > 190.,
        169 => id == 49,
        105 | 108 | 110 if t.stage.motion == "106" => matches!(id, 8 | 67 | 7 | 107..=110),
        107 => matches!(id, 8 | 11) && t.elapsed >= 110.,
        109 => id == 16 && t.pose.z > 0.,
        _ => false,
    }
}
pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let id = w.selection().key.id;
    if let Some(a) = weapon::input(w, key) {
        return Some(a);
    }
    match key {
        "linked" if id == 110 => {
            crate::registry::linked(w, if w.has("force") { 107 } else { 105 }, None)
                .map(InputAction::Cast)
        }
        "linked" if id == 245 && !w.has("swords") => Some(InputAction::Refuse("state")),
        "linked" if id == 501 => Some(InputAction::Incoming(100)),
        "A" if id == 245 && w.has("swords") && w.active().is_none() => {
            Some(InputAction::Apply(vec![Command::EndTimer("swordEscort")]))
        }
        "linked" if id == 7 => Some(InputAction::Apply(vec![
            Command::Set("counterUntil", w.now() + 500.),
            Command::Hp(-500),
        ])),
        "A" if id == 105 && w.active().is_some_and(|a| a.stage.motion == "106") => {
            Some(InputAction::Cancel)
        }
        "X" if w.active().is_some_and(|a| a.stage.motion == "106") => {
            let mut p = shared::basic::plan(w);
            if let InputAction::Play(ref mut plan) = p {
                plan.interrupt = true;
                plan.cancel_reason = "complete";
            }
            Some(p)
        }
        _ => None,
    }
}
pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 25 {
        match (t.object, s) {
            (Some(20011), Signal::Update) => s025_khazan::update(w, t, out),
            (None, Signal::Trigger("khazan_replace")) => s025_khazan::replace(w, t, out),
            _ => {}
        }
    }
    if let Signal::Contact(i) = s {
        status::contact(w, t, i, out);
    }
    if matches!(t.skill(), 113 | 114) {
        ultimate::event(w, t, s, out);
    }
    if t.skill() == 236 {
        meteor::event(w, t, s, out);
    }
    if matches!(t.skill(), 235 | 258) {
        marks::event(w, t, s, out);
    }
    if t.skill() == 86 {
        tempest::event(w, t, s, out);
    }
    if t.skill() == 245 {
        handling::event(w, t, s, out);
    }
    if t.skill() == 73 {
        dance::event(w, t, s, out);
    }
    if t.skill() == 72 {
        dragon::event(w, t, s, out);
    }
    if matches!(t.skill(), 68 | 97 | 98) {
        charge::event(w, t, s, out);
    }
    if matches!(t.skill(), 9 | 67) {
        weapon::event(w, t, s, out);
    }
    if matches!(t.skill(), 105 | 107..=110) {
        flow::event(w, t, s, out);
    }
    if t.skill() == 49
        && s == Signal::Frame(2)
        && t.object.is_none()
        && t.stage.motion == "airAttack"
        && learned(w, 239) > 0
    {
        out.push(
            Spawn::new(25533, 2)
                .path("state_of_limit_backstep_01")
                .from(t.previous)
                .at(80., 0., -t.previous.z)
                .speed(230.)
                .into(),
        );
    }
}
