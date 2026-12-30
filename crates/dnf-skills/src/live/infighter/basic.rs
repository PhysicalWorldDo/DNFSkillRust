//! Ordinary attacks are owned by Basic Training (174). Second Upper (289)
//! uses the learned Uppercut (287) damage and never the highlighted shortcut.
mod air;
pub(crate) mod escape;

use super::{Command, Plan, Signal, Stage, Track, World, passive};
use crate::common::damage;
use crate::profile::{learned, record};
use dnf_sim::{
    damage::DamageInput,
    rule::{Cost, InputAction, Request},
    world::Gait,
};

pub(crate) fn resolve(w: &World, r: Request, key: &str) -> Option<DamageInput> {
    if r.variant != 0 {
        return None;
    }
    let base = match (r.key.id, key) {
        (174, "attack1" | "attack2" | "attack3" | "attack4" | "dash_attack" | "jump_attack") => {
            // BasicAttackGrowType5.skl supplies a regional damage row and
            // six weights. Its tool_data column is for the tooltip only.
            let table = &record(r.key).manifest["basicAttack"];
            let base = table["cdnfBase"].as_f64()? as f32;
            let weight = table["weights"][key].as_f64()? as f32;
            base * weight
        }
        (287 | 289, "attack") => {
            if r.key.id == 289 && learned(w, 289) == 0 {
                return None;
            }
            let skill = record(r.key.profession().skill(287));
            let level = learned(w, 287);
            if !(1..=skill.maximum).contains(&level) || (r.key.id == 287 && level != r.level) {
                return None;
            }
            damage::grown(&skill.manifest, level, false)
        }
        _ => return None,
    };
    let trained = base * damage::training(w, key) / 1000.;
    Some(damage::percent(
        trained * passive::modifiers(w).skill_factor as f32,
        false,
    ))
}

const DASH: &str = "dashAttack";
const QUEUED: &str = "infighterSecondUpper";
const PUNCH: &str = "infighterNextPunch";
const UPPER: &str = "enable second upper";

fn request(w: &World, id: u32) -> Request {
    Request {
        key: w.selection().key.profession().skill(id),
        level: learned(w, id),
        variant: 0,
        linked: false,
        finish: false,
    }
}

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    if key == "jump" && w.held("down") {
        return Some(escape::input(w));
    }
    if learned(w, 284) == 0 {
        return None;
    }
    if key == "jump" && w.active().is_none() && w.actor().pose.z == 0. {
        return Some(air::jump(w));
    }
    if key != "X" {
        return None;
    }
    if let Some(t) = w.active() {
        if t.stage.name == air::JUMP && t.pose.z > 0. {
            return Some(air::attack(w, t));
        }
        return None;
    }
    let dash = w.actor().gait == Gait::Run;
    let stage = if dash {
        Stage::new(DASH).hit("dashAttackInfo", "dash_attack")
    } else {
        let n = 1 + w.combo() % 4;
        let slot = format!("attack{n}");
        Stage::new(&slot).hit(format!("attackInfo{n}"), slot)
    };
    let r = request(w, 174);
    // A 400 ms first punch with a 15 ms stop takes 258 ms in K02.
    let rate = 1.65 * w.actor().speed / 100.;
    let final_punch = stage.motion == "attack4";
    let mut plan = Plan::new(r, "infighterBasic", rate, vec![stage]);
    plan.free = true;
    plan.basic = !dash;
    if final_punch {
        // The auto-repeat pulse runs through hitstop. In K03 the final
        // punch occupies 433 ms + 75 ms idle; K04 misses, 383 + 125 ms.
        plan.basic_repeat_ms = 508.;
    }
    Some(InputAction::Play(plan))
}

fn second_upper(w: &World) -> Option<Plan> {
    // Reuse Uppercut's assets, with the frame boxes and 80 ms contact
    // stop supplied by its ANI and ATK. A missed upper has no stop.
    let uppercut = &record(request(w, 287).key).manifest["live"][0]["stages"][0];
    let stage = Stage::new(uppercut["motion"].as_str()?)
        .hit(uppercut["attacks"][0]["slot"].as_str()?, "attack");
    let rate = 1.65 * w.actor().speed / 100.;
    let mut plan = Plan::new(request(w, 289), "infighterSecondUpper", rate, vec![stage]);
    // ATSecondUpper.skl: distinct 2000 ms cooldown, no MP cost.
    plan.cost = Cost {
        cooldown: 2000.,
        charges: 1,
        ..Default::default()
    };
    // FollowUp bypasses the active-skill preparation path. Its own
    // cooldown still receives the ordinary Tension reduction.
    passive::adjust_cost(w, &mut plan);
    Some(plan)
}

pub(super) fn braking(t: &Track, id: u32, first: usize, seconds: f64) -> f64 {
    let data = &record(t.request().key.profession().skill(id)).manifest["const"];
    let v = data[first].as_f64().unwrap_or(0.);
    let a = data[first + 1].as_f64().unwrap_or(0.);
    // Mass Pistol recoils with negative initial speed and positive
    // acceleration. Clamp at zero velocity in either facing direction.
    let u = if v * a < 0. {
        seconds.min(-v / a)
    } else {
        seconds
    };
    (v + a * u * 0.5) * u
}

