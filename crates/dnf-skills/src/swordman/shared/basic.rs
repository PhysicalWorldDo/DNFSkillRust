//! Ordinary attacks use the current stance, regardless of the highlighted skill.
use crate::profile::*;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

pub(crate) fn plan(w: &World) -> InputAction {
    let mut req = w.selection();
    req.key.id = 174;
    let k = req.key;
    if w.actor().gait == dnf_sim::world::Gait::Run && w.active().is_none() {
        let key = if (k.job, k.branch) == (0, 1) && w.actor().weapon == "light" {
            "dash_attack"
        } else {
            "attack"
        };
        let mut stage = Stage::new("dashAttack").hit("dashInfo", key).dx(80.);
        if let Some(cue) = w.library().cue(k, "dashSound", 0) {
            stage = stage.enter(Command::Voice(cue.into()));
        }
        let mut dash = Plan::new(req, "dashAttack", rate(w, k), vec![stage.whole()]);
        dash.free = true;
        dash.weapon_pause = weapon_pause(&w.actor().weapon);
        return InputAction::Play(dash);
    }
    let stance = match k.branch {
        2 if w.has("keiga") => Some((18, 121, 77, 4)),
        3 if w.has("frenzy") => Some((76, 58, 47, if learned(w, 10) > 0 { 2 } else { 4 })),
        4 if w.timer("waveEye").is_some() => Some((88, 91, 61, 3)),
        5 if learned(w, 281) > 0 => Some((281, 202, 119, 4)),
        _ => None,
    };
    let i = w.combo() % stance.map_or(3, |(_, _, _, n)| n);
    let mut stage = if let Some((skill, first, slot, _)) = stance {
        let source = k.profession().skill(skill);
        let Some(m) = w.library().motion(source, &(first + i).to_string(), 1.) else {
            return InputAction::Refuse("missingMotion");
        };
        let Some(a) = w.library().table(source, &(slot + i).to_string()) else {
            return InputAction::Refuse("missingTable");
        };
        let key = format!("{}attack{}", if skill == 88 { "" } else { "basic" }, i + 1);
        Stage::new(m.clock.path)
            .hit(a.path, key)
            .enter(Command::Local("stance", skill as f64))
    } else {
        Stage::new(format!("attack{}", i + 1)).hit(format!("attackInfo{}", i + 1), "attack")
    };
    if let Some((76, ..)) = stance {
        stage = crate::swordman::berserker::buffs::frenzy_swing(stage, i + 1);
    }
    if let Some(hit) = stage.strike.as_mut() {
        if w.library()
            .table(k, &hit.slot)
            .is_none_or(|t| t.sound.is_none())
        {
            hit.sound = w.weapon_cue(k, 2 + i % 2).map(str::to_owned);
        }
    }
    if let Some(m) = w.library().motion(k, &stage.motion, 1.)
        && let Some(frame) = m
            .clock
            .frames
            .iter()
            .position(|f| !f.attack_boxes.is_empty())
    {
        stage = stage.frame(frame as i32, Command::Swung);
        for cue in [w.weapon_cue(k, i % 2), w.library().cue(k, "attackSound", 0)]
            .into_iter()
            .flatten()
        {
            stage = stage.frame(frame as i32, Command::Voice(cue.to_owned()));
        }
    }
    if w.timer("waveEye").is_some() {
        let family = if learned(w, 230) > 0 { "light/" } else { "" };
        stage = stage.frame(
            0,
            Effect::new(format!(
                "character/swordman/effect/animation/waveeye/{family}attack{}.ani",
                i + 1
            )),
        );
    }
    let mut plan = Plan::new(req, "basic", rate(w, k), vec![stage.whole()]);
    plan.basic = true;
    plan.free = true;
    plan.weapon_pause = weapon_pause(&w.actor().weapon);
    InputAction::Play(plan)
}

pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    match s {
        Signal::Frame(f)
            if t.object.is_none()
                && t.value("emitted") == 0.
                && t.motion
                    .clock
                    .frames
                    .get(f as usize)
                    .is_some_and(|f| !f.attack_boxes.is_empty()) =>
        {
            ops.push(Command::Local("emitted", 1.));
            let i = w.combo() % 3;
            if w.timer("waveEye").is_some() && i == 2 {
                ops.push(crate::swordman::asura::eye::weapon(w, 4).into());
            } else if w.has("brand") {
                let obj = if learned(w, 230) > 0 { 38016 } else { 21069 };
                ops.push(
                    Spawn::new(obj, format!("basicattack{}", i + 1))
                        .x(65.)
                        .speed(410.)
                        .radius(75.)
                        .motion(i)
                        .into(),
                );
            }
            if w.has("kalla") && !w.flag("flameDisabled") {
                ops.push(
                    Spawn::new(20045, "attack")
                        .x(35.)
                        .speed(520.)
                        .radius(70.)
                        .into(),
                );
            }
        }
        Signal::Contact(i)
            if t.object == Some(20045) && !w.targets()[i].statuses.contains_key("darkFlame") =>
        {
            ops.push(Command::Status(i, "darkFlame", 5000.));
            ops.push(
                Spawn::new(20047, "flame")
                    .lock(i)
                    .delay(1000.)
                    .pulses(5, 1000.)
                    .into(),
            );
        }
        _ => {}
    }
}
