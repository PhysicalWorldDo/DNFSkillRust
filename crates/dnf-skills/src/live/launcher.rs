//! Male Launcher. Shared motions can have different cancels and travel.
use super::*;
use dnf_sim::rule::InputAction;
pub(super) mod cannonball;
pub(super) mod fm31;
pub(super) mod msc7;
pub(super) mod plasma;
mod quantum;
pub(super) mod satellite;
pub(super) mod satellite_beam;
mod seismic_wave;
mod stinger_sw;

pub(super) fn normalize(id: u32, cast: &mut Cast) -> Result<(), &'static str> {
    if id == 125 {
        // The preliminary laser calls the hit resolver, but the damage
        // record gate returns zero. Only the ten body pulses settle.
        let [_, aim, _, _] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let Some(laser) = aim.objects.iter_mut().find(|o| o.id == 26078) else {
            return Err("invalidRule");
        };
        laser.attacks.clear();
    }
    if id == 73 {
        let [_, raise, _, _, _, _] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = raise.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Remove the measured weapon stop from the miss route.
        raise.ms = Some(122.);
        hit.pause = 70.;
        hit.end = Some(88.);
        for (at, _) in hit.windows.iter_mut().skip(1) {
            *at -= 70.;
        }
    }
    if id == 54 {
        satellite_beam::normalize(cast)?;
    }
    if id == 39 {
        let [_, fire, _] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [beam] = fire.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = beam.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if beam.id != 22017 {
            return Err("invalidRule");
        }
        // Imported timings include a 50 ms stop after the first beam box.
        // Restore the miss clock before applying that stop on contact.
        fire.ms = Some(104.);
        beam.layer.ms = Some(458.);
        hit.pause = 50.;
        for (at, _) in hit.windows.iter_mut().skip(1) {
            *at -= 50.;
        }
        if let Some(end) = &mut hit.end {
            *end -= 50.;
        }
    }
    if id == 12 {
        let [launch] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [zone] = launch.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        if zone.id != 109064030 || zone.attacks.len() != 1 {
            return Err("invalidRule");
        }
        // Overlap locks a target. Only the individual rounds deal damage.
        zone.attacks.clear();
    }
    if id == 6 {
        let [reach] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if !reach.motion.ends_with("/trytread.ani")
            || reach.attacks.len() != 1
            || reach.attacks[0].slot != "2"
        {
            return Err("invalidRule");
        }
        // The stationary bag causes the 50 ms reach stop, but never
        // enters a pin or produces a damage summary in the Launcher trial.
        reach.ms = None;
        reach.attacks.clear();
    }
    if id == 3 {
        // Both windmills use the two body contacts and independent stops.
        ranger::normalize(id, cast)?;
    }
    Ok(())
}
pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    if plan.request.key.id == 123 && plan.request.variant != 1 {
        seismic_wave::prepare(plan)?;
    }
    if plan.request.key.id == 108 {
        stinger_sw::prepare(w, plan)?;
    }
    if plan.request.key.id == 73 {
        cannonball::prepare(w, plan)?;
    }
    if plan.request.key.id == 45 && plan.request.variant == 1 {
        quantum::lock(w, plan)?;
    }
    if plan.request.key.id == 38 {
        fm31::prepare(plan)?;
    }
    if plan.request.key.id == 13 {
        if let Some(t) = w.active()
            && t.stage.name == "launcherBasic"
            && t.frame >= 1
            && t.freeze <= 0.
        {
            plan.interrupt = true;
        }
        // During repeated X input the exit pose still owns the 200 ms
        // input. Only the next key press starts a fresh cannon attack.
        let [_, fire, exit] = plan.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if fire.motion != exit.motion {
            return Err("invalidRule");
        }
        exit.duration = Some(10.);
    }
    if plan.request.key.id == 3 {
        for stage in &mut plan.stages {
            stage.travel = Travel::Stay;
        }
        if w.active()
            .is_some_and(|t| t.stage.name == "rangerSlide" && t.index == 1 && t.frame == 0)
        {
            plan.interrupt = true;
        }
    }
    Ok(())
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 39
        && t.index == 1
        && s == Signal::Update
        && t.limit < 154.
        && w.objects().iter().any(|o| {
            o.track.origin.cast == t.origin.cast
                && o.track.object == Some(22017)
                && o.track.last_target.is_some()
        })
    {
        // Both routes enter the last frame at 100 ms. Only its hold differs.
        out.push(Command::Limit(154.));
    }
    if t.stage.name == "launcherJump" && s == Signal::Travel {
        // Seeking past the long airborne hold changes the ANI clock.
        // Keep the ballistic curve on the time since take-off.
        let ms = (w.now() - t.start - 100.).max(0.);
        let z = (ms * (0.67 - 0.000596 * ms)).max(0.);
        out.push(Command::Position([t.pose.x, t.pose.y, z]));
        if ms >= 562. && t.frame < 7 {
            out.push(Command::Seek(7));
        }
        if ms > 0. && z == 0. {
            out.push(Command::Next);
        }
    }
    if t.skill() == 6 {
        ranger::event(w, t, s, out);
        return;
    }
    if t.skill() == 3 && s == Signal::Button("X") {
        // This branch cannot steer the spin or advance it by pressing X.
        out.push(Command::Face(t.pose.dir));
    }
}

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let mut r = w.selection();
    if !matches!(r.key.id, 12 | 13) || !matches!(key, "X" | "jump") {
        return None;
    }
    if w.active().is_some() {
        return Some(InputAction::Ignore);
    }
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let mut p = if key == "jump" {
        let jump = "character/gunner/animation/jump.ani";
        let mut land = Stage::new(jump);
        land.start_frame = 13;
        Plan::new(
            r,
            "launcherJump",
            1.,
            vec![Stage::new(jump), land.named("launcherLand")],
        )
    } else {
        let raise = Stage::new("character/gunner/animation/attack1.ani")
            .rate(2.064)
            .ms(200. / 2.064)
            .strike(Strike::new(-1, "").pause(70.));
        let blast = Spawn::new(22010, "")
            .path("passiveobject/character/gunner/animation/upbullethandcannon.ani")
            .at(100., 0., 109.)
            .life(302.)
            .strike(
                Strike::new(-1, "")
                    .area([-3., -20., -28., 59., 40., 57.])
                    .pause(70.),
            );
        let mut fire = Stage::new("character/gunner/animation/attack1shootup.ani")
            .named("launcherFire")
            .ms(446.)
            .on(When::Frame(1), blast);
        fire.first_delay = Some(75.);
        Plan::new(r, "launcherBasic", 1., vec![raise, fire])
    };
    p.free = true;
    p.weapon_pause = 0.;
    Some(InputAction::Play(p))
}
