//! FM-31 VP2. A round registers a separate explosion on contact.
use super::*;
const FLIGHT: &str = "passiveobject/character/gunner/animation/fm-31bullet/02_bullet_normal1.ani";

pub(super) fn prepare(plan: &mut Plan) -> Result<(), &'static str> {
    let [first, second, _] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    for (stage, name) in [(first, "fm31High"), (second, "fm31Low")] {
        let Some(b) = stage.cues.iter_mut().find_map(|(_, op)| match op {
            Command::Spawn(b) if b.id == 22298 && b.stage.motion == FLIGHT => Some(b),
            _ => None,
        }) else {
            return Err("invalidRule");
        };
        b.stage = Stage::new(FLIGHT).named(name).ms(1400.);
        b.waypoints.clear();
        b.velocity = [0.; 3];
    }
    Ok(())
}
pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let ms = w.now() - t.start;
    let x = (t.from.x + f64::from(t.from.dir) * ms).clamp(175., 1393.);
    let y = t.from.y;
    // The first round climbs 39 px over 334 ms, the second drops 4 px in 413 ms.
    let vz = if t.stage.name == "fm31High" {
        0.215 - 0.0003 * ms
    } else {
        -0.000024 * ms
    };
    let z = (t.from.z + ms * vz).round().max(0.);
    out.push(Command::Position([x, y, z]));
    let zone = bounds(
        [-19., -25., -46., 45., 50., 70.],
        VolumeOrigin::new(x, y, z, t.pose.dir),
    );
    let impact = w.targets().iter().any(|b| {
        let q = b.pose;
        b.hp > 0
            && b.mode != "immune"
            && dnf_sim::control::overlaps(
                zone,
                bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
            )
    });
    if !impact && z > 0. && x > 175. && x < 1393. {
        return;
    }
    let hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/fm-31explosion.atk",
        "",
    )
    .area([-234., -144., -180., 468., 288., 360.])
    .pause(0.);
    let mut blast = Spawn::new(22299, "")
        .path("passiveobject/common/animation/fireexplosion.ani")
        .life(402.)
        .strike(hit);
    blast.origin = Some(Pose { x, y, z, ..t.pose });
    out.extend([blast.into(), Command::Finish]);
}
