//! The passive device places two robots. They acquire and retire
//! separately, including when they must turn back towards the target.
use super::*;
pub(super) fn deploy(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if !p.stages.is_empty() || p.autonomous.is_empty() {
        return Err("invalidRule");
    }
    let actor = w.actor().pose;
    let mut pair = Vec::new();
    for (second, y) in [(0., -10.), (1., 30.)] {
        let mut rx = Spawn::new(60002, "")
            .from(actor)
            .at(100., y, 0.)
            .life(7000.)
            .hide()
            .on(When::Enter, Command::Local("second", second));
        rx.stage.summon = true;
        rx.stage.name = "mechanicRX".into();
        pair.push(rx.into());
    }
    p.autonomous = vec![Command::Schedule(w.now() + 382., pair)];
    Ok(())
}

pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    let mut p = t.previous;
    if t.value("armed") > 0. {
        out.push(Command::Position([p.x, p.y, 0.]));
        return;
    }
    let dist = |b: Pose| (b.x - p.x).hypot(b.y - p.y);
    let Some(target) = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0 && b.mode != "immune")
        .min_by(|a, b| dist(a.pose).total_cmp(&dist(b.pose)))
    else {
        out.push(Command::Position([p.x, p.y, 0.]));
        return;
    };
    let goal = target.pose;
    let rear = (goal.x - t.from.x) * f64::from(t.from.dir) < -50.;
    let second = t.value("second") > 0.;
    // Independent observed delays from a complete two-robot deployment.
    // A delay cannot trigger an explosion until the robot is close enough.
    let fuse = match (rear, second) {
        (false, false) => 165.,
        (false, true) => 1170.,
        (true, false) => 1670.,
        (true, true) => 2120.,
    };
    let d = dist(goal);
    let u = (w.dt() * 0.135 / d.max(0.001)).min(1.);
    p.x += (goal.x - p.x) * u;
    p.y += (goal.y - p.y) * u;
    if goal.x != p.x {
        p.dir = if goal.x > p.x { 1 } else { -1 };
    }
    out.extend([Command::Position([p.x, p.y, 0.]), Command::Face(p.dir)]);
    if age < fuse || d > 60. {
        return;
    }
    let Some(s) = six_profession_catalog().find(t.request().key) else {
        return;
    };
    let Some(device) = rule(s, t.variant()).ok().and_then(|c| c.delegated.as_ref()) else {
        return;
    };
    let i = usize::from(second);
    let mut blast = device.objects[i].spawn(w, 0, i, None, false);
    blast.origin = Some(p);
    blast.offset = [40., 0., 20.];
    let mut body = Effect::new("monster/gunner/robot/rx78_ani/boom.ani")
        .rate(1.)
        .depth(if p.y < goal.y { -1 } else { 1 });
    body.sync_frame = Some((4, 0.));
    body.life = Some(290.);
    out.extend([
        Command::Local("armed", 1.),
        Command::Limit(t.elapsed + 698.),
        Command::EffectAt(p, body),
        Command::Schedule(w.now() + 290., vec![blast.into()]),
    ]);
}
