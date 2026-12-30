//! Plasma Booster VP2. The moving circle has no frame attack box.
//! The field discharges on nearby targets, even behind the caster.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/plasmaboost/vp/plasmaboostcp";

pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let ms = w.now() - t.start;
    if ms < 667. {
        return;
    }
    if t.stage.motion.ends_with("circleend_00.ani") {
        out.push(Command::Position([t.previous.x, t.previous.y, 0.]));
        return;
    }
    let x = t.from.x + f64::from(t.from.dir) * ((ms - 667.) * 0.04).min(100.);
    let y = t.from.y;
    out.push(Command::Position([x, y, 0.]));
    if t.stage.motion.ends_with("circlestart_00.ani") {
        out.extend([
            Command::ObjectMotion(format!("{DIR}circleloop_00.ani"), 1.),
            Command::Limit(3400.),
        ]);
        return;
    }
    let n = t.value("pulse") as usize;
    let hits = t.value("discharges");
    // The initial five contacts overlap their stops. Later hits delay
    // the end of the field by 50 ms each. Keep travel on the wall clock.
    let extension = if hits > 0. {
        85. + 50. * (hits - 5.).max(0.)
    } else {
        0.
    };
    if hits >= 20. || ms >= 2505. + extension {
        out.extend([
            Command::Close,
            Command::ObjectMotion(format!("{DIR}circleend_00.ani"), 1.),
            Command::Limit(if hits >= 20. { 585. } else { 540. }),
        ]);
        return;
    }
    if t.elapsed >= t.motion.clock.duration_ms {
        out.push(Command::LoopClip);
    }
    let due = if n < 5 {
        671. + 4. * n as f64
    } else {
        823. + 176. * (n - 5) as f64
    };
    if n >= 20 || ms < due {
        return;
    }
    out.push(Command::Local("pulse", (n + 1) as f64));
    // At 300 px the rear bag is still in range through the seventh
    // pulse (313 px), but outside by the eighth (320 px).
    let distance = |p: Pose| (p.x - x).hypot(p.y - y);
    let Some((i, b)) = w
        .targets()
        .iter()
        .enumerate()
        .filter(|(_, b)| b.hp > 0 && b.mode != "immune" && distance(b.pose) <= 315.)
        .min_by(|(_, a), (_, b)| distance(a.pose).total_cmp(&distance(b.pose)))
    else {
        return;
    };
    let mut hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/plasmaboostrangeattackvp.atk",
        "",
    )
    .pause(0.);
    hit.direct = Some(i);
    out.extend([
        Command::Clear,
        Command::Install(hit),
        Command::Local("discharges", hits + 1.),
    ]);
    let letter = ["c", "b", "a"][n % 3];
    for (layer, depth) in [(letter, 1), ("bottom", 2)] {
        out.push(Command::EffectAt(
            b.pose,
            Effect::new(format!("{DIR}attack{layer}_00.ani"))
                .depth(depth)
                .rate(1.),
        ));
    }
}
