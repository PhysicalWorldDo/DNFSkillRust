//! Twinkle Smash. The wave and the extra Super Chaser hit belong to
//! different skills and only the former can touch room props.
use super::*;

fn stored(w: &World) -> usize {
    usize::from(resident(w))
        + w.objects()
            .iter()
            .filter(|o| stored_chaser(&o.track))
            .count()
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if p.request.variant != 0 {
        p.interrupt = w.active().is_some_and(|a| {
            a.stage.name == "battleMageBasic"
                && a.index == 1
                && a.frame == 4
                && !a.first_contact.is_empty()
        });
    }
    if p.request.variant != 2 {
        let [_, swing] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        for (when, op) in &mut swing.cues {
            if let Command::Effect(fx) = op
                && fx.name.ends_with("smashaftereffect_07.ani")
            {
                *when = When::Exit;
            }
        }
        return Ok(());
    }
    p.cost.cooldown = 60000.;
    let [_, gather, _] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let count = stored(w).clamp(2, 9);
    let scale = 1.32 * (1. + 0.05 * (count - 2) as f64);
    for (_, op) in &mut gather.cues {
        if let Command::Spawn(ball) = op
            && ball.id == 109128983
        {
            ball.stage.scale = scale;
            for (_, op) in &mut ball.stage.cues {
                if let Command::Effect(fx) = op {
                    fx.scale = scale;
                }
            }
        }
    }
    gather
        .cues
        .push((When::Time(99.), Command::Trigger("fuseChasers")));
    Ok(())
}

pub(super) fn fusion(w: &World, i: usize) -> Option<Pose> {
    let actor = w.active()?;
    if actor.skill() != 117 || actor.variant() != 2 || actor.index > 1 || i >= 9 {
        return None;
    }
    let n = stored(w).clamp(2, 9);
    let p = actor.pose;
    let (dx, dy, dz) = FORMATION[i];
    let spoke = if n == 3 { [0, 2, 1][i.min(2)] } else { i };
    let angle = std::f64::consts::TAU * (spoke as f64 + 0.5) / n as f64;
    let radial = if n == 2 {
        if i == 0 { -40. } else { 40. }
    } else {
        -80. * angle.cos()
    };
    let height = if n == 2 {
        if i == 0 { 70. } else { -70. }
    } else {
        80. * angle.sin()
    };
    let u = (actor.elapsed / 221.).min(1.).powi(2);
    let (x, y, z) = if actor.index == 0 {
        (
            (140. + radial + dx) * u - dx,
            dy * (1. - u),
            dz + (70. + height - dz) * u,
        )
    } else {
        let remain = 1. - (actor.elapsed / 99.).min(1.).powi(2);
        (140. + radial * remain, 0., 70. + height * remain)
    };
    Some(Pose {
        x: p.x + x * f64::from(p.dir),
        y: p.y + y,
        z: z.max(0.),
        ..p
    })
}

pub(super) fn spend(w: &World, n: usize, out: &mut Vec<Command>) {
    out.push(Command::Set("spentResident", 1.));
    for o in w
        .objects()
        .iter()
        .filter(|o| stored_chaser(&o.track))
        .take(n - usize::from(resident(w)))
    {
        out.push(Command::RemoveEntity(o.track.origin.entity));
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object == Some(30582) && matches!(s, Signal::Contact(_)) {
        store_chasers(w, t, 1, out);
    }
    if t.origin.entity == 0 {
        match s {
            Signal::Enter if t.variant() == 2 && t.index == 0 => {
                store_chasers(w, t, 2usize.saturating_sub(stored(w)), out)
            }
            Signal::Trigger("fuseChasers") => spend(w, 9, out),
            Signal::Contact(_) if t.variant() == 1 && t.count == 1 => {
                spend(w, 1, out);
                out.extend([Command::Cooldown(13, 0.), Command::Trigger("replaceChaser")]);
            }
            Signal::Trigger("replaceChaser") | Signal::Contact(_) => store_chasers(w, t, 1, out),
            _ => {}
        }
    }
    if t.object != Some(109128983) {
        return;
    }
    if s == Signal::Update && t.elapsed >= 80. && t.value("superCheck") == 0. {
        out.push(Command::Local("superCheck", 1.));
        if w.cooldown(123) == 0. {
            out.extend([
                Command::Local("superChaser", 1.),
                Command::Cooldown(123, 8000.),
            ]);
        }
    }
    if s == Signal::Update
        && out.iter().any(|op| matches!(op, Command::Install(_)))
        && t.value("quasarProp") == 0.
        && overlaps_prop(t, [-364., -100., -240., 728., 200., 480.])
    {
        out.extend([Command::Local("quasarProp", 1.), Command::Pause(50.)]);
        store_chasers(w, t, 1, out);
    }
    if let Signal::Contact(i) = s {
        store_chasers(w, t, 1, out);
        if t.value("superChaser") != 0. {
            let mut source = t.request();
            source.key.id = 123;
            source.level = 43;
            source.variant = 0;
            let child = Spawn::new(30582, "")
                .source(source)
                .from(w.actor().pose)
                .hide()
                .life(12.)
                .strike(Strike::new(-1, "").pause(0.))
                .lock(i);
            out.push(Command::Schedule(w.now() + 4., vec![child.into()]));
        }
    }
}
