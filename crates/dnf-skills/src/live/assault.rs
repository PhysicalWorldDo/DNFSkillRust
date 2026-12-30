//! Assault uses his own gunner actions even on shared source bindings.
use super::*;
use dnf_sim::rule::InputAction;
mod arc;
use arc::charge;
mod dynamite;
mod raytheon;
mod scorch;
mod sonic;
pub(crate) mod walker;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if p.request.key.id == 400 {
        return arc::prepare(w, p);
    }
    if matches!(p.request.key.id, 378 | 379) || w.has("walkerRide") {
        return walker::prepare(w, p);
    }
    if p.request.key.id == 376 {
        fortress(p)?;
    }
    if p.request.key.id == 383 {
        return sonic::prepare(w, p);
    }
    if p.request.key.id == 375 && p.request.variant == 1 {
        dynamite::seek(w, p);
    }
    if p.request.key.id == 381 {
        // Equalis first pushes nearby targets. Only the subsequent barrage settles damage.
        for (_, op) in &mut p.stages[0].cues {
            if let Command::Spawn(unit) = op
                && unit.id == 109081446
            {
                for (_, cue) in &mut unit.stage.cues {
                    if let Command::Install(hit) = cue {
                        hit.contact_only = true;
                    }
                }
            }
        }
    }
    if p.request.key.id == 384 {
        // The trial binds Last Resort to Death Field, leaving Equalis independent.
        if w.cooldown(374) > 0. {
            return Err("cooldown");
        }
        let key = p.request.key.profession().skill(374);
        let field = six_profession_catalog().find(key).ok_or("unknown")?;
        let ms = lerp_pair(&field.cooldown, field.level, field.maximum).ok_or("invalidRule")?;
        p.stages[0]
            .cues
            .push((When::Enter, Command::Cooldown(374, ms as f64)));
    }
    if matches!(p.request.key.id, 374 | 380 | 381 | 384) {
        if p.request.key.id == 380 {
            p.stages[0].armor = true;
        }
        p.interrupt |= w
            .active()
            .is_some_and(|t| t.skill() == 0 && t.stage.motion.ends_with("/attack1.ani"));
    }
    if p.request.key.id == 371 {
        scorch::prepare(w, p)?;
    }
    if p.request.key.id == 370 && p.request.variant == 1 {
        p.cost.cooldown = 30000.;
    }
    if p.request.key.id == 369 {
        breach(w, p)?;
    }
    if p.request.key.id == 365 {
        let [_, activate] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // All three level columns are read together early in ActivationStart.
        activate
            .cues
            .push((When::Time(33.), Command::Buff("heartDrive", -1.)));
    }
    if p.request.key.id == 358 {
        let [_, end] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Frame zero already supplies the first pair of end layers.
        // Keep the second pair created by the controller at +8 ms.
        end.cues.retain(|(when, op)| {
            !matches!((when,op),
            (When::Time(at), Command::Effect(fx)) if *at<1. && fx.name.contains("/suppressend_"))
        });
    }
    if p.request.key.id == 363 {
        p.interrupt |= recovering(w);
        let [_, attack] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        attack.duration = Some(292.);
        for (_, op) in &mut attack.cues {
            if let Command::Install(hit) = op {
                hit.pause = Some(50.);
                hit.close -= 50.;
            }
        }
    }
    if matches!(p.request.key.id, 342 | 362 | 367) {
        let [cast, shot, ..] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // The observed opening clocks include the first contact's hit stop.
        cast.duration = Some(match p.request.key.id {
            342 => 85.,
            362 => 129.,
            _ => 137.,
        });
        if p.request.key.id == 367 {
            p.interrupt |= recovering(w);
        }
        if matches!(p.request.key.id, 362 | 367) {
            for (when, op) in &mut cast.cues {
                if let (When::Time(at), Command::Effect(_)) = (when, op) {
                    *at -= 10.;
                }
            }
        }
        if p.request.key.id == 362 {
            for (_, op) in &mut shot.cues {
                if let Command::Spawn(unit) = op
                    && unit.id == 109080071
                {
                    // The stationary bag's recorded path ends at the muzzle.
                    // Recompute the flight for the current room and facing.
                    **unit = Spawn::new(109080071, "")
                        .path("passiveobject/character/gunner/animation/burstbomb/shot.ani")
                        .at(117., 0., 104.)
                        .rate(1.84)
                        .life(1250.);
                }
            }
        }
        for (_, op) in &mut cast.cues {
            if let Command::Install(hit) = op {
                hit.pause = Some(10.);
            }
        }
    }
    if p.request.key.id == 372 {
        radar(w, p)?;
    }
    if w.has("walkerDetonation") && p.request.key.id != 379 {
        walker::prepare(w, p)?;
    }
    Ok(())
}

