//! Arc Discharge is an input on an existing action, not an actor motion.
use super::*;
pub(super) fn charge(w: &World, t: &Track, out: &mut Vec<Command>) {
    let cast = t.origin.cast as f64;
    if w.var("arcChargedCast") == cast {
        return;
    }
    let amount = match t.skill() {
        358 => 20.,
        364 | 369 | 370 => 30.,
        375 if t.variant() == 2 => 0., // The kick already discharged on this contact.
        375 => 50.,
        383 => 70.,
        374 | 381 | 384 => 100.,
        _ => return,
    };
    let mut fx =
        Effect::new("character/gunner/effect/animation/arcdischarge/arcdischarge_charging_01.ani")
            .at(0., 1., 0.)
            .rate(1.);
    fx.life = Some(489.);
    out.extend([
        Command::Set("arcChargedCast", cast),
        Command::Set(
            "arcEnergy",
            if amount == 0. {
                0.
            } else {
                (w.var("arcEnergy") + amount).min(100.)
            },
        ),
        Command::EffectAt(w.actor().pose, fx),
    ]);
}
pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let host = w.active().ok_or("missingLead")?;
    if host.request().key.profession() != p.request.key.profession()
        || !matches!(
            host.skill(),
            358 | 362 | 363 | 364 | 367 | 369 | 370 | 371 | 372 | 374 | 375 | 380 | 381 | 383 | 384
        )
        || host.skill() == 375 && host.variant() == 2
        || w.has("walkerRide")
    {
        return Err("missingLead");
    }
    if w.var("arcEnergy") < 100. {
        return Err("notCharged");
    }
    let cast = host.origin.cast as f64;
    if w.var("arcQueued") == cast || w.var("arcFired") == cast {
        return Err("busy");
    }
    p.stages.clear();
    p.parallel = true;
    p.autonomous.push(Command::Set("arcQueued", cast));
    Ok(())
}
pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.origin.entity != 0
        || signal != Signal::Update
        || w.var("arcQueued") != t.origin.cast as f64
        || t.marker(t.frame, "ArcDischargeStart").is_none()
    {
        return;
    }
    out.extend([
        Command::Set("arcEnergy", 0.),
        Command::Set("arcQueued", 0.),
        Command::Set("arcFired", t.origin.cast as f64),
    ]);
    dynamite::discharge(w, t, out);
}
