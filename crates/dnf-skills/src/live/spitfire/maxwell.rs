//! Maxwell attaches only to a hit receiver. VP2 instead loads ten
//! charges, consumed by the first projectile contact of each musket pair.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/maxwell";
const FIELD: u32 = 109083374;
const BUFF: &str = "maxwellRounds";

pub(super) fn load(p: &mut Plan) -> Result<(), &'static str> {
    let [_, shoot] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    shoot.cues.extend([
        (When::Exit, Command::Set("maxwellLeft", 10.)),
        (When::Exit, Command::Set("maxwellPair", 0.)),
        (When::Exit, Command::Buff(BUFF, 30000.)),
    ]);
    Ok(())
}

pub(super) fn field(t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if signal != Signal::Update {
        return;
    }
    if t.origin.entity == 0 {
        // Resolve the target on the settling frame, after the actor's
        // attack window. Whiffs have no field, even in the empty room.
        out.retain_mut(|op| {
            if let Command::Spawn(mark) = op
                && mark.id == FIELD
            {
                let Some(host) = t.last_target else {
                    return false;
                };
                mark.anchor = Some(host);
            }
            true
        });
    } else if t.object == Some(FIELD) {
        let duration = if t.variant() == 1 { 6200. } else { 8200. };
        let elapsed = t.active_ms - 423.;
        if elapsed < 0. {
            return;
        }
        if t.stage.motion.ends_with("monsterstartbottom_00.ani") {
            out.extend([
                Command::ObjectMotion(format!("{DIR}/monsterloopbottom_00.ani"), 1.),
                Command::Limit(duration),
            ]);
        } else if elapsed >= duration {
            out.push(Command::Finish);
        } else {
            if t.elapsed >= t.motion.clock.duration_ms {
                out.push(Command::LoopClip);
            }
            if elapsed >= duration - 200. {
                // VP1 drops its enlargement when the final 200 ms begin.
                out.push(Command::Scale((duration - elapsed) / 200.));
            }
        }
    }
}

pub(super) fn trigger(w: &World, t: &Track, target: usize, out: &mut Vec<Command>) {
    let Some(buff) = w.buffs().get(BUFF) else {
        return;
    };
    if w.var("maxwellLeft") <= 0. || w.var("maxwellPair") == t.origin.cast as f64 {
        return;
    }
    let mut p = w.targets()[target].pose;
    p.x += 3.;
    p.y += 1.;
    p.z += 111.;
    let mut fx = Effect::new(format!("{DIR}/maxwellcpbomb01_01.ani")).rate(1.);
    fx.life = Some(845.);
    let mut extra = Spawn::new(30582, "")
        .hide()
        .life(9.)
        .strike(Strike::new(-1, "").pause(0.))
        .lock(target);
    extra.request = Some(buff.origin.request);
    out.extend([
        Command::Set("maxwellPair", t.origin.cast as f64),
        Command::Add("maxwellLeft", -1.),
        Command::EffectAt(p, fx),
        Command::Schedule(w.now() + 4., vec![extra.into()]),
    ]);
    if w.var("maxwellLeft") == 1. {
        out.push(Command::RemoveBuff(BUFF));
    }
}
