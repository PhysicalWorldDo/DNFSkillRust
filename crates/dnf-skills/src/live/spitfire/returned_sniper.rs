//! Returned Sniper. The scope is an independent object. Closing it
//! neither moves an already fired shot nor waits for its impact animation.
use super::*;

const DIR: &str = "passiveobject/character/gunner/animation/returnedsniper";
const FX: &str = "character/gunner/effect/animation/returnedsniper";
const SCOPE: u32 = 109083378;
const SHOT: u32 = 109083379;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    p.interrupt |= w
        .active()
        .is_some_and(|t| t.stage.name == "musketWindup" && t.frame >= 1 && t.freeze <= 0.);
    if p.request.variant != 2 {
        return Ok(());
    }
    let pos = w.actor().pose;
    let target = w
        .targets()
        .iter()
        .filter(|q| q.hp > 0 && q.mode != "immune")
        .min_by(|a, b| {
            let dist = |q: Pose| (q.x - pos.x).hypot(q.y - pos.y);
            dist(a.pose).total_cmp(&dist(b.pose))
        })
        .ok_or("noTarget")?;
    let [cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    for (_, op) in &mut cast.cues {
        if let Command::Spawn(laser) = op
            && laser.id == 109131986
        {
            // Capture the target at cast time. Neither actor movement nor
            // the shot's facing should reflect this position about the gunner.
            laser.offset = [
                (target.pose.x - pos.x)
                    * f64::from(if w.x_axis() != 0 { w.x_axis() } else { pos.dir }),
                target.pose.y - pos.y + 1.,
                111.,
            ];
            return Ok(());
        }
    }
    Err("invalidRule")
}

fn laser(t: &Track, out: &mut Vec<Command>) {
    if t.value("impact") == 0. {
        if t.elapsed < 1143. {
            return;
        }
        out.extend([
            Command::Local("impact", 1.),
            Command::ObjectMotion(format!("{DIR}/vp/hit/returnedsnipervphiteffect_13.ani"), 1.),
            Command::Limit(814.),
        ]);
        for (file, depth, life) in [
            ("screenbullettrail_07", 1000, 847.),
            ("crack_10", -1, 1257.),
        ] {
            let mut fx = Effect::new(format!("{DIR}/vp/hit/returnedsnipervphit{file}.ani"))
                .depth(depth)
                .rate(1.);
            fx.face = Some(t.pose.dir);
            fx.life = Some(life);
            out.push(fx.into());
        }
        return;
    }
    let hit = t.value("laserHits");
    if hit < 4. && t.elapsed >= 4. + hit * 29. {
        let strike = Strike::new(
            "passiveobject/character/gunner/attackinfo/returnedsnipervp2.atk",
            "",
        )
        .pause(10.);
        out.extend([
            Command::Local("laserHits", hit + 1.),
            Command::Install(strike),
        ]);
    }
}

fn scope(w: &World, t: &Track, out: &mut Vec<Command>) {
    let single = t.variant() == 1;
    let elapsed = w.now() - t.start;
    let actor = w.active().filter(|a| a.origin.cast == t.origin.cast);
    let mut dx = t.value("aimX");
    let mut dy = t.value("aimY");
    if actor.is_some_and(|a| a.index < 2) && (!single || elapsed >= 1235.) {
        dx = (dx + 0.55 * w.dt() * f64::from(w.x_axis())).clamp(-600., 600.);
        dy = (dy + 0.33 * w.dt() * f64::from(w.y_axis())).clamp(-110., 390.);
        out.extend([Command::Local("aimX", dx), Command::Local("aimY", dy)]);
    }
    out.push(Command::Position([t.from.x + dx, t.from.y + dy, 0.]));
    if t.value("closing") != 0. {
        return;
    }
    if actor.is_none_or(|a| a.index == 2) {
        let fired = actor.is_some_and(|a| a.value("rounds") > 0.);
        if fired && actor.is_some_and(|a| a.elapsed < 255.) {
            return;
        }
        if fired && single {
            out.push(Command::Finish);
        } else {
            out.extend([
                Command::Local("closing", 1.),
                Command::ObjectMotion(format!("{DIR}/scope/scopeclosing_00.ani"), 1.),
                Command::Limit(532.),
            ]);
        }
    } else if t.value("loop") == 0. && elapsed >= if single { 1430. } else { 665. } {
        out.extend([
            Command::Local("loop", 1.),
            Command::ObjectMotion(format!("{DIR}/scope/scopeloop_06.ani"), 1.),
            Command::Limit(21000.),
        ]);
    } else if t.value("loop") != 0. && t.elapsed >= t.motion.clock.duration_ms {
        out.push(Command::LoopClip);
    }
}

