//! Male Mechanic. HS-1 deployments proceed independently of actor recovery.
use super::*;
use dnf_sim::rule::InputAction;
mod airdrop;
pub(super) mod detonation;
mod gaebolg;
pub(super) mod land_runner;
pub(crate) mod special_force;
pub(super) mod tempester;
pub(super) mod terminator;
mod virtual_rush;
pub(super) mod zero_viper;

/// Body drawn independently of the delegated collision and projectile
/// clips. Menu preflight and deployment must resolve the same variant.
pub fn mechanic_body(key: dnf_catalog::SkillKey, variant: u32) -> Option<&'static str> {
    match (key.job, key.branch, key.id, variant) {
        (2, 3, 28, 0) => Some("passiveobject/character/gunner/animation/hs1/countdown_02.ani"),
        (2, 3, 29, 0) => Some("passiveobject/character/gunner/animation/hs1/exs_05.ani"),
        (2, 3, 59, 0..=2) => Some("passiveobject/character/gunner/animation/hs1/rx78_02.ani"),
        (2, 3, 63, 0 | 1) => Some("passiveobject/character/gunner/animation/hs1/tempester_02.ani"),
        (2, 3, 63, 2) => Some("passiveobject/character/gunner/animation/hs1/tempestervp2_02.ani"),
        (2, 3, 105, 0..=2) => Some("passiveobject/character/gunner/animation/hs1/ez8ex_01.ani"),
        (2, 3, 106, 0..=2) => Some("passiveobject/character/gunner/animation/hs1/exs_05.ani"),
        _ => None,
    }
}

/// The passive's countdown clip carries the EZ-8 image. The registered
/// explosion is a separate, collision-only clock at the same placement.
pub(super) fn countdown(
    w: &World,
    r: Request,
    d: &Delegated,
    empty: bool,
) -> Result<Command, &'static str> {
    if r.key.id == 105 {
        return detonation::counterattack(w, r, d);
    }
    let [blast] = d.objects.as_slice() else {
        return Err("invalidSummon");
    };
    let trap = r.key.id == 264;
    let at = if trap { 283. } else { 379. };
    if !matches!(
        d.controller,
        Controller::Passive {
            passive: 119,
            level: 14
        }
    ) || blast.id != if trap { 22214 } else { 22215 }
        || blast.layer.at <= at
        || blast.layer.pos[2] != 30.
        || !d.rx_visuals.is_empty()
        || !d.summon_visuals.is_empty()
    {
        return Err("invalidSummon");
    }
    let fuse = blast.layer.at - at;
    let life = fuse + blast.layer.ms.ok_or("invalidSummon")?;
    let [x, y, _] = if trap && hs1::alternate(w, empty) {
        [180., 10., 30.]
    } else {
        blast.layer.pos
    };
    let mut unit = if trap {
        // HS-1's visible slot returns before this trap stops responding.
        let mut u = Spawn::new(60122, "").from(w.actor().pose).hide().life(life);
        u.stage.summon = true;
        u
    } else {
        deployment(w, r, 60003, life)?
    }
    .at(x, y, 0.)
    .on(When::Time(fuse), Command::Trigger("mechanicIgnite"));
    if empty {
        unit = unit.on(When::Enter, Command::Local(EMPTY_ROUTE, 1.));
    }
    unit.stage.name = "mechanicTimer".into();
    Ok(Command::Schedule(w.now() + at, vec![unit.into()]))
}

fn deployment(w: &World, r: Request, template: u32, life: f64) -> Result<Spawn, &'static str> {
    let body = if template == 60003 && r.key.id == 105 {
        mechanic_body(r.key.profession().skill(28), 0)
    } else {
        mechanic_body(r.key, r.variant)
    }
    .ok_or("invalidSummon")?;
    if !w.library().has_image(r.key, body) {
        return Err("missingImage");
    }
    let motion = w
        .library()
        .timed_motion(r.key, body, 1., Some(life))
        .ok_or("missingMotion")?;
    if motion.clock.frames.is_empty()
        || !motion.clock.duration_ms.is_finite()
        || motion.clock.duration_ms <= 0.
    {
        return Err("missingFrame");
    }
    let mut unit = Spawn::new(template, "")
        .from(w.actor().pose)
        .path(body)
        .life(life);
    unit.stage.summon = true;
    Ok(unit)
}

