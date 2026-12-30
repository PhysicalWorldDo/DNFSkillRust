use super::*;
use dnf_sim::rule::InputAction;
pub(super) mod airwalk;
pub(super) mod illusion;
pub(super) mod light_dragon;
pub(super) mod prison;
pub(super) mod sky_step;
pub(super) mod tiger;
pub(super) mod whirlwind;

pub(super) fn normalize(skill: u32, cast: &mut Cast) -> Result<(), &'static str> {
    if skill == 129 {
        // Both wave clips include the extra stop from the bag preset.
        // Preserve the individual pulse clocks, adding this tail only once.
        for o in cast.stages.iter_mut().flat_map(|p| &mut p.objects) {
            o.layer.ms = Some(match o.id {
                109081575 => 752.,
                109081574 => 700.,
                _ => return Err("invalidRule"),
            });
        }
        return Ok(());
    }
    if skill == 128 {
        let [_, dash] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [explosion] = dash.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [blast] = explosion.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        // The recorded world volumes include an unrelated 3000-wide box.
        // Keep just the three attacking frames of the explosion ANI.
        blast.windows.clear();
        blast.end = Some(162.);
        blast.pause = 10.;
        explosion.layer.ms = Some(1170.);
        explosion.layer.at = 62.;
        dash.ms = Some(259.);
        dash.travel = vec![(0., [0.; 3]), (59., [149., 0., 0.]), (259., [149., 0., 0.])];
        dash.attacks.retain(|strike| strike.slot != "144");
        return Ok(());
    }
    if skill == 120 {
        return sky_step::normalize(cast);
    }
    if skill == 109 {
        let flight = cast.empty.as_deref_mut().ok_or("invalidRule")?;
        for route in [&mut cast.stages, &mut flight.stages] {
            let [_, shot] = route.as_mut_slice() else {
                return Err("invalidRule");
            };
            let [bead] = shot.objects.as_slice() else {
                return Err("invalidRule");
            };
            if bead.id != 26234 || bead.attacks.len() != 12 || bead.motion_end.is_none() {
                return Err("invalidRule");
            }
            // Slot 96 is installed at launch, but all eleven hits come
            // from the bead. The hand never supplies an extra contact.
            shot.attacks.retain(|a| a.slot != "96");
        }
        return Ok(());
    }
    if skill == 86 {
        let [_, land] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [impact] = land.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [strike] = impact.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Only the shockwave stops. Its free clock is 60+60+60+60+160+60.
        impact.layer.ms = Some(460.);
        strike.pause = 50.;
        strike.end = Some(180.);
        return Ok(());
    }
    if skill == 67 {
        // All six blooms are still in their last loop at the end of the
        // longer sample. This is a preview cutoff, not a detonation cue.
        let [phase] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        for seed in &mut phase.objects {
            if seed.id != 109112559 {
                return Err("invalidRule");
            }
            let life = 12_500. - seed.layer.at;
            seed.layer.ms = Some(life);
            for fx in &mut seed.fx {
                if fx.motion.contains("/nenflower/nenflower3loop_") {
                    fx.ms = Some(life - fx.at);
                    fx.repeat_clip = true;
                }
            }
        }
        return Ok(());
    }
    if skill == 58 {
        return whirlwind::normalize(cast);
    }
    if skill == 26 {
        let [_, _, _, fall, land] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // The two jump entries resume the falling and landing portions,
        // without replaying the wind-up or advancing the measured descent.
        fall.frame = 12;
        land.frame = 13;
        return Ok(());
    }
    if skill == 13 {
        // Sand freezes the projectile, never the throwing hand.
        let mut free = cast.empty.take().ok_or("invalidRule")?;
        let sand = free
            .stages
            .iter_mut()
            .flat_map(|p| &mut p.objects)
            .find(|o| o.id == 21004)
            .ok_or("invalidRule")?;
        let [strike] = sand.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        strike.pause = 20.;
        cast.stages = free.stages;
        return Ok(());
    }
    let pause = match skill {
        5 => 110.,
        6 | 9 | 46 => 85.,
        _ => return Ok(()),
    };
    // The bag capture includes hit stop in its wall clock. Use the uninterrupted
    // actor path and windows, then freeze only when a collision is accepted.
    let mut free = cast.empty.take().ok_or("invalidRule")?;
    let ([hit], [base]) = (cast.stages.as_mut_slice(), free.stages.as_mut_slice()) else {
        return Err("invalidRule");
    };
    let [strike] = base.attacks.as_mut_slice() else {
        return Err("invalidRule");
    };
    if hit.motion != base.motion {
        return Err("invalidRule");
    }
    strike.pause = pause;
    // The uninterrupted kick still emits dust. Floor smoke and the secondary
    // hitbox exist only in the contact capture and retain their contact gate.
    base.fx.extend(hit.fx.drain(..).filter(|fx| fx.on_hit));
    base.objects
        .extend(hit.objects.drain(..).filter(|o| o.layer.on_hit));
    std::mem::swap(hit, base);
    Ok(())
}

