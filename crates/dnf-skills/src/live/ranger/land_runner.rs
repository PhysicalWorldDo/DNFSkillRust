//! RX-78. Only the placement, blast and removal have observed positions.
//! Integrate the intervening chase independently of the caster.
use super::*;

pub(in crate::live) fn place() -> Command {
    let mut rx = Spawn::new(60002, "").at(30., 0., 0.).life(7410.).hide();
    rx.stage.name = "rangerRX".into();
    rx.stage.summon = true;
    rx.into()
}

pub(in crate::live) fn update(w: &World, t: &Track, explosion: &Object, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    let mut p = t.previous;
    if t.value("exploded") > 0. {
        out.push(Command::Position([p.x, p.y, 0.]));
        return;
    }
    let nearest = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0)
        .map(|b| (b.pose, (b.pose.x - p.x).hypot(b.pose.y - p.y)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let mut detonate = age >= 7000.;
    let mut height = 30.;
    if let Some((goal, d)) = nearest {
        let mut fuse = t.value("fuse");
        let mut speed = t.value("speed");
        if fuse == 0. {
            let rear = (goal.x - p.x) * f64::from(p.dir) < 0.;
            let delayed = w.effect_samples::<1>()[0] >= 0.5;
            let start = match (rear, delayed) {
                (false, false) => 450.,
                (false, true) => 950.,
                (true, false) => 925.,
                (true, true) => 1450.,
            };
            fuse = age + start;
            speed = if !rear && !delayed { 0.145 } else { 0.08 };
            out.extend([
                Command::Local("speed", speed),
                Command::Local("fuse", fuse),
                Command::ConsumeSamples(1),
            ]);
        }
        if d > 0. {
            let u = (w.dt() * speed / d).min(1.);
            if goal.x != p.x {
                p.dir = if goal.x > p.x { 1 } else { -1 };
            }
            p.x += (goal.x - p.x) * u;
            p.y += (goal.y - p.y) * u;
        }
        if d <= 60. && age >= fuse {
            detonate = true;
            height = 20.;
        }
    } else {
        // Empty room, 477 px from placement to the seven-second timeout.
        p.x += f64::from(p.dir) * w.dt() * 477. / 7000.;
    }
    out.extend([Command::Position([p.x, p.y, 0.]), Command::Face(p.dir)]);
    if detonate {
        let mut blast = explosion.spawn(w, 0, 0, None, false);
        blast.offset = [0., 0., height];
        blast.face = Some(p.dir);
        blast.origin = Some(p);
        out.extend([
            Command::Local("exploded", 1.),
            Command::Limit(t.elapsed + 408.),
            blast.into(),
        ]);
    }
}
