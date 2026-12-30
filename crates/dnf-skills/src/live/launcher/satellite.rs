//! Interlock Satellite. A single acquisition starts fifteen independent
//! target-bound hits. The cast has usually ended before the last round.
use super::*;
use dnf_sim::control::overlaps;

pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.elapsed < 120. {
        return;
    }
    let p = t.pose;
    let zone = bounds(
        [-168., -28., 0., 336., 56., 560.],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    for (i, target) in w.targets().iter().enumerate() {
        if t.targets.contains(&i) || target.hp <= 0 || target.mode == "immune" {
            continue;
        }
        let q = target.pose;
        if !overlaps(
            zone,
            bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
        ) {
            continue;
        }
        out.push(Command::Remember(i));
        for n in 1..=15 {
            let hit = Spawn::new(30582, "")
                .hide()
                .life(8.)
                .strike(Strike::new(-1, "").pause(0.))
                .lock(i);
            out.push(Command::Schedule(
                w.now() + 40. * n as f64,
                vec![hit.into()],
            ));
        }
    }
}