pub(super) fn configure(w: &World, r: Request, index: usize, stage: &mut Stage) {
    // The self attachment precedes the return to idle. Track presence until
    // reset; the observation window establishes no timeout or damage formula.
    let buff = match (r.key.id, index) {
        (30, 0) => Some("khai"),
        (36, 0) => Some("sunBreath"),
        (79, 0) => Some("whiteTiger"),
        _ => None,
    };
    if let Some(name) = buff {
        stage.cues.push((When::Exit, Command::Buff(name, -1.)));
    }
    // Crouch keeps the initial horizontal impulse after the key comes up.
    if r.key.id == 2 && index == 0 && w.x_axis() != 0 {
        stage.travel = Travel::Slide {
            speed: 143.,
            duration: 286.,
        };
    }
}

// The delayed explosion is registered in world coordinates, independently of
// facing. Only the single target inside the clone ring is established here.
pub(super) fn place_illusion(w: &World, origin: Pose, out: &mut [Command]) {
    let [target] = w.targets() else { return };
    let p = target.pose;
    if target.hp <= 0 || (p.x - origin.x).abs() > 120. || (p.y - origin.y).abs() > 33. {
        return;
    }
    for op in out {
        if let Command::Spawn(obj) = op
            && obj.id == 109069331
        {
            // Snapshot the center once. Subsequent pulses do not chase the target.
            obj.origin = Some(Pose {
                x: p.x,
                y: p.y,
                ..origin
            });
            obj.offset[0] = 0.;
            obj.offset[1] = 0.;
        }
    }
}

// The dash's slot 144 is a probe. It freezes the actor without adding a
// damage contact or preventing the later explosion from striking.
pub(super) fn thunder_probe(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.elapsed > 59. || t.value("thunderProbe") != 0. {
        return;
    }
    let p = t.pose;
    let probe = bounds(
        [0., -25., -5., 99., 50., 100.],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    if w.targets().iter().any(|target| {
        let pos = target.pose;
        target.hp > 0
            && dnf_sim::control::overlaps(
                probe,
                bounds(target.hurt(), VolumeOrigin::new(pos.x, pos.y, pos.z, 1)),
            )
    }) {
        out.extend([Command::Local("thunderProbe", 1.), Command::Pause(10.)]);
    }
}

pub(super) fn energy_ball(impact: &Object, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    let Some(switch) = impact.motion_end else {
        return;
    };
    let start = t.value("nenImpact");
    match signal {
        Signal::Contact(_) if start == 0. => {
            let [burst] = impact.fx.as_slice() else {
                return;
            };
            let Some(life) = burst.ms else { return };
            // The explosion replaces the projectile without a second object
            // registration or a reset of the targets already struck.
            out.extend([
                Command::Local("nenImpact", t.elapsed),
                Command::Hide,
                Command::Move([7., 0., -1.]),
                Command::Rebase,
                Command::Limit(t.elapsed + life),
                burst.draw(None),
            ]);
        }
        Signal::Update if start > 0. => {
            let p = t.from;
            out.push(Command::Position([p.x, p.y, p.z]));
            update_windows_at(t, &impact.attacks, t.elapsed - start + switch, p, out);
        }
        // The left-facing shot crosses the practice-room edge before its
        // normal lifetime expires. Reaching the edge does not trigger a burst.
        Signal::Update if t.pose.dir < 0 && t.pose.x <= 176. => out.push(Command::Finish),
        _ => {}
    }
}

pub(super) fn energy_field_hits(w: &World, target: usize, out: &mut Vec<Command>) {
    // The field tags each target once. The receivers have an independent
    // 50 ms cadence even when the projectile has already moved past the bag.
    for pulse in 0..15 {
        let hit = Spawn::new(30582, "")
            .strike(Strike::contact_only())
            .lock(target)
            .life(10.)
            .hide();
        out.push(Command::Schedule(
            w.now() + 4. + f64::from(pulse) * 50.,
            vec![hit.into()],
        ));
    }
}

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    // Free practice selects the shortcut only after the jump key is pressed.
    let selected = w.selection().key;
    if key == "X"
        && (selected.job, selected.branch) == (1, 1)
        && let Some(action) = tiger::attack(w)
    {
        return Some(action);
    }
    if key == "jump"
        && matches!(
            (selected.job, selected.branch, selected.id),
            (1, 1, _)
                | (1, 3, 64 | 76 | 92 | 104 | 114 | 126 | 127)
                | (1, 4, 54 | 62 | 88 | 95 | 96 | 101 | 105 | 116 | 117)
        )
        && w.active().is_none()
        && crate::registry::available(selected, w.selection().variant)
    {
        return Some(airwalk::jump(w));
    }
    let t = w.active()?;
    let r = t.request();
    if (r.key.job, r.key.branch, r.key.id, t.index) != (1, 1, 2, 0) {
        return None;
    }
    match key {
        "jump" => Some(InputAction::Cancel),
        "X" => {
            let motion = "character/fighter/animation/dashattack.ani";
            if w.library()
                .timed_motion(r.key, motion, 2.144, None)
                .is_none()
            {
                return Some(InputAction::Refuse("missingMotion"));
            }
            let counter = Stage::new(motion)
                .rate(2.144)
                .manual_media()
                .strike(Strike::new(-1, "").pause(85.));
            Some(InputAction::Apply(vec![Command::Branch(Box::new(counter))]))
        }
        _ => None,
    }
}
