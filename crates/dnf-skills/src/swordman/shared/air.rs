//! Jump.ani has two long waiting frames. Animation time can jump across
//! them, so flight time is independent of the current cel.
use crate::{common::group::select, profile::*};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

// Two independent 7142 captures enter flight about 100 ms after C,
// reach z=144 near 550 ms and touch down near 1000 ms.
const TAKEOFF: f64 = 97.5;
const FLIGHT: f64 = 900.;
const APEX: f64 = TAKEOFF + FLIGHT / 2.;
const JUMP_MS: f64 = TAKEOFF + FLIGHT;
const DESCENT: usize = 8;
const FALL: usize = 14;
const LAND: usize = 15;
const BACK_MS: f64 = 408.;

fn height(peak: f64, ms: f64) -> f64 {
    let u = ((ms - TAKEOFF) / FLIGHT).clamp(0., 1.);
    4. * peak * u * (1. - u)
}

pub(crate) fn jump(w: &World) -> Stage {
    let peak = if w.has("leap") { 236. } else { 144. };
    Stage::new("jump")
        .named("跳跃")
        .rate(1.)
        .enter(Command::Local("jumpPeak", peak))
        .enter(Command::Local("jumpDx", 175. * f64::from(w.x_axis())))
        .enter(Command::Voice("SM_JUMP".into()))
}

pub(crate) fn backstep() -> Stage {
    let mut step = Stage::new("jump")
        .rate(1.)
        .enter(Command::Voice("SM_BACKSTEP".into()));
    step.start_frame = FALL;
    step
}

fn retreat(t: &Track, out: &mut Vec<Command>) {
    if t.frame == LAND as i32 {
        out.push(Command::Next);
        return;
    }
    // 7142 sets horizontal speed to 286 before the role's movement bonus.
    // Measured travel over the same 408 ms is 153/175/190/153/167 units.
    let distance = match t.request().key.branch {
        2 => 175.,
        3 => 190.,
        5 => 167.,
        _ => 153.,
    };
    let ms = t.elapsed - t.frame_start(FALL);
    let u = (ms / BACK_MS).clamp(0., 1.);
    out.push(Command::Position([
        t.from.x - f64::from(t.from.dir) * (distance * u).round(),
        t.from.y,
        (4. * 31. * u * (1. - u)).round(),
    ]));
    if t.skill() == 49 && ms >= 125. {
        out.push(Command::Next);
    } else if u >= 1. {
        out.push(Command::Seek(LAND));
    }
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let grounded = w.actor().pose.z <= 0.;
    if grounded && r.variant == 0 {
        return Err("midairOnly");
    }
    let mut stages = Vec::new();
    let prep = if r.key.id == 16 { 270. } else { 220. };
    if grounded {
        stages.push(jump(w).ms(prep));
    }
    if r.key.id == 16 {
        let z = if grounded {
            height(if w.has("leap") { 236. } else { 144. }, prep)
        } else {
            w.actor().pose.z
        };
        fork(w, r, z, &mut stages)?;
    } else {
        combo(w, r, &mut stages);
    }
    Ok(stages)
}

// Action 33 holds the last cel even before the dive. The 7142 samples
// cover z=179 to the ground in ~125 ms and travel 96 units during it.
const STAB: usize = 5;
const HOVER_MS: f64 = 200.;
const DROP_PER_MS: f64 = 179. / 125.;

