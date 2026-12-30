//! MSC-7. Both straight shots keep the missile entity for the blast.
//! The VP2 marker is short-lived and does not deal separate damage.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/msc7";

pub(in crate::live) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let delayed = t.variant() == 2;
    if t.value("detonated") != 0. {
        out.push(Command::Position([
            t.previous.x,
            t.previous.y,
            t.previous.z,
        ]));
        return;
    }
    let mut p = t.pose;
    let contact = t.last_target.and_then(|i| w.targets().get(i));
    // On the left a room fixture intercepts the shot before full range.
    let fixture = p.dir < 0 && p.x <= 225. && !w.targets().is_empty();
    if let Some(b) = contact {
        p.x = b.pose.x - f64::from(p.dir) * 50.;
    } else if fixture {
        p.x = 225.;
    } else if t.elapsed < 216. {
        return;
    }
    let delay = if delayed { 360. } else { 100. };
    let duration = if delayed { 1740. } else { 1300. };
    out.extend([
        Command::Position([p.x, p.y, p.z]),
        Command::Local("detonated", 1.),
        Command::Hide,
        Command::Limit(t.elapsed + duration),
        Command::Clear,
    ]);
    let mut hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/msc7explosion.atk",
        "",
    )
    .area([-250., -100., -250., 500., 200., 500.])
    .pause(0.);
    hit.open = t.elapsed + delay;
    hit.close = hit.open + 400.;
    out.push(Command::Install(hit));
    let mut draw = |slot: &str, at: Pose| {
        out.push(Command::EffectAt(
            at,
            Effect::new(format!("{DIR}/{slot}.ani")).rate(1.),
        ));
    };
    if contact.is_some() || fixture {
        draw("missile_hit", p);
    }
    if delayed {
        draw("vp2/msc7vpfinish_00", p);
        draw("vp2/msc7vpfinish_22", Pose { z: 0., ..p });
    } else {
        draw("explosion_08", p);
        draw("explosion_bottom", Pose { z: 0., ..p });
    }
    if delayed && (contact.is_some() || fixture) {
        out.push(Command::Schedule(
            w.now() + 80.,
            vec![Spawn::new(30582, "").hide().life(4.).into()],
        ));
    }
}
