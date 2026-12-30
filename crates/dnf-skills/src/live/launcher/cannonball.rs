//! Cannonball. The projectile tests overlap and registers a separate
//! explosion either there or at the end of its 200 ms flight.
use super::*;
pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let [_, _, _, fire, _, _] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let Some(b) = fire.cues.iter_mut().find_map(|(_, op)| match op {
        Command::Spawn(b) if b.id == 22238 => Some(b),
        _ => None,
    }) else {
        return Err("invalidRule");
    };
    if w.y_axis() > 0 {
        fire.motion = "character/gunner/animation/attack2shootdown.ani".into();
        b.offset = [146., 0., 56.];
    }
    b.stage = Stage::new("passiveobject/character/gunner/animation/cannonball/fullcharge.ani")
        .named("launcherCannonball")
        .ms(220.);
    b.waypoints.clear();
    b.velocity = [1060., 0., 0.];
    Ok(())
}
pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let p = t.pose;
    let area = bounds(
        [-60., -30., -60., 120., 60., 120.],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    if t.elapsed < 200.
        && !w.targets().iter().any(|b| {
            let q = b.pose;
            b.hp > 0
                && b.mode != "immune"
                && dnf_sim::control::overlaps(
                    area,
                    bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
                )
        })
    {
        return;
    }
    let blast = Spawn::new(22239, "")
        .from(p)
        .path("passiveobject/common/animation/noneexplosioncb.ani")
        .life(404.)
        .strike(
            Strike::new(-1, "")
                .area([-97.5, -67.5, -75., 195., 135., 150.])
                .pause(0.),
        );
    out.extend([blast.into(), Command::Finish]);
}