fn fire(w: &World, t: &Track, out: &mut Vec<Command>) {
    let Some(aim) = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .find(|m| m.origin.cast == t.origin.cast && m.object == Some(SCOPE))
        .map(|m| m.pose)
    else {
        return;
    };
    let single = t.variant() == 1;
    let count = t.value("rounds") as u32;
    let mode = if single { "talisman" } else { "" };
    let round = Spawn::new(SHOT, "")
        .path(format!("{DIR}/hiteffect/{mode}hit_07.ani"))
        .from(aim)
        .life(685.)
        .on(When::Enter, Command::Local("ammo", w.var(AMMO)))
        .on(
            When::Enter,
            Command::Install(
                Strike::new(
                    "passiveobject/character/gunner/attackinfo/returnedsniperhit.atk",
                    "",
                )
                .pause(200.)
                .window(0., 22.),
            ),
        );
    out.push(Command::Schedule(w.now() + 7., vec![round.into()]));
    if single {
        for (layer, depth, life) in [
            ("backa", -1, 1083.),
            ("backb", -1, 1226.),
            ("front", 1, 1325.),
        ] {
            let mut fx = Effect::new(format!(
                "{FX}/talisman/returnedsnipertalismaneffect{layer}_00.ani"
            ))
            .depth(depth)
            .rate(1.);
            fx.life = Some(life);
            out.push(fx.into());
        }
    } else {
        let i = 1 + (w.seed().wrapping_add(count) % 3);
        let mut fx = Effect::new(format!("{FX}/hiteffect/crack{i}_00.ani")).rate(1.);
        fx.life = Some(668.);
        out.push(Command::EffectAt(aim, fx));
    }
    out.push(Command::Local("rounds", f64::from(count + 1)));
    let next = if t.value("auto") != 0. {t.value("nextShot").max(w.now()-w.dt())}else{w.now()};
    out.push(Command::Local("nextShot", next + 258.));
    if single || count == 7 {
        out.push(Command::Next);
    }
}

fn relay(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    // The practice-room prop is not a second enemy. Emit each relay
    // once for its actual receiver. Status rounds have no extra hit.
    let ammo = t.value("ammo") as u32;
    let repeats = match ammo {
        1 => 3,
        2 | 52 => 1,
        _ => return,
    };
    for _ in 0..repeats {
        let mut burst = Spawn::new(30582, "").hide().life(12.);
        if ammo != 2 {
            burst = burst.strike(Strike::new(-1, "").pause(0.)).lock(i);
        }
        out.push(Command::Schedule(w.now() + 4., vec![burst.into()]));
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    match (t.object, signal) {
        (Some(109131986), Signal::Update) => laser(t, out),
        (Some(SCOPE), Signal::Update) => scope(w, t, out),
        (Some(SHOT), Signal::Contact(i)) if t.variant() == 1 => relay(w, t, i, out),
        (Some(SHOT), Signal::Enter) if t.variant() == 0 => {
            let q = t.pose;
            let origin = VolumeOrigin::new(q.x, q.y, q.z, q.dir);
            // A slanted stack of 20 px slices, clipped to the room.
            let fields = (-5..=25)
                .map(|j| 20. * f64::from(j))
                .filter(|dy| (10.0..=500.).contains(&(q.y + dy)))
                .map(|dy| bounds([-150., dy - 10., dy - 120., 300., 20., 240.], origin))
                .collect();
            out.push(Command::Fields(fields));
        }
        (None, _) if t.origin.entity == 0 && t.index == 1 => {
            let single = t.variant() == 1;
            match signal {
                Signal::Button("jump" | "C") => out.push(Command::Next),
                Signal::Button("A" | "Z") => {
                    if single {
                        out.push(Command::Local("repeatIgnored", 1.));
                    } else {
                        out.push(Command::Local("auto", 1.));
                        if w.now() >= t.value("nextShot") {
                            fire(w, t, out);
                        }
                    }
                }
                Signal::Button("X") => {
                    if w.now() >= t.value("nextShot")
                        && w.now() - t.start >= if single { 1230. } else { 465. }
                    {
                        fire(w, t, out);
                    } else {
                        out.push(Command::Local("earlyInput", 1.));
                    }
                }
                Signal::Update if t.value("auto") != 0. && w.now() >= t.value("nextShot") => {
                    fire(w, t, out)
                }
                _ => {}
            }
        }
        _ => {}
    }
}
