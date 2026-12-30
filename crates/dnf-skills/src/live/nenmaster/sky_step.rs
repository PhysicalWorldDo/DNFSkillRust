//! The rush crosses the wind marker before returning to it. Freeze the
//! first overlap center in world coordinates instead of following the actor.
use super::*;

pub(in crate::live) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [_, rush, _, _] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let ([strike], [wind]) = (rush.attacks.as_mut_slice(), rush.fx.as_mut_slice()) else {
        return Err("invalidRule");
    };
    rush.ms = Some(241.);
    rush.travel = [
        (0., 0.),
        (5., 0.),
        (6., 85.),
        (12., 85.),
        (19., 255.),
        (35., 390.),
        (50., 510.),
        (92., 532.),
        (214., 539.),
        (241., 539.),
    ]
    .map(|(at, x)| (at, [x, 0., 0.]))
    .into();
    strike.at = 6.;
    strike.pause = 10.;
    wind.at = 16.;
    wind.follow = false;
    wind.pos = [0., 0., 70.];
    Ok(())
}

pub(in crate::live) fn anchor(t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    let dir = f64::from(t.from.dir);
    let hit = t.value("stepContact") != 0.;
    let x = if hit {
        t.value("stepX")
    } else {
        t.from.x + dir * 255.
    };
    match signal {
        Signal::Contact(_) if !hit && t.elapsed < 16. => {
            out.extend([
                Command::Local("stepX", t.impact[0].floor()),
                Command::Local("stepContact", 1.),
            ]);
            // The rear graze freezes twice but records one accepted hit.
            if (t.impact[0] - t.from.x) * dir < 0. {
                out.push(Command::Pause(20.));
            }
        }
        Signal::Update => {
            for op in out {
                if let Command::Effect(fx) = op {
                    *op = Command::EffectAt(Pose { x, ..t.from }, fx.clone());
                }
            }
        }
        Signal::Travel if hit && t.elapsed > 50. => {
            let u = ((t.elapsed - 50.) / (t.limit - 50.)).min(1.);
            let far = t.from.x + 510. * dir;
            let end = x + 96. * dir;
            out.push(Command::Position([
                end + (far - end) * (1. - u).powi(2),
                t.from.y,
                0.,
            ]));
        }
        Signal::Exit => out.push(Command::Position([x, t.from.y, 30.])),
        _ => {}
    }
}