fn fork(w: &World, r: Request, z: f64, stages: &mut Vec<Stage>) -> Result<(), &'static str> {
    let skill = record(r.key);
    let clip = w
        .library()
        .motion(r.key, "433", 1.)
        .ok_or("missingMotion")?;
    let dive_at = clip.frame_start(STAB) + HOVER_MS;
    let mut stab = Stage::new(433)
        .rate(1.)
        .ms(dive_at + z / DROP_PER_MS)
        .at(
            dive_at,
            Effect::new("character/swordman/effect/animation/jumpattackhold.ani")
                .attach()
                .depth(1),
        )
        .hit(9, 1)
        .manual_voice()
        .enter(Command::Voice("R_SM_JUMP_ATK".into()));
    stab.start_frame = STAB;
    if z >= field(skill, 0) {
        let scale = row(skill, r.level, 2) / 100.;
        // The ring's own cel sequence ends before its two attached layers.
        let wave = Spawn::new(20016, 2)
            .scale(scale)
            .life(540.)
            .on(
                When::Enter,
                Effect::new("ashenforksubdust")
                    .attach()
                    .scale(scale)
                    .depth(1),
            )
            .on(
                When::Enter,
                Effect::new("ashenforksubflash")
                    .attach()
                    .scale(scale)
                    .depth(2),
            );
        stab = stab.exit(wave);
    }
    stages.push(stab);
    stages.push(Stage::new("sit").rate(1.).ms(150.).manual_media());
    Ok(())
}

// Action 7 is the ordinary jump attack. Only a fresh press back in
// action 6 can start action 171. All three use the same flight clock.
fn recovery(t: &Track) -> bool {
    t.skill() == 17 && t.stage.motion == "jump" && t.index > 0
}

pub(crate) fn configure(w: &World, plan: &mut Plan) {
    // First X is a basic attack. Admit and pay for the chain on the first
    // follow-up. Later taps use the same chain until landing.
    let previous = w.active().filter(|t| recovery(t));
    plan.interrupt = previous.is_some();
    if previous.is_none_or(|t| t.value("chain") > 0.) {
        plan.free = true;
        plan.cost = Cost::default();
    }
}

pub(crate) fn attack(w: &World) -> Option<InputAction> {
    let active = w.active()?;
    if active.skill() == 17 && !recovery(active) {
        return Some(InputAction::Ignore);
    }
    if active.stage.motion != "jump" || !matches!(active.skill(), 0 | 17) {
        return None;
    }
    if active.pose.z <= 0. {
        return Some(InputAction::Ignore);
    }
    let request = if active.skill() == 17 {
        active.request()
    } else if w.selection().key.id == 17 {
        w.selection()
    } else {
        crate::registry::linked(w, 17, Some(0))?
    };
    Some(InputAction::Cast(request))
}

fn combo(w: &World, r: Request, stages: &mut Vec<Stage>) {
    let follow = w.active().is_some_and(recovery);
    let branch = r.key.branch;
    let keiga = branch == 2 && w.has("keiga");
    let spirit = branch == 5 && learned(w, 281) > 0;
    let (motion, slot) = if keiga {
        (
            "character/swordman/animation/newghoststepjumpattackbody.ani",
            "character/swordman/attackinfo/ghoststepairattack.atk",
        )
    } else if spirit {
        (
            "207",
            "character/swordman/attackinfo/bladespiritjumpattack.atk",
        )
    } else {
        ("airAttack", "airInfo")
    };
    let attack = if !follow {
        "jump_attack"
    } else if branch == 3
        && select(w, record(r.key), r.variant)
            .is_some_and(|g| g["weights"].get("attack2").is_some())
    {
        "attack2"
    } else {
        "attack1"
    };
    let mut slash = Stage::new(motion).hit(slot, attack);
    if follow {
        slash = slash.enter(Command::Local("chain", 1.));
    } else {
        // The first swing has its own rate even with the same weapon.
        let base = profile(r.key.profession()).unwrap();
        let first = [152.1, 139.4, 173.3, 139.3, 152.1][branch as usize - 1];
        slash = slash.rate((rate(w, r.key) + (first - base.speed) / 100.).max(0.1));
    }
    if spirit || (follow && !keiga) {
        slash = slash.frame(2, Effect::new(
            "character/swordman/effect/animation/jumpattackmulti/jumpchainattacknormal_upper_effect.ani"
        ).attach().depth(2));
    }
    if let Some(jump) = w.active().filter(|a| a.skill() == 0 || recovery(a)) {
        for name in ["jumpPeak", "jumpDx", "flightMs", "dropHeight"] {
            slash = slash.enter(Command::Local(name, jump.value(name)));
        }
    } else if stages.is_empty() {
        slash = slash.enter(Command::Local("dropHeight", w.actor().pose.z));
    }
    stages.push(slash);
    let mut fall = Stage::new("jump").rate(1.);
    fall.start_frame = DESCENT - 1;
    stages.push(fall);
}