fn breach(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let vp = p.request.variant;
    if vp != 1
        && !w
            .targets()
            .iter()
            .any(|q| q.last_contact.is_some_and(|(at, _)| w.now() - at <= 5000.))
    {
        return Err("needsHit");
    }
    let pose = w.actor().pose;
    let range = if vp == 1 { 1.2 } else { 1. };
    // Practice targets have no monster grade. Prefer the stronger target,
    // breaking ties by proximity on either side of the caster.
    let (i, q) = w
        .targets()
        .iter()
        .enumerate()
        .filter(|(_, q)| {
            q.hp > 0
                && q.mode != "immune"
                && (q.pose.x - pose.x).abs() <= 500. * range
                && (q.pose.y - pose.y).abs() <= 100. * range
        })
        .max_by_key(|(_, q)| {
            (
                q.hp,
                std::cmp::Reverse((q.pose.x - pose.x).hypot(q.pose.y - pose.y) as u32),
            )
        })
        .ok_or("noTarget")?;
    p.interrupt |= recovering(w) || w.active().is_some_and(|t| t.skill() == 0);
    p.keep_facing = true;
    if vp == 2 {
        p.cost.cooldown = 9100.;
    }
    let [start, dash, ..] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    start
        .cues
        .push((When::Enter, Command::Local("breachHost", (i + 1) as f64)));
    for (_, op) in &mut dash.cues {
        if let Command::Effect(fx) = op
            && fx.name.ends_with("startdash02_03.ani")
        {
            fx.offset[0] = 50. - (q.pose.x - pose.x).abs();
            fx.offset[1] = pose.y - q.pose.y - 1.;
        }
    }
    Ok(())
}

fn recovering(w: &World) -> bool {
    w.active().is_some_and(|t| t.skill() == 358 && t.index == 1)
}

pub(crate) fn pistol(w: &World) -> Option<InputAction> {
    let cancel = recovering(w);
    if !cancel
        && ((!w.has("heartDrive")
            && !matches!(w.selection().key.id, 369 | 374 | 378 | 380 | 381 | 384))
            || w.actor().pose.z > 0.)
    {
        return None;
    }
    if !cancel && let Some(active) = w.active() {
        return (active.skill() == 0).then_some(InputAction::Ignore);
    }
    let mut r = w.selection();
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let speed = if w.has("breachSpeed") {
        193.1 / 184.
    } else {
        1.
    };
    let windup = Stage::new("character/gunner/animation/attack1.ani")
        .rate(2.56 * speed)
        .ms(200. / (2.56 * speed))
        .strike(Strike::new(-1, "").pause(70.));
    let mut bullet = Spawn::new(22004, "")
        .path("passiveobject/character/gunner/animation/bulletpistol.ani")
        .at(87., 0., 121.)
        .life(400.)
        .strike(
            Strike::new(-1, "")
                .pause(0.)
                .area([-8., -16., -36., 25., 32., 40.])
                .then(Command::Finish),
        );
    bullet.velocity = [800., 0., 55.];
    let mut shot = Stage::new("character/gunner/animation/attack1shootup.ani")
        .rate(1.)
        .ms(258.)
        .on(When::Time(32.), bullet);
    shot.first_delay = Some(32.);
    let mut p = Plan::new(r, "assaultPistol", 1., vec![windup, shot]);
    p.interrupt = cancel;
    p.free = true;
    p.weapon_pause = 0.;
    Some(InputAction::Play(p))
}

