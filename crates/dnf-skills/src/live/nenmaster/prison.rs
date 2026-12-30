//! The projectile probe is not a damage pulse. A collision or the end of
//! the flight starts the bead at its own position, with one shared entity.
use super::*;
use dnf_sim::control::overlaps;

fn touches(w: &World, t: &Track, flight: &Object) -> bool {
    let Some((_, fields)) = flight.attacks[0]
        .windows
        .iter()
        .rev()
        .find(|(at, _)| *at <= t.elapsed)
    else {
        return false;
    };
    let p = t.pose;
    let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
    w.targets().iter().any(|target| {
        let q = target.pose;
        let hurt = bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        target.hp > 0 && fields.iter().any(|&b| overlaps(bounds(b, origin), hurt))
    })
}

pub(in crate::live) fn advance(
    w: &World,
    t: &Track,
    flight: &Object,
    hit: &Object,
    out: &mut Vec<Command>,
) {
    let mut p = t.pose;
    let mut start = t.value("beadStart");
    let mut contact = t.value("beadContact") > 0.;
    let first = start == 0.;
    if first {
        contact = touches(w, t, flight);
        if !contact && t.elapsed < flight.motion_end.unwrap_or_default() {
            return;
        }
        start = t.elapsed;
        out.extend([
            Command::Local("beadStart", start),
            Command::Local("beadX", p.x),
            Command::Local("beadContact", f64::from(contact)),
            Command::Hide,
        ]);
    } else {
        p.x = t.value("beadX");
        out.push(Command::Position([p.x, p.y, p.z]));
    }
    let source = if contact { hit } else { flight };
    let switch = source.motion_end.unwrap_or_default();
    if first {
        out.push(Command::Limit(
            start + source.layer.ms.unwrap_or(t.limit) - switch,
        ));
    }
    let at = t.elapsed - start + switch;
    let prev = t.value("beadClock");
    out.push(Command::Local("beadClock", at));
    for layer in &source.fx {
        if prev < layer.at && layer.at <= at {
            out.push(layer.draw(None));
        }
    }
    // The bead's windows include the pauses already. Exclude the flight
    // detector and keep each independent pulse and the final explosion.
    let pulses = &source.attacks[1..];
    for a in pulses {
        if prev < a.at && a.at <= at {
            let mut strike = Strike::new(&a.slot, "").pause(0.);
            strike.stagger = a.stagger;
            if let Some(end) = a.end {
                strike.close = start + end - switch;
            }
            out.push(Command::Install(strike));
        }
    }
    update_windows_at(t, pulses, at, p, out);
}
