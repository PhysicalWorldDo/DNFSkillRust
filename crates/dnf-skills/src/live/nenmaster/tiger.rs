//! White Tiger replaces X after the cast finishes. Keep the original cast
//! cooldown and use the fighter's separate combo, running and airborne slots.
use super::*;
use dnf_sim::world::Gait;

fn strike(suffix: &str, slot: u32, rate: f64, pause: f64, life: f64) -> Stage {
    let body = format!("character/fighter/animation/nenmonsterwhitetigerattack{suffix}_body.ani");
    let layer = format!(
        "character/fighter/effect/animation/nenmonsterwhitetiger/nenmonsterwhitetigerattack{suffix}_00.ani"
    );
    let mut fx = Effect::new(layer).rate(rate);
    fx.life = Some(life);
    fx.follow = true;
    Stage::new(body)
        .manual_media()
        .rate(rate)
        .strike(Strike::new(slot, "").pause(pause))
        .on(When::Marker("White Tiger Add Effect"), fx)
}

pub(super) fn attack(w: &World) -> Option<InputAction> {
    // A single preset strike can precede Soaring Light Dragon. This is
    // independent of learning or casting the full White Tiger chain.
    if w.selection().key.id == 90
        && w.active().is_none()
        && !w.has("whiteTiger")
        && w.actor().gait == Gait::Idle
    {
        let mut r = w.selection();
        r.key.id = 0;
        r.level = 0;
        r.variant = 0;
        let first = strike("01", 40, 2.144, 20., 291.).named("tigerCombo");
        let mut p = Plan::new(r, "tigerLead", 2.144, vec![first]);
        p.free = true;
        return Some(InputAction::Play(p));
    }
    // The chase preset starts with a running Tiger X. It does not grant
    // the White Tiger buff or unlock the other Tiger attacks.
    if w.selection().key.id == 84 {
        let mut r = w.selection();
        if w.active().is_some_and(|t| t.stage.name == "tigerDash") {
            return Some(InputAction::Cast(r));
        }
        if w.active().is_none() && w.actor().gait == Gait::Run {
            r.key.id = 0;
            r.level = 0;
            return Some(InputAction::Play(dash(r)));
        }
    }
    let r = w.buffs().get("whiteTiger")?.origin.request;
    let mut plan = if let Some(t) = w.active() {
        if t.skill() != 0 || t.stage.name != "airWalkJump" || t.pose.z <= 0. {
            return None;
        }
        let age = w.now() - t.start - 100.;
        let hit = strike("jump", 46, 2.042, 85., 309.)
            .named("tigerJump")
            .enter(Command::Local("jumpAge", age));
        let fall = Stage::new("character/fighter/animation/jump.ani")
            .rate(1.)
            .manual_media()
            .named("tigerFall")
            .enter(Command::Seek(12));
        let mut p = Plan::new(r, "whiteTigerJump", 2.042, vec![hit, fall]);
        p.interrupt = true;
        p.air = true;
        p
    } else if w.actor().gait == Gait::Run {
        return Some(InputAction::Play(dash(r)));
    } else {
        let combo = [("01", 40, 291.), ("02", 41, 290.), ("03", 42, 205.)]
            .map(|(name, id, ms)| strike(name, id, 2.144, 20., ms).named("tigerCombo"));
        Plan::new(r, "whiteTigerCombo", 2.144, combo.into())
    };
    plan.free = true;
    Some(InputAction::Play(plan))
}

fn dash(r: Request) -> Plan {
    let dash = strike("dash", 45, 2.144, 50., 292.).named("tigerDash");
    let mut p = Plan::new(r, "whiteTigerDash", 2.144, vec![dash]);
    p.free = true;
    p
}

pub(in crate::live) fn prepare_chain(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    if !w
        .active()
        .is_some_and(|t| t.stage.name == "tigerDash" && t.frame >= 7)
    {
        return Err("prerequisite");
    }
    plan.interrupt = true;
    plan.keep_facing = true;
    plan.stages[0].name = "tigerChase".into();
    Ok(())
}

pub(in crate::live) fn event(
    w: &World,
    t: &Track,
    signal: Signal<'_>,
    out: &mut Vec<Command>,
) -> bool {
    match t.stage.name.as_str() {
        "tigerChase" if signal == Signal::Travel => {
            // The observed speed-up in occupied rooms affects the animation,
            // while the dash retains its original 120 ms braking interval.
            let ms = w.now() - t.start;
            let run = ms.min(120.);
            let dx = (1200. * 2.144 * run / 1000. * (1. - run / 240.)).round();
            out.push(Command::Position([
                t.from.x + dx * f64::from(t.from.dir),
                t.from.y,
                0.,
            ]));
            if !w.targets().is_empty() && ms > 25. {
                out.push(Command::ClockAt(25. + (ms - 25.) * 2.803 / 2.144));
            }
        }
        "tigerCombo" => match signal {
            Signal::Button("X") if t.index < 2 && t.frame >= 5 => {
                out.extend([Command::Local("chainTiger", 1.), Command::Next]);
            }
            Signal::Exit if t.value("chainTiger") == 0. => out.push(Command::StopAfter),
            Signal::Enter => out.push(Command::Local("chainTiger", 0.)),
            _ => {}
        },
        "tigerDash" => {
            if signal == Signal::Travel {
                let ms = (t.elapsed - t.frame_start(2)).clamp(0., 200.);
                let dx = (600. * t.rate * ms / 1000. * (1. - ms / 400.)).round();
                out.push(Command::Position([
                    t.from.x + dx * f64::from(t.from.dir),
                    t.from.y,
                    0.,
                ]));
            }
        }
        "tigerJump" | "tigerFall" => {
            if t.index == 0 && signal == Signal::Exit {
                out.push(Command::Local("jumpAge", t.value("jumpAge") + t.elapsed));
            }
            if signal == Signal::Travel && t.frame < 13 {
                let ms = if t.index == 0 {
                    t.elapsed
                } else {
                    w.now() - t.start
                };
                let sec = (t.value("jumpAge") + ms) / 1000.;
                let z = ((735. - 825. * sec) * sec).round().max(0.);
                out.push(Command::Position([t.from.x, t.from.y, z]));
                if z == 0. {
                    if t.index == 0 {
                        out.push(Command::Next);
                    } else {
                        out.push(Command::Seek(13));
                    }
                }
            } else if signal == Signal::Enter && t.index == 1 && t.pose.z == 0. {
                out.push(Command::Seek(13));
            }
        }
        _ => return false,
    }
    true
}
