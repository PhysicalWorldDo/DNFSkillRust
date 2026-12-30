//! A mounted skill pays for its own cast. Its objects and impacts continue
//! independently of the pilot's animation, movement and dismount.
use super::*;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let id = p.request.key.id;
    let vp = p.request.variant;
    let mut payload = match id {
        362 => burst(),
        367 => triple(),
        368 | 370 => {
            if id == 370 && vp == 1 {
                p.cost.cooldown = 30000.;
            }
            impact(w, p)?
        }
        371 if vp == 2 => {
            p.cost.cooldown *= 0.7;
            impact(w, p)?
        }
        372 => scan(w, p)?,
        _ => return Err("mounted"),
    };
    payload.substep_while_idle = true;
    p.stages.clear();
    p.air = w.actor().pose.z > 0.;
    let jumping = w.active().is_some_and(|t| t.stage.name == "walkerJump");
    let gun = w.active().is_some_and(|t| t.stage.name == "walkerGun");
    // The measured casts all retain the VP1 drag dummy and idle body.
    // Keep the jump's own clock alive on either mount when firing in flight.
    if w.var("walkerVP") == 1. || jumping {
        p.parallel = jumping || gun;
        p.autonomous.push(payload.timeline());
        return Ok(());
    }

    // Ordinary mount timing is based on the riding ANI markers. Its generic
    // cooldown reduction has no measured value in this batch.
    p.interrupt = gun;
    let (motion, trigger) = match id {
        367 => ("atriplegunshotbody_body", When::Enter),
        368 => ("aneodymiumfuseebody_body", When::Frame(3)),
        372 => ("adirectfeedback_scanbody", When::Enter),
        _ => ("askillbody_body", When::Enter),
    };
    let body = |name: &str| {
        Stage::new(format!("{ACTOR}{name}.ani"))
            .named("walkerSkill")
            .rate(1.84)
            .travel(Travel::Linear(0.))
            .armor()
    };
    let mut first = body(motion);
    if id == 372 {
        first = first.ms(327.);
        first.invincible = vp == 1;
    }
    let loop_ms = payload.duration.unwrap_or_default() - 327.;
    p.stages.push(first.on(trigger, payload.timeline()));
    if id == 372 && loop_ms > 0. {
        let mut fire = body("adirectfeedback_body").ms(loop_ms);
        fire.invincible = vp == 1;
        p.stages.push(fire);
    }
    Ok(())
}

fn burst() -> Stage {
    // Only the projectile is present. The unmounted stock swing must not
    // award an extra hit. Share its live flight and impact handler.
    let shell = Spawn::new(109080071, "")
        .path("passiveobject/character/gunner/animation/burstbomb/shot.ani")
        .at(110., 0., 125.)
        .life(1250.);
    let fx = Effect::new("character/gunner/effect/animation/burstbomb/burstbombstart_02.ani")
        .at(110., 0., 125.);
    Stage::timer("walkerBurst", 24.).at(4., fx).at(6., shell)
}

fn triple() -> Stage {
    // One object, with receiver resets before frames 8 and 15. The
    // third shot installs a different attack on the same entity.
    let shot = |slot: &str| {
        Strike::new(
            format!("passiveobject/character/gunner/attackinfo/{slot}.atk"),
            "",
        )
        .area([50., -68., -74., 408., 136., 219.])
        .pause(0.)
    };
    let unit = Spawn::new(490018042, "")
        .path(format!(
            "{DIR}/triplegunshot/atsowalkeratriplegunshoteffectb_02.ani"
        ))
        .rate(1.84)
        .life(715.)
        .strike(shot("at_sowalkertriplegunshotnovelparts"))
        .on(When::Time(158.), Command::Clear)
        .on(
            When::Time(309.),
            Command::Install(shot("triplegunshotdummy3_novelparts")),
        );
    Stage::timer("walkerTriple", 24.).at(6., unit)
}

