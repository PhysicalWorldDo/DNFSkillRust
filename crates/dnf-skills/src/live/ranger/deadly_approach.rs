//! Deadly Approach. The actor turns at the top, but the three shots
//! resolve against their own expanding volumes after release.
use super::*;

pub(super) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [_, air, _, _] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    if !air.turn || air.objects.len() != 3 {
        return Err("invalidRule");
    }
    for round in &mut air.objects {
        let [hit] = round.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if round.id != 25813 || hit.windows.len() != 5 {
            return Err("invalidRule");
        }
        // The old windows included a first-frame hit stop. On a rear
        // shot the first overlap can instead occur at frame 2 or 3.
        hit.pause = 40.;
        hit.at = 0.;
        hit.end = Some(245.);
        for ((at, _), start) in hit.windows.iter_mut().zip([0., 64., 124., 164., 204.]) {
            *at = start;
        }
        round.layer.ms = Some(403.);
        round.velocity = [0.; 3];
        round.path = vec![(0., [0.; 3]), (4., [3., 0., 0.]), (403., [3., 0., 0.])];
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Enter if t.index == 0 => {
            // Only the launch speed changes. Air and fall remain fixed.
            let speed = if w.x_axis() == t.pose.dir { 930. } else { 600. };
            out.push(Command::Local("launchSpeed", speed));
        }
        Signal::Travel if t.index == 0 => {
            for op in out {
                if let Command::Position(p) = op {
                    p[0] = t.from.x + (p[0] - t.from.x) * t.value("launchSpeed") / 600.;
                }
            }
        }
        Signal::Exit if t.index == 3 && t.elapsed >= t.limit => {
            out.push(Command::Face(-t.pose.dir))
        }
        Signal::Button("linked" | "Z" | "jump" | "X") => {
            out.push(Command::Local("launchSpeed", t.value("launchSpeed")))
        }
        _ => {}
    }
}
