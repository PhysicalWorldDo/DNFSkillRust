//! Spin time excludes contact pauses. The subsequent jump starts at the
//! current height, including when C cancels a hit before the freeze expires.
use super::*;

pub(in crate::live) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let mut free = cast.empty.take().ok_or("invalidRule")?;
    let [spin, fall, land] = free.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    if spin.attacks.len() != 4 || spin.fx.len() != 2 {
        return Err("invalidRule");
    }
    for strike in &mut spin.attacks {
        strike.pause = 85.;
    }
    fall.frame = 1;
    land.frame = 13;
    cast.stages = free.stages;
    Ok(())
}

pub(in crate::live) fn prepare(w: &World, p: &mut Plan) {
    p.air = true;
    p.interrupt = w.actor().pose.z > 0.
        && w.active()
            .is_some_and(|t| t.skill() == 0 && t.stage.name == "airWalkJump");
    for (when, op) in &mut p.stages[0].cues {
        if let Command::Effect(fx) = op {
            *when = When::Enter;
            fx.group = Some(58);
            fx.bound = true;
            fx.hold_last = true;
            fx.life = None;
        }
    }
    // End on contact with the ground, independently of Jump.ani seeks.
    p.stages[1].duration = None;
    for stage in &mut p.stages {
        stage.travel = Travel::Stay;
        stage.arc = None;
    }
}

pub(in crate::live) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    match (t.index, signal) {
        (0, Signal::Button("jump")) => {
            out.extend([
                Command::ClearLayers(Some(58)),
                Command::Pause(0.),
                Command::Close,
                Command::Local("cancelSpin", 1.),
                Command::Next,
            ]);
        }
        (0, Signal::Travel) if t.value("cancelSpin") == 0. => {
            let dx = (250. * t.rate * t.elapsed.min(t.limit) / 1000.).round();
            let dy = 50. * t.rate * f64::from(w.y_axis()) * w.dt() / 1000.;
            out.push(Command::Position([
                t.from.x + f64::from(t.from.dir) * dx,
                t.pose.y + dy,
                t.from.z.max(30.),
            ]));
        }
        (1, Signal::Travel) => {
            let sec = (w.now() - t.start) / 1000.;
            let z = t.from.z + (80. - 825. * sec) * sec;
            out.push(Command::Position([t.from.x, t.from.y, z.round().max(0.)]));
            if z <= 0. {
                out.push(Command::Next);
            } else if sec * 1650. >= 80. && t.frame < 7 {
                out.push(Command::Seek(7));
            }
        }
        _ => {}
    }
}