fn impact(w: &World, p: &Plan) -> Result<Stage, &'static str> {
    let r = p.request;
    let s = six_profession_catalog().find(r.key).ok_or("invalidRule")?;
    let cast = rule(s, r.variant)?;
    let phase = cast.stages.get(1).ok_or("invalidRule")?;
    let mut timer = Stage::timer("walkerImpact", 950.);
    let shift = match r.key.id {
        368 => {
            for part in ["bottom", "front"] {
                let layer = Effect::new(format!(
                    "character/gunner/effect/animation/at_sowalker/atsowalkeraneodymiumfusee{part}_00.ani"
                ));
                timer = timer.at(4., layer);
            }
            0.
        }
        370 => {
            timer = timer.at(
                5.,
                Effect::new(format!("{DIR}/mcpice/mcpice_attack_02.ani")),
            );
            // The mounted pair lands 370 px ahead instead of 280.
            90.
        }
        // Only VP2 permits mounting. Its mounted launch was not captured.
        // Use the rider's "create scorch explosion" marker and just the
        // first blast, with no ground leap or descending grenade barrage.
        371 => 580.,
        _ => return Err("invalidRule"),
    };
    let z = -w.actor().pose.z;
    for (i, obj) in phase.objects.iter().enumerate() {
        let mut unit = obj.spawn(w, 1, i, None, false);
        unit.offset[0] += shift;
        unit.offset[2] = z;
        let at = if r.key.id == 371 { 7. } else { obj.layer.at };
        timer = timer.at(at, unit);
    }
    for layer in &phase.fx {
        if r.key.id != 368 && layer.motion.starts_with("character/") {
            continue;
        }
        let Command::Effect(mut fx) = layer.draw(None) else {
            continue;
        };
        fx.offset[0] += shift;
        fx.offset[2] = z;
        let at = if r.key.id == 371 { 8. } else { layer.at };
        timer = timer.at(at, fx);
    }
    Ok(timer)
}

fn scan(w: &World, p: &mut Plan) -> Result<Stage, &'static str> {
    // Reuse target acquisition and the per-hit Aimed Shot source marker.
    // The rider has a separate scan dummy even when nothing is found.
    super::super::radar(w, p)?;
    let pose = w.actor().pose;
    let hit = p.stages.len() == 4;
    let mut scan = Stage::timer("walkerScan", 296.);
    let mut count = 0;
    let mut target = None;
    if hit {
        for (_, op) in std::mem::take(&mut p.stages[2].cues) {
            if let Command::Spawn(unit) = op
                && unit.id == 30582
            {
                target = unit.stage.strike.as_ref().and_then(|s| s.direct);
                scan = scan.at(335. + 55. * f64::from(count), Command::Spawn(unit));
                count += 1;
            }
        }
    }
    let life = if hit {
        if target.is_none() || count != if p.request.variant == 2 { 10 } else { 15 } {
            return Err("invalidRule");
        }
        let finish = 285. + 55. * f64::from(count);
        let suffix = if p.request.variant == 1 {
            "talisman"
        } else {
            ""
        };
        for (part, at, life) in [
            ("start", 9., 655.),
            ("loop", 664., finish - 664.),
            ("end", finish, 320.),
        ] {
            let mut fx = Effect::new(format!(
                "character/gunner/effect/animation/directfeedback/target/target_main{suffix}_{part}_00.ani"
            ));
            fx.target = target;
            fx.life = Some(life);
            scan = scan.at(at, fx);
        }
        scan.duration = Some(finish + 16.);
        finish - 8.
    } else {
        scan = scan.at(278., Command::Cooldown(372, 5000.));
        274.
    };
    let dummy = Spawn::new(109082999, "")
        .path("passiveobject/character/gunner/animation/directfeedback/directfeedbackdummy.ani")
        .at(pose.x * f64::from(pose.dir), pose.y, -pose.z)
        .life(life);
    Ok(scan.at(7., dummy))
}