fn viper(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if !p.stages.is_empty() || p.autonomous.is_empty() {
        return Err("invalidRule");
    }
    let start = w.now() + 582.;
    let mut turret = deployment(w, p.request, 109011597, 6000.)?.at(80., -10., 0.);
    turret.stage.name = "mechanicViper".into();
    // Transfer each preflighted shot to its owner. Already emitted bullets
    // keep their own trajectories after the turret disappears.
    for (i, op) in p.autonomous.drain(..).enumerate() {
        let Command::Schedule(_, mut shot) = op else {
            return Err("invalidRule");
        };
        let Some(Command::Spawn(mut bullet)) = shot.pop() else {
            return Err("invalidRule");
        };
        if !shot.is_empty() || bullet.id != 22016 {
            return Err("invalidRule");
        }
        // The recorded muzzle was relative to the caster. Timed cues
        // now resolve against the stationary turret itself.
        bullet.origin = None;
        for (offset, placement) in bullet.offset.iter_mut().zip(turret.offset) {
            *offset -= placement;
        }
        // 591–593 ms first registration, 4.41–4.42 s for shot twenty.
        turret = turret.on(When::Time(9. + i as f64 * 201.), Command::Spawn(bullet));
    }
    p.autonomous
        .push(Command::Schedule(start, vec![turret.into()]));
    Ok(())
}

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    if plan.request.key.id == 290 {
        return virtual_rush::prepare(w, plan);
    }
    if virtual_rush::reserve(w, plan)? {
        return Ok(());
    }
    if plan.request.key.id == 27 {
        // The delegated route has already validated both RX-78 body
        // clocks, their owners and the collision-only blast resources.
        land_runner::deploy(w, plan)?;
    } else if plan.request.key.id == 29 {
        viper(w, plan)?;
    } else if plan.request.key.id == 43 {
        let [_, apply] = plan.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        apply
            .cues
            .push((When::Enter, Command::Buff("camouflage", 30000.)));
    } else if plan.request.key.id == 46 {
        let [cast] = plan.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // All six preset casts install the robotics status at 228–231 ms,
        // before the final pose releases control.
        cast.cues
            .push((When::Time(229.), Command::Buff("robotics", -1.)));
    } else if plan.request.key.id == 59 {
        airdrop::deploy(w, plan)?;
    } else if plan.request.key.id == 67 {
        gaebolg::prepare(w, plan)?;
    } else if plan.request.key.id == 83 {
        let plane = plan
            .stages
            .iter_mut()
            .flat_map(|s| s.cues.iter_mut())
            .find_map(|(_, op)| match op {
                Command::Effect(e) if e.name.ends_with("/sparrowfactoryvp_00.ani") => Some(e),
                _ => None,
            })
            .ok_or("invalidRule")?;
        plane.group = Some(83);
    } else if plan.request.key.id == 106 {
        zero_viper::deploy(w, plan)?;
    } else if plan.request.key.id == 120 {
        special_force::deploy(w, plan)?;
    } else if plan.request.key.id == 291 {
        // In the observed awakening preset GW-16 links to Gaebolg.
        // Keep Hell March independent and leave GW-16's own timer intact.
        if w.cooldown(67) > 0. {
            return Err("cooldown");
        }
        let key = plan.request.key.profession().skill(67);
        let bound = six_profession_catalog().find(key).ok_or("unknown")?;
        let ms = lerp_pair(&bound.cooldown, bound.level, bound.maximum).ok_or("invalidRule")?;
        let stage = plan.stages.first_mut().ok_or("invalidRule")?;
        stage
            .cues
            .push((When::Enter, Command::Cooldown(67, ms as f64)));
    } else if plan.request.key.id == 262 {
        let [_, issue] = plan.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        issue.cues.push((
            When::Enter,
            Command::Set("mechanicHoldFire", f64::from(!w.flag("mechanicHoldFire"))),
        ));
    }
    Ok(())
}

