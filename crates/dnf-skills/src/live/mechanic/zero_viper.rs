//! EX-S Zero. Laser registration and its accepted hits are distinct.
use super::*;

pub(super) fn deploy(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let r = p.request;
    let (x, y, life) = match r.variant {
        0 => (100., 10., 6220.),
        1 => (80., -10., 1720.),
        2 => (
            100.,
            10.,
            if w.targets().is_empty() {
                15240.
            } else {
                4440.
            },
        ),
        _ => return Err("invalidRule"),
    };
    let mut turret = deployment(w, r, 60062, life)?.at(x, y, 0.);
    turret.stage.name = "mechanicZero".into();
    for op in p.autonomous.drain(..) {
        let Command::Schedule(at, mut ops) = op else {
            return Err("invalidRule");
        };
        let Some(Command::Spawn(mut shot)) = ops.pop() else {
            return Err("invalidRule");
        };
        if !ops.is_empty() {
            return Err("invalidRule");
        }
        shot.origin = None;
        match shot.id {
            // The child is created only for an actual receiver.
            30582 => continue,
            20111 => shot
                .stage
                .cues
                .push((When::Enter, Command::Trigger("zeroBeam"))),
            22016 | 109127764 => {}
            _ => return Err("invalidRule"),
        }
        turret = turret.on(When::Time(at - w.now() - 782.), Command::Spawn(shot));
    }
    p.autonomous
        .push(Command::Schedule(w.now() + 782., vec![turret.into()]));
    Ok(())
}

pub(in crate::live) fn laser(w: &World, t: &Track, out: &mut Vec<Command>) {
    let p = t.pose;
    let beam = bounds(
        [0., -10., -12., 1150., 20., 24.],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    for (i, b) in w.targets().iter().enumerate() {
        let q = b.pose;
        if b.hp <= 0
            || b.mode == "immune"
            || !dnf_sim::control::overlaps(
                beam,
                bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
            )
        {
            continue;
        }
        let mut origin = p;
        origin.x -= f64::from(p.dir) * if t.variant() == 1 { 90. } else { 50. };
        origin.y -= 2.;
        origin.z = 0.;
        let hit = Spawn::new(30582, "")
            .from(origin)
            .hide()
            .life(8.)
            .strike(Strike::new(-1, "").pause(0.).then(Command::Finish))
            .lock(i);
        out.push(hit.into());
    }
}

pub(in crate::live) fn aim(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.variant() != 2 || out.is_empty() {
        return;
    }
    let p = t.pose;
    let distance = |q: Pose| (q.x - p.x).hypot(q.y - p.y);
    let target = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0 && b.mode != "immune" && distance(b.pose) <= 1150.)
        .min_by(|a, b| distance(a.pose).total_cmp(&distance(b.pose)));
    out.retain_mut(|cmd| {
        if let Command::Spawn(s) = cmd
            && s.id == 109127764
        {
            let Some(b) = target else { return false };
            s.offset = [(b.pose.x - p.x) * f64::from(p.dir), b.pose.y - p.y, 0.];
        }
        true
    });
}
