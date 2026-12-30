//! Meteor Assault. The room props can cause a pause and a chaser,
//! but do not receive a target's hit, status or damage.
use super::*;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let v = p.request.variant;
    if v == 1 || v == 2 {
        p.interrupt = w.active().is_some_and(|a| {
            a.stage.name == "battleMageBasic"
                && a.index == 1
                && a.frame == 4
                && !a.first_contact.is_empty()
        });
    }
    if v == 1 {
        return Ok(());
    }
    let [start, _, dash, back] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    start.cues.push((
        When::Enter,
        Command::Local("meteorOrigin", w.actor().pose.x),
    ));
    if v == 2 {
        dash.cues
            .push((When::Enter, Command::Set("spentResident", 1.)));
        for (when, op) in &mut dash.cues {
            if matches!(op,Command::Effect(fx) if fx.name.contains("/strengthhandstrike/explosion"))
            {
                *when = When::Contact;
            }
        }
        // Select the old chasers before the first contact creates another.
        let mut spent = 0;
        for unit in w
            .objects()
            .iter()
            .filter(|o| stored_chaser(&o.track))
            .take(3)
        {
            dash.cues
                .push((When::Enter, Command::RemoveEntity(unit.track.origin.entity)));
            spent += 1;
        }
        if spent >= 2 {
            dash.cues
                .push((When::Enter, Command::Local("meteorFast", 1.)));
        }
    }
    back.invincible = true;
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let projectile = t.object == Some(109049803);
    let dash = t.origin.entity == 0 && t.variant() != 1;
    if dash && s == Signal::Travel {
        let p = t.from;
        match t.index {
            2 => {
                let dt = t.elapsed.min(t.limit) * 0.001;
                let (speed, accel) = if t.value("meteorFast") > 0. {
                    (3900., -12700.)
                } else if t.variant() == 2 {
                    (3100., -4700.)
                } else {
                    (1700., -700.)
                };
                let dx = (speed + 0.5 * accel * dt) * dt * t.rate;
                out.push(Command::Position([p.x + dx * f64::from(p.dir), p.y, p.z]));
            }
            3 => {
                let u = t.fraction();
                let x = p.x + (t.value("meteorOrigin") - p.x) * u;
                out.push(Command::Position([x, p.y, 140. * u * (1. - u)]));
            }
            _ => {}
        }
    }
    if !projectile && !(dash && t.index == 2) {
        return;
    }
    if let Signal::Contact(i) = s {
        store_chasers(w, t, 1, out);
        if projectile {
            out.push(Command::Status(i, "overpower", 2500.));
        } else if t.variant() == 2 {
            // A rear hit catches only the near edge of the bag, so the
            // explosion is not necessarily centred on the target.
            let p = Pose {
                x: t.impact[0].floor(),
                y: t.impact[1].floor(),
                z: 60.,
                ..t.pose
            };
            for op in out.iter_mut() {
                if let Command::Effect(fx) = op
                    && fx.name.contains("/strengthhandstrike/explosion")
                {
                    *op = Command::EffectAt(p, fx.clone());
                }
            }
        }
    }
    if s != Signal::Update || t.value("meteorProp") > 0. {
        return;
    }
    // The last dash sample can touch a prop on the handoff to the
    // return, after the actor's ordinary hit window has closed.
    let Some(area) = t.strike().and_then(|s| s.box6) else {
        return;
    };
    if !overlaps_prop(t, area) {
        return;
    }
    out.push(Command::Local("meteorProp", 1.));
    store_chasers(w, t, 1, out);
    // A contact on the final update hands off immediately. The VP1
    // projectile continues to move even while its animation pauses.
    if dash && t.elapsed + w.dt() < t.limit {
        let pause = if t.variant() == 2 {
            50.
        } else if t.first_contact.is_empty() {
            110.
        } else {
            70.
        };
        out.push(Command::Pause(pause));
    }
}