/// Command halts fire, not the unit's lifetime or shots already in flight.
/// Keep the remaining ammunition and resume its own volley after release.
pub(super) fn fire_control(w: &World, t: &Track, out: &mut Vec<Command>) {
    let hold = w.flag("mechanicHoldFire");
    let paused = t.value("waitingForCommand") > 0.;
    let shifted = t.value("fireDelay");
    if !hold && !paused && shifted == 0. {
        return;
    }
    out.retain(|op| !matches!(op, Command::Spawn(_)));
    if hold {
        if !paused {
            out.push(Command::Local(
                "fireStop",
                (t.elapsed - w.dt() - shifted).max(0.),
            ));
            out.push(Command::Local("waitingForCommand", 1.));
        }
        return;
    }
    let shots = || {
        t.stage
            .cues
            .iter()
            .filter_map(|(when, cmd)| match (when, cmd) {
                (When::Time(at), Command::Spawn(_)) => Some((*at, cmd)),
                _ => None,
            })
    };
    if paused {
        let stop = t.value("fireStop");
        let next = shots()
            .map(|(at, _)| at)
            .filter(|at| *at > stop)
            .min_by(f64::total_cmp);
        // Reissuing the command resumed EX-S 45 ms after Command2,
        // then once every 200 ms. Do not discharge the skipped rounds at once.
        let age = if t.stage.name == "mechanicViper" {
            next.map_or(stop, |at| at - 45.)
        } else {
            stop
        };
        out.push(Command::Local("fireDelay", t.elapsed - age));
        out.push(Command::Local("waitingForCommand", 0.));
        return;
    }
    let age = t.elapsed - shifted;
    for (at, cmd) in shots() {
        if age + 1e-7 >= at && age - w.dt() + 1e-7 < at {
            out.push(cmd.clone());
        }
    }
}

/// Move the carrier layer without moving the damage area underneath.
pub(super) fn bombing_run(t: &Track, out: &mut Vec<Command>) {
    let mut p = t.from;
    let u = (t.elapsed / 804.).clamp(0., 1.);
    p.x += 1154. * u * f64::from(p.dir);
    p.z = 500. - 800. * u * (1. - u);
    out.push(Command::PlaceLayers(83, p));
}

/// The X input after Camouflage uses the automatic pistol, with its own
/// close-range hit and a separately registered 22004 projectile.
pub(crate) fn pistol(w: &World) -> Option<InputAction> {
    if !w.has("camouflage") || w.active().is_some() || w.actor().pose.z > 0. {
        return None;
    }
    let mut r = w.selection();
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let windup = Stage::new("character/gunner/animation/attack1.ani")
        .rate(2.309)
        .ms(200. / 2.309)
        .strike(Strike::new(-1, "").pause(70.));
    let mut bullet = Spawn::new(22004, "")
        .path("passiveobject/character/gunner/animation/bulletpistol.ani")
        .at(87., 0., 121.)
        .life(400.)
        .strike(
            Strike::new(-1, "")
                .area([-8., -16., -36., 25., 32., 40.])
                .pause(0.)
                .then(Command::Finish),
        );
    bullet.velocity = [800., 0., 27.];
    let mut shot = Stage::new("character/gunner/animation/attack1shootup.ani")
        .rate(1.)
        .ms(280.)
        .on(When::Frame(1), bullet);
    shot.first_delay = Some(38.);
    let mut p = Plan::new(r, "mechanicPistol", 1., vec![windup, shot]);
    p.free = true;
    p.weapon_pause = 0.;
    Some(InputAction::Play(p))
}
