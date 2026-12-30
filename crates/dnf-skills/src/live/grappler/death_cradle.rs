//! Death Cradle. The short descent confirms the target without a
//! damage event. The following wave owns the single settlement.
use super::*;

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let p = w.actor().pose;
    let air = w
        .active()
        .is_some_and(|t| t.stage.name == "airWalkJump" && p.z > 0.);
    plan.interrupt = w
        .active()
        .is_some_and(|t| t.stage.name == "grapplerBasic" && t.frame == 1);
    let near = |dir: i32| {
        w.targets().iter().any(|b| {
            let d = (b.pose.x - p.x) * dir as f64;
            b.hp > 0 && (b.pose.y - p.y).abs() < 55. && (0.0..=170.).contains(&d)
        })
    };
    let front = near(p.dir);
    if plan.request.variant == 1 {
        // The first turn faces back. Only a rear target delays it.
        if near(-p.dir) {
            plan.stages[0]
                .cues
                .push((When::Time(9.), Command::Pause(50.)));
        }
        plan.stages[1].travel = Travel::Stay;
        return Ok(());
    }
    plan.air = air;
    plan.interrupt |= air;
    let high = plan.request.variant == 2 && front;
    let caught = front || air && near(-p.dir);
    let start = &mut plan.stages[0];
    if air {
        start.duration = Some(340.);
        start.motion = "character/fighter/animation/suplexcycloneexnewreadyjump_body.ani".into();
    }
    for (key, value) in [("highArc", high), ("airStart", air), ("caught", caught)] {
        start
            .cues
            .push((When::Enter, Command::Local(key, f64::from(value))));
    }
    let down = &mut plan.stages[1];
    down.duration = Some(if high {
        60.
    } else if caught {
        12.
    } else if air {
        84.
    } else {
        75.
    });
    let fall = &mut plan.stages[3];
    let fall_time = if high {
        462.
    } else if !caught {
        218.
    } else if air {
        452.
    } else {
        428.
    };
    // Keep the offset to the first falling frame in the animation clock.
    if let Some(ms) = &mut fall.duration {
        *ms += fall_time - 429.;
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let high = t.value("highArc") > 0.;
    let air = t.value("airStart") > 0.;
    let caught = t.value("caught") > 0.;
    if s == Signal::Update && t.index == 2 {
        for cmd in out {
            if let Command::Spawn(o) = cmd
                && o.id == 26682
            {
                o.offset[2] = if caught { -14. } else { -t.pose.z };
            }
        }
        return;
    }
    if s != Signal::Travel {
        return;
    }
    let p = t.from;
    let dir = p.dir as f64;
    let u = t.fraction();
    let ease = |f: f64| 1. - (1. - f).powi(2);
    let (x, y, z) = match (t.variant(), t.index) {
        (1, 1) => {
            let f = ((t.elapsed - 90.) / 978.).clamp(0., 1.);
            (
                p.x - dir * (147. * f).round(),
                p.y,
                86. * (1. - f) + 468. * f * (1. - f),
            )
        }
        (1, _) => return,
        (_, 0) if high => (
            p.x + dir * (30. * ease(u)).round(),
            p.y,
            p.z + (272. - p.z) * ease(u),
        ),
        (_, 0) if air => (
            p.x + dir * (22. * ease(u)).round(),
            p.y,
            p.z + (166. - p.z) * u,
        ),
        (_, 0) => return,
        (_, 1) => {
            let (dx, height) = if high {
                (0., 162.)
            } else if caught && air {
                (7., 152.)
            } else if caught {
                (7., 132.)
            } else {
                (75., 0.)
            };
            (p.x + dir * (dx * u).round(), p.y, p.z + (height - p.z) * u)
        }
        (_, 2) => (p.x, p.y, p.z + 60. * ease((t.elapsed / 255.).min(1.))),
        (_, 3) => {
            if w.x_axis() != 0 && w.x_axis() != t.pose.dir {
                out.push(Command::Face(w.x_axis()));
            }
            let start = t.frame_start(t.stage.start_frame);
            let f = ((t.elapsed - start) / (t.limit - start)).clamp(0., 1.);
            (
                t.pose.x + w.x_axis() as f64 * w.dt() * 0.20,
                t.pose.y + w.y_axis() as f64 * w.dt() * 0.085,
                (p.z * (1. - f * f)).round(),
            )
        }
        _ => return,
    };
    out.push(Command::Position([x, y, z]));
}
