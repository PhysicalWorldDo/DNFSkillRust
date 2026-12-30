//! Frost Head's expansion is a consequence of contact, independent of the caster.
use super::*;
const DIR: &str = "passiveobject/character/mage/animation/basicelement/frosthead";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let [_, shot] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let mut expansion = false;
    shot.cues.retain(|(_, op)| {
        if matches!(op,Command::Spawn(o)if o.id==23026) {
            expansion = true;
            return false;
        }
        true
    });
    let snow = shot
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Spawn(u) if u.id == 26221 => Some(u),
            _ => None,
        })
        .ok_or("invalidRule")?;
    snow.stage.duration = Some(7100.);
    snow.velocity = [0.; 3];
    snow.waypoints.clear();
    snow.stage.cues.retain_mut(|(_, op)| match op {
        Command::Install(hit) => {
            hit.single = true;
            hit.pause = Some(50.);
            hit.close = f64::INFINITY;
            true
        }
        Command::Hide | Command::Effect(_) => false,
        _ => true,
    });
    snow.stage
        .cues
        .push((When::Enter, Command::Local("pitch", f64::from(w.y_axis()))));
    if expansion {
        snow.stage
            .cues
            .push((When::Enter, Command::Local("iceExpansion", 1.)));
    }
    Ok(())
}

fn fx(name: &str, life: f64, scale: f64) -> Effect {
    let mut e = Effect::new(format!("{DIR}/frosthead_{name}.ani"))
        .rate(1.)
        .scale(scale);
    e.life = Some(life);
    e
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if let Signal::Contact(i) = signal {
        let p = t.pose;
        out.extend([
            Command::Close,
            Command::Local("frostHit", 1.),
            Command::Local("frostX", p.x),
            Command::Local("frostY", p.y),
            Command::Local("frostZ", p.z),
            Command::ObjectMotion(format!("{DIR}/frosthead_hit.ani"), 1.),
            Command::Limit(482.),
            Command::EffectAt(p, fx("hit_dodge", 801., t.stage.scale).at(0., 1., 0.)),
        ]);
        if t.value("iceExpansion") > 0. {
            let ice = Spawn::new(23026, "")
                .path("passiveobject/character/mage/animation/icefireexplosion.ani")
                .target(i)
                .at(0., 0., 5.)
                .rate(1.)
                .life(408.);
            out.push(Command::Schedule(w.now() + 6., vec![ice.into()]));
        }
        return;
    }
    if signal != Signal::Update {
        return;
    }
    if t.value("frostHit") > 0. {
        out.push(Command::Position([
            t.value("frostX"),
            t.value("frostY"),
            t.value("frostZ"),
        ]));
        return;
    }
    let pitch = t.value("pitch");
    let vz: f64 = if pitch < 0. {
        0.4
    } else if pitch > 0. {
        -0.3
    } else {
        0.
    };
    let p = t.from;
    let age = t.elapsed;
    let first = (vz + (vz * vz + 0.002 * p.z).sqrt()) * 1000.;
    // Downward shots pause once more on the first landing. Every hop
    // after that uses the same 86 ms rest and 600 ms parabolic flight.
    let rest = if pitch > 0. { 172. } else { 86. };
    let mut q = p;
    if age < first {
        q.x += 0.2 * age * f64::from(p.dir);
        q.z += age * (vz - 0.0005 * age);
    } else {
        let elapsed = (age - first - rest).max(0.);
        let hops = (elapsed / 686.).floor();
        let u = (elapsed % 686.).min(600.);
        q.x += 0.2 * (first + 600. * hops + u) * f64::from(p.dir);
        q.z = u * (0.3 - 0.0005 * u);
        let bounce = 1. + ((elapsed + 86.) / 686.).floor();
        if bounce > t.value("frostBounce") {
            out.push(Command::Local("frostBounce", bounce));
            out.push(Command::EffectAt(q, fx("jumpeffect", 320., t.stage.scale)));
        }
    }
    let end = !(175.0..1392.).contains(&q.x);
    q.x = q.x.clamp(175., 1392.);
    out.push(Command::Position([q.x, q.y, q.z]));
    if end {
        out.extend([
            Command::EffectAt(q, fx("disappear", 401., t.stage.scale)),
            Command::Next,
        ]);
    }
}
