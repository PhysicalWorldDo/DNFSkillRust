use dnf_sim::{rule::Command, world::World};

/// Pull free targets towards a point, using independent X and lane velocities.
pub(crate) fn gather(w: &World, ops: &mut Vec<Command>, x: f64, y: f64, radius: f64, speed: f64) {
    let d = speed * w.dt() / 1000.;
    for (i, t) in w.targets().iter().enumerate() {
        let p = t.pose;
        if t.hp <= 0
            || t.fixed
            || t.mode == "immune"
            || t.control_immune
            || (p.x - x).abs() > radius
            || (p.y - y).abs() > radius * 0.5
        {
            continue;
        }
        ops.push(Command::MoveTarget(
            i,
            [
                p.x + (x - p.x).clamp(-d, d),
                p.y + (y - p.y).clamp(-d * 0.5, d * 0.5),
                p.z,
            ],
        ));
    }
}

pub(crate) fn strongest(w: &World, range: f64) -> Option<usize> {
    strongest_in_reach(w, range, 30.)
}

pub(crate) fn strongest_in_reach(w: &World, range: f64, behind: f64) -> Option<usize> {
    let p = w.actor().pose;
    w.targets()
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.hp > 0
                && (t.pose.x - p.x) * p.dir as f64 >= -behind
                && (t.pose.x - p.x).abs() <= range
                && (t.pose.y - p.y).abs() <= 120.
        })
        .max_by_key(|(i, t)| (t.start_hp, std::cmp::Reverse(*i)))
        .map(|(i, _)| i)
}
