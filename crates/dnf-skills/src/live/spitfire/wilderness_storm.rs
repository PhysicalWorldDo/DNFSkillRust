//! Wilderness Storm. The crosshair belongs to the current cast and the
//! three damage objects all use its last position, including on early fire.
use super::*;

const SIGHT: u32 = 109064088;

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    let [aim, _] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    for (_, op) in &mut aim.cues {
        if let Command::Spawn(sight) = op
            && sight.id == SIGHT
        {
            sight.waypoints.clear();
            sight.velocity = [0.; 3];
            sight.offset = [270., 0., 64.];
            for (_, op) in &mut sight.stage.cues {
                if let Command::Effect(fx) = op {
                    fx.bound = true;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.object == Some(SIGHT) && signal == Signal::Update {
        let Some(actor) = w.active().filter(|a| a.origin.cast == t.origin.cast) else {
            out.push(Command::Finish);
            return;
        };
        let moving = actor.index == 0 && actor.value("committed") == 0.;
        let dt = if moving { w.dt() / 1000. } else { 0. };
        let center = actor.pose;
        let dx = (t.value("dx") + 800. * dt * f64::from(w.x_axis()))
            .clamp(center.x - 600. - t.from.x, center.x + 600. - t.from.x);
        let dy = (t.value("dy") + 400. * dt * f64::from(w.y_axis()))
            .clamp(100. - t.from.y, 410. - t.from.y);
        out.extend([
            Command::Local("dx", dx),
            Command::Local("dy", dy),
            Command::Position([t.from.x + dx, t.from.y + dy, t.from.z]),
        ]);
        return;
    }
    if t.origin.entity != 0 {
        return;
    }
    if t.index == 0 {
        if let Signal::Button("A" | "Z" | "X") = signal {
            // Confirmation is sampled by the action update. A press and
            // release between two updates does not skip the aiming loop.
            out.push(Command::Local("confirm", 1.));
        }
        if signal != Signal::Update || t.elapsed < 1200. || t.value("committed") != 0. {
            return;
        }
        let confirmed = t.value("confirm") != 0. && (w.held("A") || w.held("Z") || w.held("X"));
        if confirmed || w.now() - t.start >= 2200. {
            out.extend([
                Command::Local("committed", 1.),
                Command::Seek(16),
                Command::Limit(t.frame_start(16) + 120.),
            ]);
        } else {
            out.push(Command::HoldPose);
        }
    } else if signal == Signal::Update && !out.is_empty() {
        let Some(marker) = w
            .objects()
            .iter()
            .map(|o| &o.track)
            .find(|m| m.origin.cast == t.origin.cast && m.object == Some(SIGHT))
        else {
            return;
        };
        let q = marker.pose;
        for op in out {
            if let Command::Spawn(unit) = op
                && matches!(unit.id, 109064023 | 109064026 | 109064027)
            {
                unit.waypoints.clear();
                unit.velocity = [0.; 3];
                unit.offset = [
                    (q.x - t.pose.x) * f64::from(t.pose.dir),
                    q.y - t.pose.y,
                    q.z - t.pose.z,
                ];
            }
        }
    }
}
