//! Satellite Beam. Sub-lasers can make first contact on a distant
//! target, but consume the same 150 ms pulse as the core.
use super::*;
use std::f64::consts::TAU;
const FIRE: f64 = 502.;
const SPREAD: f64 = 605.;
const FADE: f64 = 6955.;

pub(super) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [_, _, fire] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let [core, flash, orbit @ ..] = fire.objects.as_mut_slice() else {
        return Err("invalidRule");
    };
    if core.id != 26638
        || flash.id != 26640
        || orbit.len() != 9
        || orbit.iter().any(|o| o.id != 26639)
    {
        return Err("invalidRule");
    }
    let [hit] = core.attacks.as_mut_slice() else {
        return Err("invalidRule");
    };
    core.layer.ms = Some(7355.);
    core.path.clear();
    core.velocity = [0.; 3];
    hit.at = FIRE;
    hit.end = Some(6900.);
    hit.pulses = Some(42);
    hit.interval = Some(150.);
    let Some(beam) = core
        .fx
        .iter_mut()
        .find(|f| f.motion.ends_with("corelaserloop_01.ani"))
    else {
        return Err("invalidRule");
    };
    beam.ms = Some(FADE - beam.at);
    beam.repeat_clip = true;
    let end = beam.motion.replace("corelaserloop", "corelaserend");
    core.fx.push(Layer {
        motion: end,
        at: FADE,
        ms: Some(400.),
        follow: true,
        ..Default::default()
    });
    for beam in orbit {
        beam.layer.ms = Some(6300.);
        beam.layer.pos = core.layer.pos;
        beam.attacks.clear();
        beam.path.clear();
        beam.velocity = [0.; 3];
    }
    Ok(())
}

fn satellite(center: Pose, ms: f64, index: usize) -> [f64; 3] {
    let angle = TAU * (ms / 4000. - index as f64 / 9.);
    let scale = (ms / 10.).clamp(0., 1.);
    [
        center.x + f64::from(center.dir) * 170. * scale * angle.sin(),
        center.y + 49. * scale * angle.cos(),
        0.,
    ]
}

pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.object == Some(26639) {
        if let Some(o) = w
            .objects()
            .iter()
            .find(|o| o.track.object == Some(26638) && o.track.origin.cast == t.origin.cast)
        {
            let index = (t.value("liveObject") as usize).saturating_sub(2);
            out.push(Command::Position(satellite(
                o.track.pose,
                o.track.elapsed - SPREAD,
                index,
            )));
        }
        return;
    }
    if t.elapsed < FIRE {
        return;
    }
    let mut center = t.previous;
    let distance = |p: Pose| (p.x - center.x).hypot(p.y - center.y);
    if t.elapsed < FADE
        && let Some(b) = w
            .targets()
            .iter()
            .filter(|b| b.hp > 0 && b.mode != "immune")
            .min_by(|a, b| distance(a.pose).total_cmp(&distance(b.pose)))
    {
        let ratio = (0.175 * w.dt() / distance(b.pose).max(0.001)).min(1.);
        center.x += (b.pose.x - center.x) * ratio;
        center.y += (b.pose.y - center.y) * ratio;
    }
    out.push(Command::Position([center.x, center.y, 0.]));
    let mut boxes = vec![bounds(
        [-150., -75., -108., 300., 150., 1500.],
        VolumeOrigin::new(center.x, center.y, 0., 1),
    )];
    if (SPREAD..SPREAD + 6300.).contains(&t.elapsed) {
        for i in 0..9 {
            let [x, y, z] = satellite(center, t.elapsed - SPREAD, i);
            boxes.push(bounds(
                [-60., -40., -32., 120., 80., 1480.],
                VolumeOrigin::new(x, y, z, 1),
            ));
        }
    }
    out.push(Command::Fields(boxes));
}
