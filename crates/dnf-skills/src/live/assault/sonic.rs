//! Sonic Collide acquires a target before it spends the cast.
use super::*;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let from = w.actor().pose;
    let target = w
        .targets()
        .iter()
        .filter(|q| {
            q.hp > 0
                && q.mode != "immune"
                && (q.pose.x - from.x).abs() <= 450.
                && (q.pose.y - from.y).abs() <= 150.
        })
        .max_by_key(|q| {
            (
                q.hp,
                std::cmp::Reverse((q.pose.x - from.x).hypot(q.pose.y - from.y) as u32),
            )
        })
        .ok_or("noTarget")?
        .pose;
    let dir = if target.x < from.x { -1 } else { 1 };
    let side = f64::from(dir);
    let [jump, dive, _, _] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    for phase in [&mut *jump, &mut *dive] {
        phase.cues.extend([
            (When::Enter, Command::Face(dir)),
            (When::Enter, Command::Local("sonicDir", side)),
            (When::Enter, Command::Local("sonicX", target.x)),
            (When::Enter, Command::Local("sonicY", target.y + 1.)),
        ]);
    }
    // Explosion clocks belong to missiles. A long flight can span the
    // jump/dive boundary without changing the actor's stage durations.
    let mut bursts = Vec::new();
    for phase in [&mut *jump, &mut *dive] {
        phase.cues.retain(|(_, op)| {
            if let Command::Spawn(b) = op
                && b.id == 109079656
            {
                bursts.push(b.clone());
                return false;
            }
            !matches!(op, Command::Effect(fx) if fx.name.ends_with("/misslesmoke_00.ani"))
        });
    }
    if bursts.len() != 4 {
        return Err("invalidRule");
    }
    // At the firing frame the caster has retreated by about 102 px.
    let launch = dnf_sim::world::edge(from.x - 102. * side);
    let flight = ((target.x - launch).abs() / 1.2)
        .max((target.y - from.y).abs() * 3.2)
        .floor()
        .max(1.);
    let missiles = jump.cues.iter_mut().filter_map(|(_, op)| match op {
        Command::Spawn(m) if m.id == 109079655 => Some(m),
        _ => None,
    });
    // Stable spread from one practice volley, local to the new target.
    let spread = [
        (-77., 1., 108.),
        (-45., 1., 24.),
        (2., 1., 71.),
        (56., -1., 0.),
    ];
    for (i, ((m, mut b), (x, y, z))) in missiles.zip(bursts).zip(spread).enumerate() {
        let ms = flight + 50. * i as f64;
        let end = [
            (target.x - launch) * side + x - m.offset[0],
            target.y - from.y + y - m.offset[1],
            target.z + z - 184. - m.offset[2],
        ];
        let (span, old) = *m.waypoints.last().ok_or("invalidRule")?;
        for (time, point) in &mut m.waypoints {
            let u = *time / span;
            *time = u * ms;
            for j in 0..3 {
                point[j] += u * (end[j] - old[j]);
            }
        }
        m.stage.duration = Some(ms);
        let mut smoke =
            Effect::new("character/gunner/effect/animation/soniccollide/misslesmoke_00.ani")
                .rate(1.);
        smoke.life = Some(601.);
        let mut at = 2.;
        while at < ms {
            m.stage
                .cues
                .push((When::Time(at), Command::Effect(smoke.clone())));
            at += 82.;
        }
        b.offset = [0.; 3];
        if i == 0 {
            b.stage
                .cues
                .push((When::Enter, Command::Local("sonicLead", 1.)));
        }
        m.stage.cues.push((When::Exit, Command::Spawn(b)));
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.object == Some(109079656)
        && t.value("sonicLead") > 0.
        && t.count == 1
        && matches!(signal, Signal::Contact(_))
    {
        charge(w, t, out);
    }
    if t.origin.entity != 0 || signal != Signal::Travel || t.index > 1 {
        return;
    }
    let dir = t.value("sonicDir");
    let x = t.value("sonicX");
    let y = t.value("sonicY");
    if t.index == 0 && t.elapsed < t.limit - 1.5 {
        if let Some(Command::Position(pos)) = out.last_mut() {
            pos[0] = t.from.x + (pos[0] - t.from.x) * dir * f64::from(t.from.dir);
        }
        return;
    }
    let pos = if t.index == 1 && t.elapsed >= t.limit - 1.5 {
        [x - 60. * dir, y, 0.]
    } else {
        [
            x - 600. * dir,
            y,
            if t.index == 1 && t.elapsed >= 347. {
                320.
            } else {
                50.
            },
        ]
    };
    out.push(Command::Position(pos));
}