// Aimed Shot's demo is the ten-shot Radar Sweep route. Each accepted
// primary hit requests one new object against the same receiver.
pub(super) fn radar(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if p.request.key.id != 372 || p.stages.len() != 4 {
        return Err("invalidRule");
    }
    let wide = p.request.variant == 1;
    if wide {
        for stage in &mut p.stages {
            stage.invincible = true;
        }
    }
    let pose = w.actor().pose;
    let dir = if w.x_axis() != 0 {
        w.x_axis()
    } else {
        pose.dir
    };
    let target = w
        .targets()
        .iter()
        .enumerate()
        .filter_map(|(i, q)| {
            let x = (q.pose.x - pose.x) * f64::from(dir);
            let y = (q.pose.y - pose.y).abs();
            let range = if wide { -2240.0..=2240. } else { 0.0..=800. };
            let z = (q.pose.z - pose.z).abs();
            (q.hp > 0
                && q.mode != "immune"
                && range.contains(&x)
                && y <= if wide { 300. } else { 150. }
                && z <= if wide { 450. } else { 150. })
            .then_some((i, x.hypot(y)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((i, _)) = target else {
        p.stages.remove(2);
        p.stages[2]
            .cues
            .push((When::Enter, Command::Cooldown(372, 5000.)));
        return Ok(());
    };
    for (_, op) in &mut p.stages[2].cues {
        if let Command::Spawn(unit) = op
            && unit.id == 30582
        {
            let mut hit = Strike::new(-1, "").pause(0.);
            hit.direct = Some(i);
            unit.stage.strike = Some(hit);
            if p.request.variant == 2 {
                unit.stage
                    .cues
                    .push((When::Enter, Command::Local("aimedShot", 1.)));
            }
        }
    }
    Ok(())
}

fn burst_bomb(w: &World, t: &Track, out: &mut Vec<Command>) {
    const DIR: &str = "passiveobject/character/gunner/animation/burstbomb";
    let mut p = t.from;
    if t.value("burst") != 0. {
        out.push(Command::Position([t.value("burstX"), p.y, p.z]));
        return;
    }
    let distance = (1.30 * t.elapsed).min(384.);
    let edge = if p.dir < 0 {
        (p.x - 225.).max(0.)
    } else {
        (1371. - p.x).max(0.)
    };
    p.x += f64::from(p.dir) * distance.min(edge);
    out.push(Command::Position([p.x, p.y, p.z]));
    // A touch initiates the explosion. Only the blast settles damage.
    let shell = bounds(
        [-46., -25., -96., 59., 50., 100.],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    if distance < edge
        && distance < 384.
        && !w.targets().iter().any(|q| {
            let pos = q.pose;
            q.hp > 0
                && q.mode != "immune"
                && dnf_sim::control::overlaps(
                    shell,
                    bounds(q.hurt(), VolumeOrigin::new(pos.x, pos.y, pos.z, 1)),
                )
        })
    {
        return;
    }
    if t.elapsed < 8. {
        return;
    }
    let mut flash = Effect::new(format!("{DIR}/boom_00.ani")).rate(1.);
    flash.life = Some(805.);
    let hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/burstbombexplosion.atk",
        "",
    )
    .area([-142., -60., -142., 277., 120., 271.])
    .window(4., 324.)
    .pause(0.);
    out.extend([
        Command::Local("burst", 1.),
        Command::Local("burstX", p.x),
        Command::ObjectMotion(format!("{DIR}/boom_11.ani"), 1.),
        Command::Scale(1.1),
        Command::Limit(840.),
        Command::EffectAt(p, flash),
        Command::Install(hit),
    ]);
}

pub(crate) fn fortress_guard(w: &World, amount: i64, out: &mut Vec<Command>) -> i64 {
    // Evaluate at damage time so walking away or losing one of two
    // overlapping shields cannot leave a stale guard on the caster.
    let p = w.actor().pose;
    let bonus = w
        .objects()
        .iter()
        .filter_map(|o| {
            let t = &o.track;
            if t.object != Some(109079651) || t.skill() != 376 || t.active_ms < 1006. {
                return None;
            }
            let wide = t.variant() == 1;
            let scale = if wide { 1.3 } else { 1. };
            let behind = (t.pose.x - p.x) * f64::from(t.pose.dir);
            // The room has no protection-area volume. Use the shield's
            // footprint and the space immediately behind its face.
            (behind >= 0. && behind <= 240. * scale && (p.y - t.pose.y).abs() <= 60. * scale)
                .then_some(if wide { 20 } else { 0 })
        })
        .max();
    let walker = w.has("walkerRide");
    if walker && !w.has("superArmor") {
        out.push(Command::Buff("superArmor", 1.));
    }
    let Some(percent) = bonus.max(w.has("walkerDetonation").then_some(10)) else {
        return amount;
    };
    if !w.has("superArmor") {
        out.push(Command::Buff("superArmor", 1.));
    }
    // Only the VP1 bonus is specified. Stage reduction is applied by
    // World::incoming after this hook and must not stack with the bonus.
    if percent > 0 && w.active().is_none_or(|t| t.stage.reduction == 0.) {
        amount - amount * percent / 100
    } else {
        amount
    }
}

fn fortress(p: &mut Plan) -> Result<(), &'static str> {
    let vp = p.request.variant;
    if vp == 2 {
        p.cost.cooldown = 25000.;
        p.cost.charges = 2;
    }
    let [_, fire] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let shield = fire
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Spawn(o) if o.id == 109079651 => Some(o),
            _ => None,
        })
        .ok_or("invalidRule")?;
    let end = shield.stage.duration.ok_or("invalidRule")?;
    let scale = if vp == 1 { 1.04 } else { 0.8 };
    let hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/fortressblitzexplosion.atk",
        "",
    )
    .pause(0.)
    .area([-179., -90., -100., 360., 180., 415.])
    .window(3., 203.);
    let blast = Spawn::new(109079652, "")
        .path("passiveobject/character/gunner/animation/fortressblitz/shieldexplosion_front_00.ani")
        .scale(scale)
        .life(1150.)
        .strike(hit);
    let mut dust = Effect::new(
        "character/gunner/effect/animation/fortressblitz/shield/shieldexplosion_bottom_00.ani",
    )
    .rate(1.)
    .depth(2);
    dust.scale = scale;
    dust.life = Some(1090.);
    // Each shield owns the detonation, including when a second charge
    // has been cast or the actor has moved away.
    shield.stage.cues.extend([
        (When::Time(end - 1.), Command::Effect(dust)),
        (When::Time(end - 1.), blast.into()),
    ]);
    Ok(())
}

