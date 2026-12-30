//! Pain Killer's rising attack is a contact check. It does not settle a hit.
//! Attack B follows an overlap, Attack A follows an uninterrupted landing.
use super::*;

const LAND: &str = "character/fighter/animation/painkillerattacka_body.ani";
const AIR: &str = "character/fighter/animation/painkillerreadyair_body.ani";

pub(in crate::live) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [ready, rise, dive] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let ([gate], [impact], [floor]) = (
        rise.attacks.as_slice(),
        dive.attacks.as_mut_slice(),
        dive.fx.as_mut_slice(),
    ) else {
        return Err("invalidRule");
    };
    if gate.slot != "121" || impact.slot != "123" {
        return Err("invalidRule");
    }
    // These two effects are already attached to the ready animation.
    ready.fx.clear();
    ready.ms = Some(273.);
    rise.attacks.clear();
    rise.travel.clear();
    rise.ms = Some(250.);
    dive.travel.clear();
    // The sampled attack landed and included a 183 ms stop. The front
    // explosion instead runs independently, also on a missed elbow.
    dive.ms = Some(530.);
    let [wave] = dive.objects.as_mut_slice() else {
        return Err("invalidRule");
    };
    wave.layer.at = 6.;
    impact.pause = 183.;
    impact.end = Some(104.);
    floor.at = 104.;
    Ok(())
}

pub(in crate::live) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let air = w
        .active()
        .is_some_and(|a| a.stage.name == "airWalkJump" && a.pose.z > 0.);
    if air {
        w.library()
            .timed_motion(p.request.key, AIR, 1.144, Some(273.))
            .ok_or("missingMotion")?;
        p.interrupt = true;
        p.air = true;
        p.stages[0].motion = AIR.into();
        p.stages[1]
            .cues
            .retain(|(_, op)| !matches!(op, Command::Effect(_)));
    }
    w.library()
        .timed_motion(p.request.key, LAND, 1.144, Some(636.))
        .ok_or("missingMotion")?;
    let mut burst = Spawn::new(109064734, "")
        .path("passiveobject/character/fighter/animation/painkiller/painkillerattackafront_00.ani")
        .rate(1.144);
    burst.stage.duration = Some(1735.);
    burst.offset = [-2., 1., 0.];
    let mut wave = Strike::new(
        "passiveobject/character/fighter/attackinfo/painkillera.atk",
        "",
    )
    .pause(0.);
    wave.open = 306.;
    wave.close = 815.;
    wave.stagger = Some(2.);
    wave.pulses = 5;
    wave.interval = 100.;
    wave.box6 = Some([-400., -140., -289., 861., 280., 700.]);
    burst
        .stage
        .cues
        .push((When::Time(306.), Command::Install(wave)));
    burst
        .stage
        .cues
        .push((When::Time(306.), Command::PulseStart(306.)));
    let mut elbow = Strike::new("122", "").pause(0.);
    elbow.stagger = Some(10.);
    let flash = Effect::new(
        "character/fighter/effect/animation/painkiller/attack/painkillerattackground_00.ani",
    )
    .depth(2);
    let landing = Stage::new(LAND)
        .rate(1.144)
        .ms(636.)
        .manual_media()
        .on(When::Time(6.), Command::Install(elbow))
        .on(When::Time(7.), burst)
        .on(When::Time(36.), Command::Effect(flash));
    p.stages.push(landing);
    Ok(())
}

pub(in crate::live) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) -> bool {
    let p = t.from;
    let dir = f64::from(p.dir);
    let air = p.z > 0.;
    match (t.index, s) {
        (1, Signal::Enter) => {
            let speed = if !air && w.x_axis() == p.dir {
                1200.
            } else {
                200.
            };
            out.push(Command::Local("leapSpeed", speed));
        }
        (1, Signal::Travel) => {
            let dt = t.elapsed.min(t.limit) * t.rate / 1000.;
            let lift = if air { 200. } else { 2000. };
            let z = (p.z + dt * (lift - 7000. * dt)).max(0.);
            out.push(Command::Position([
                p.x + dir * dt * t.value("leapSpeed"),
                p.y,
                z,
            ]));
            return true;
        }
        (1, Signal::Update) if t.elapsed >= if air { 7. } else { 137. } => {
            let a = bounds(
                [-57., -40., -78., 180., 80., 200.],
                VolumeOrigin::new(t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
            );
            if t.pose.z <= 0. {
                out.push(Command::Goto(3));
            } else if w.targets().iter().any(|b| {
                b.hp > 0
                    && dnf_sim::control::overlaps(
                        a,
                        bounds(b.hurt(), VolumeOrigin::new(b.pose.x, b.pose.y, b.pose.z, 1)),
                    )
            }) {
                out.push(Command::Next);
            }
        }
        (2, Signal::Travel) => {
            let u = (t.elapsed / 67.).min(1.);
            out.push(Command::Position([
                p.x + dir * 74. * u * (2. - u),
                p.y,
                p.z * (1. - u * u),
            ]));
            return true;
        }
        (2, Signal::Exit) => out.push(Command::StopAfter),
        (2, Signal::Update) => {
            for op in out {
                if let Command::Spawn(obj) = op {
                    obj.offset = [(p.x - t.pose.x) * dir, 1., p.z - t.pose.z];
                }
            }
        }
        _ => {}
    }
    false
}