pub(super) fn position(t: &Track, dx: f64) -> Command {
    Command::Position([t.from.x + f64::from(t.pose.dir) * dx, t.from.y, t.from.z])
}

fn advance(w: &World, t: &Track, out: &mut Vec<Command>) {
    let marker = |name| {
        t.motion
            .markers
            .iter()
            .find(|m| m.tag == name)
            .map(|m| t.frame_start(m.frame as usize))
    };
    let (Some(start), Some(stop)) = (marker("attackMove"), marker("stopAttackMove")) else {
        return;
    };
    let seconds = ((t.elapsed.min(stop) - start) / 1000.).max(0.);
    let dx = if t.stage.motion == DASH {
        // K01/K02: the run continues through frames 0 and 1. The
        // Will of Fist impulse and braking share the movement scale.
        let walk = passive::walk_speed(w);
        let run = 2. * walk * t.elapsed.min(start) / 1000.;
        run + braking(t, 284, 11, seconds) * (walk / 143.)
    } else if seconds > 0. && t.value("infighterBasicForward") != 0. {
        // AT Priest [attack x velocity fast] and [attack x accel fast].
        200. * seconds - 150. * seconds * seconds
    } else {
        return;
    };
    out.push(position(t, dx));
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.origin.entity != 0 {
        return;
    }
    if t.skill() == 174
        && let Signal::Frame(frame) = s
    {
        // The marker is authored in the body ANI. PLAY SOUND already
        // supplies the separate punch effect. Leave silent group draws to
        // the sound resolver. The VO association needs a live audio check.
        let state = if w.flag("infighterAggressive") {
            "TENSION_"
        } else {
            ""
        };
        let group = [
            ("InfighterAttack1Sound", "RG", "ATK_01"),
            ("InfighterAttack2Sound", "RG", "ATK_02"),
            ("InfighterAttack3Sound", "RG", "ATK_03"),
            ("InfighterDashAttackSound", "R", "DASH_ATK"),
            ("InfighterJumpAttackSound", "R", "JUMP_ATK"),
        ]
        .into_iter()
        .find(|(name, _, _)| t.marker(frame, name).is_some());
        if let Some((_, prefix, name)) = group {
            out.push(Command::Voice(format!(
                "{prefix}_INFIGHTER_F_VO_{state}{name}"
            )));
        }
    }
    if matches!(t.stage.name.as_str(), air::JUMP | air::ATTACK | air::FALL) {
        air::event(w, t, s, out);
        return;
    }
    if matches!(t.skill(), 169 | 170) {
        escape::event(w, t, s, out);
        return;
    }
    if t.skill() == 289 && s == Signal::Travel {
        out.push(position(t, braking(t, 289, 0, t.elapsed / 1000.)));
    }
    if t.skill() != 174 {
        return;
    }
    if s == Signal::Enter && w.x_axis() == t.pose.dir {
        out.push(Command::Local("infighterBasicForward", 1.));
    }
    if s == Signal::Travel {
        advance(w, t, out);
    }
    if matches!(t.stage.motion.as_str(), "attack1" | "attack2" | "attack3") {
        // Both attack cels must have run before a new punch can replace
        // recovery. Several taps can only queue one continuation.
        match s {
            Signal::Button("X") => out.push(Command::Local(PUNCH, 1.)),
            Signal::Update
                if t.frame >= 3
                    && ((t.value(PUNCH) != 0. && t.elapsed >= t.frame_start(3) + w.dt())
                        || (w.held("X") && w.now() - t.start >= 168.)) =>
            {
                out.push(Command::ChainBasic);
            }
            _ => {}
        }
        return;
    }
    if t.stage.motion != DASH
        || learned(w, 289) == 0
        || learned(w, 287) == 0
        || w.cooldown(289) > 0.
    {
        return;
    }
    if s == Signal::Button("X") {
        out.push(Command::Local(QUEUED, 1.));
    }
    if s == Signal::Update
        && t.value(QUEUED) != 0.
        && t.motion
            .markers
            .iter()
            .any(|m| m.tag == UPPER && m.frame <= t.frame)
        && let Some(next) = second_upper(w)
    {
        out.extend([Command::FollowUp(Box::new(next)), Command::Finish]);
    }
}

pub(super) fn can_cancel(w: &World, next: u32) -> bool {
    let Some(t) = w.active() else {
        return false;
    };
    if t.skill() != 174 || t.pose.z > 0. {
        return false;
    }
    // Every class active lists [attack]. Body Spirit Become One is the
    // only one whose [executable states] omits [dash attack].
    match t.stage.motion.as_str() {
        "attack1" | "attack2" | "attack3" | "attack4" => true,
        DASH => next != 299,
        _ => false,
    }
}