fn combo_event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    let falling = recovery(t);
    match signal {
        Signal::Contact(i)
            if t.request().key.branch == 1
                && w.actor().weapon == "light"
                && t.strike().is_some_and(|s| s.key == "jump_attack")
                && learned(w, 49) > 0
                && w.var("jumpRingTarget") != (i + 1) as f64 =>
        {
            // 7142: action 7 submits Cutter's ring at the victim. It has
            // no separate hit, and action 171 never submits it again.
            if let Some(cutter) = crate::registry::linked(w, 49, None) {
                out.push(
                    Spawn::new(20059, "")
                        .source(cutter)
                        .from(w.targets()[i].pose)
                        .into(),
                );
                // Even 6.5 s later the same bag had no second ring. Keep
                // only the last registered target, without imposing a CD.
                out.push(Command::Set("jumpRingTarget", (i + 1) as f64));
            }
        }
        Signal::Enter if falling => {
            if t.pose.z <= 0. {
                out.push(Command::Seek(LAND));
            } else if t.value("jumpPeak") <= 0. || t.value("flightMs") >= APEX {
                out.push(Command::Seek(FALL));
            }
        }
        Signal::Travel if !falling || t.frame != LAND as i32 => {
            let ms = t.value("flightMs") + w.dt();
            let peak = t.value("jumpPeak");
            let z = if peak > 0. {
                height(peak, ms)
            } else {
                (t.value("dropHeight") - 750. * (ms / 1000.).powi(2)).max(0.)
            };
            out.push(Command::Local("flightMs", ms));
            out.push(Command::Position([
                t.pose.x + t.value("jumpDx") * w.dt() / FLIGHT,
                t.pose.y,
                z,
            ]));
            if z <= 0. {
                out.push(if falling {
                    Command::Seek(LAND)
                } else {
                    Command::Next
                });
            } else if falling && ms >= APEX && t.frame < DESCENT as i32 {
                out.push(Command::Seek(DESCENT));
            }
        }
        _ => {}
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.index == 0 && t.stage.motion == "jump" && matches!(t.skill(), 0 | 16 | 17) {
        if signal == Signal::Travel && t.frame != LAND as i32 {
            let ms = (w.now() - t.start).min(t.stage.duration.unwrap_or(JUMP_MS));
            out.push(Command::Local("flightMs", ms));
            out.push(Command::Position([
                t.from.x + t.value("jumpDx") * (ms - TAKEOFF).max(0.) / FLIGHT,
                t.from.y,
                height(t.value("jumpPeak"), ms),
            ]));
            if ms >= JUMP_MS {
                out.push(Command::Seek(LAND));
            } else if ms >= APEX && t.frame < DESCENT as i32 {
                out.push(Command::Seek(DESCENT));
            }
        }
        return;
    }
    match (t.skill(), signal) {
        (169 | 49, Signal::Travel) if t.stage.motion == "jump" => retreat(t, out),
        (16, Signal::Travel) if t.stage.motion == "433" => {
            let ms = (t.elapsed - t.frame_start(STAB) - HOVER_MS).max(0.);
            let drop = (ms * DROP_PER_MS).min(t.from.z);
            out.push(Command::Position([
                t.from.x + f64::from(t.from.dir) * (drop * 96. / 179.).round(),
                t.from.y,
                (t.from.z - drop).round(),
            ]));
        }
        (17, _) => combo_event(w, t, signal, out),
        _ => {}
    }
}
