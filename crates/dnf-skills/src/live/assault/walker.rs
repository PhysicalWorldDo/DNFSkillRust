//! AT-SO Walker. Reusing the shortcut switches the existing walker
//! between autonomous and pilot modes without paying for a new unit.
use super::*;
mod auto;
mod detonate;
mod mounted;
mod ride;
const DIR: &str = "passiveobject/character/gunner/animation/at_sowalker";
const ACTOR: &str = "character/gunner/animation/atsowalker";
const WALKER: u32 = 490018020;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let id = p.request.key.id;
    if id == 379 {
        let state = if w.var("walkerStopped") == 0. { 1. } else { 0. };
        p.stages[0]
            .cues
            .push((When::Enter, Command::Set("walkerStopped", state)));
        return Ok(());
    }
    if id != 378 {
        if w.has("walkerRide") {
            return mounted::prepare(w, p);
        }
        if w.has("walkerDetonation") && matches!(id, 362 | 367 | 368 | 370 | 372) {
            p.cost.cooldown *= 0.7;
        }
        return Ok(());
    }
    let vp = p.request.variant;
    if let Some(o) = w.objects().iter().find(|o| o.track.object == Some(WALKER)) {
        let t = &o.track;
        if t.variant() != vp || t.active_ms < 690. || vp == 0 && t.active_ms >= 30000. {
            return Err("walkerUnavailable");
        }
        p.free = true;
        p.cost = Cost::default();
        let mut stage = if w.has("walkerRide") {
            Stage::new(format!("{ACTOR}off_body.ani"))
                .rate(1.84)
                .ms(266.)
                .on(When::Enter, Command::RemoveBuff("walkerRide"))
                .on(When::Enter, Command::Buff("invincible", 266.))
        } else {
            let rides = w.var("walkerRides");
            let limit = if vp == 1 {
                4. + (t.active_ms / 10000.).floor()
            } else {
                1.
            };
            if rides >= limit {
                return Err("mountLimit");
            }
            let mut stage = Stage::new(format!("{ACTOR}onbody_body.ani"))
                .rate(1.84)
                .ms(319.)
                .on(When::Exit, Command::Buff("walkerRide", -1.))
                .on(When::Exit, Command::Add("walkerRides", 1.));
            for (name, y) in [("front", 1.), ("back", -1.)] {
                let fx = Effect::new(format!(
                    "character/gunner/effect/animation/at_sowalker/atsowalkeron{name}_00.ani"
                ))
                .at(0., y, 0.)
                .rate(1.84);
                stage.cues.push((When::Enter, Command::Effect(fx)));
            }
            stage.cues.push((
                When::Time(10.),
                Command::Effect(Effect::new(format!("{DIR}/atsowalkeronsmoke_04.ani"))),
            ));
            if vp == 1 {
                let mut drag = Spawn::new(490018931, "")
                    .path(format!("{DIR}/talisman/atsowalkertalismandragdummy.ani"))
                    .at(-27., 0., 0.)
                    .life(1e9);
                drag.follow = true;
                stage.cues.push((When::Exit, drag.into()));
            }
            stage
        };
        stage.name = if w.has("walkerRide") {
            "walkerOff"
        } else {
            "walkerOn"
        }
        .into();
        stage.invincible = true;
        p.stages = vec![stage];
        return Ok(());
    }
    if vp == 2 {
        return detonate::prepare(w, p);
    }
    p.interrupt |= w
        .active()
        .is_some_and(|t| t.skill() == 0 && t.stage.motion.ends_with("/attack1.ani"));
    p.stages[0].cues.extend([
        (When::Enter, Command::Set("walkerVP", f64::from(vp))),
        (When::Enter, Command::Set("walkerRides", 0.)),
        (When::Enter, Command::Set("walkerStopped", 0.)),
    ]);
    Ok(())
}

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    if w.has("walkerRide") {
        ride::input(w, key)
    } else {
        None
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 378 && t.variant() == 2 {
        detonate::event(w, t, signal, out);
        return;
    }
    if t.skill() == 378 {
        if t.object == Some(WALKER) && signal == Signal::Update {
            auto::update(w, t, out);
        }
        if t.object == Some(490018931) && signal == Signal::Update && !w.has("walkerRide") {
            out.push(Command::Finish);
        }
        if t.object == Some(490018450) && t.elapsed >= 78. && matches!(signal, Signal::Contact(_)) {
            let mut fx = Effect::new(format!("{DIR}/atsowalkernormalattackhiteffect_00.ani"))
                .at(-22., 0., -9.);
            fx.life = Some(342.);
            out.push(Command::EffectAt(t.pose, fx));
        }
    }
    if t.stage.name == "walkerJump" {
        ride::jump(w, t, signal, out);
    }
}