fn shield(t: &Track, out: &mut Vec<Command>) {
    const DIR: &str = "passiveobject/character/gunner/animation/bodybunker";
    if t.active_ms >= 4000. && !t.stage.motion.ends_with("/lightend_00.ani") {
        out.extend([
            Command::ObjectMotion(format!("{DIR}/lightend_00.ani"), 1.),
            Command::Limit(400.),
        ]);
    } else if t.active_ms >= 197. && t.stage.motion.ends_with("/startshield_00.ani") {
        out.extend([
            Command::Close,
            Command::ObjectMotion(format!("{DIR}/shield_00.ani"), 1.84),
            Command::Limit(4200.),
        ]);
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    walker::event(w, t, signal, out);
    arc::event(w, t, signal, out);
    if t.skill() == 384
        && t.object == Some(109080078)
        && t.value("livePhase") == 0.
        && let Signal::Contact(i) = signal
    {
        // Only the opening EMP holds the targets, up to the landing wave.
        out.push(Command::Status(i, "immobile", 5700.));
        if t.count == 1 {
            charge(w, t, out);
        }
    }
    if t.skill() == 383 {
        return sonic::event(w, t, signal, out);
    }
    if t.skill() == 381
        && t.object == Some(109081446)
        && signal == Signal::Update
        && t.count > 0
        && t.value("pushCharged") == 0.
    {
        out.push(Command::Local("pushCharged", 1.));
        charge(w, t, out);
    }
    if t.skill() == 380 {
        raytheon::event(w, t, signal, out);
    }
    if t.skill() == 375 {
        dynamite::event(w, t, signal, out);
    }
    if t.skill() == 371 && t.origin.entity == 0 && signal == Signal::Travel {
        scorch::travel(t, out);
    }
    if t.skill() == 369
        && t.origin.entity == 0
        && t.index == 0
        && signal == Signal::Travel
        && t.elapsed >= t.limit
        && let Some(i) = (t.value("breachHost") as usize).checked_sub(1)
        && let Some(q) = w.targets().get(i)
    {
        let dir = if q.pose.x < t.from.x { -1 } else { 1 };
        out.extend([
            Command::Position([q.pose.x - 50. * f64::from(dir), q.pose.y + 1., 0.]),
            Command::Face(dir),
        ]);
    }
    if t.skill() == 362 && t.object == Some(109080071) && signal == Signal::Update {
        burst_bomb(w, t, out);
        return;
    }
    if t.skill() == 372
        && t.object == Some(30582)
        && t.value("aimedShot") != 0.
        && let Signal::Contact(i) = signal
    {
        let mut source = t.request();
        source.key.id = 360;
        source.variant = 0;
        source.level = 1;
        let mut hit = Strike::new(-1, "").pause(0.);
        hit.direct = Some(i);
        let child = Spawn::new(30582, "")
            .source(source)
            .hide()
            .life(10.)
            .strike(hit);
        out.push(Command::Schedule(w.now() + 4., vec![child.into()]));
        return;
    }
    if t.skill() == 364 && t.object == Some(109079650) && signal == Signal::Update {
        shield(t, out);
        return;
    }
    let boosted_kick = t.skill() == 370 && t.variant() == 2 && t.object == Some(490019024);
    let field = t.skill() == 374 && t.object == Some(490019801) && t.value("fieldCharged") == 0.;
    if (boosted_kick
        || field
        || matches!(
            (t.skill(), t.object),
            (358, Some(30582))
                | (364, Some(109079650))
                | (369, Some(109080079))
                | (375, Some(109080070))
        ))
        && let Signal::Contact(i) = signal
    {
        // Only the initial shock wave attaches the hold. The four
        // submunitions do not refresh it.
        if boosted_kick {
            out.push(Command::Status(i, "immobile", 1500.));
        }
        if field {
            out.push(Command::Local("fieldCharged", 1.));
        }
        if t.skill() == 369 && t.variant() == 2 {
            out.push(Command::Buff("breachSpeed", 10000.));
        }
        charge(w, t, out);
        return;
    }
    if t.skill() != 358 || t.origin.entity != 0 {
        return;
    }
    if t.index == 0 && signal == Signal::Travel && t.elapsed >= t.limit {
        let p = t.from;
        let x = (p.x + 450. * f64::from(p.dir)).clamp(203., 1371.);
        out.push(Command::Position([x, p.y, p.z]));
    }
    if signal != Signal::Update {
        return;
    }
    if t.index == 1 {
        // The spark and speed lines originate at the takeoff point.
        for op in out {
            if let Command::Effect(fx) = op
                && (fx.name.ends_with("sparkfront_02.ani")
                    || fx.name.ends_with("speedlinebottom_05.ani"))
            {
                fx.offset[0] = -t.value("suppressTravel");
            }
        }
        return;
    }
    let p = t.from;
    let length = if p.dir > 0 { 1371. - p.x } else { p.x - 203. }.clamp(0., 450.);
    if out
        .iter()
        .any(|op| matches!(op,Command::Spawn(o) if o.id==30582))
    {
        // The relay is created only for enemies crossed by this dash.
        out.retain(|op| !matches!(op,Command::Spawn(o) if o.id==30582));
        out.push(Command::Local("suppressTravel", length));
        for (i, q) in w.targets().iter().enumerate() {
            let dx = (q.pose.x - p.x) * f64::from(p.dir);
            if q.hp <= 0
                || q.mode == "immune"
                || !(0.0..=length).contains(&dx)
                || (p.y - q.pose.y).abs() > 50.
            {
                continue;
            }
            let mut hit = Strike::new(57, "").pause(0.);
            hit.direct = Some(i);
            out.push(Spawn::new(30582, "").hide().life(9.).strike(hit).into());
        }
    }
}
