//! The VP2 beacon, falling walker and explosion share one passive object.
use super::*;

const BEACON: u32 = 109129242;
const DROP: &str = "drop/vpatsowalkerdropwalker_body.ani";
const EXPLOSION: &str = "explosion/vpatsowalkerexpfront_05.ani";

fn path(clip: &str) -> String {
    format!("{DIR}/vp/{clip}")
}

fn layer(clip: &str, depth: i32) -> Command {
    Command::Effect(Effect::new(path(clip)).depth(depth).rate(1.))
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let [cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let beacon = cast
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Spawn(o) if o.id == BEACON => Some(o),
            _ => None,
        })
        .ok_or("invalidRule")?;
    beacon.stage.cues.extend([
        (
            When::Enter,
            layer("beacon/vpatsowalkerbeaconbottom_00.ani", 2),
        ),
        (
            When::Marker("StartScan"),
            layer("drop/vpatsowalkerdropscan_03.ani", 1),
        ),
    ]);

    let Some(active) = w.active() else {
        return Ok(());
    };
    // A basic attack can be cancelled into the full flare animation.
    if active.skill() == 0 && active.stage.motion.ends_with("/attack1.ani") {
        p.interrupt = true;
    }
    // During a non-awakening advanced skill the flare has no actor track.
    // Keep the ongoing action and pay for the independent summon once.
    if matches!(active.skill(), 360 | 362..=365 | 367..=372 | 375 | 376 | 380 | 383) {
        p.parallel = true;
        for (_, op) in p.stages.remove(0).cues {
            if let Command::Spawn(mut unit) = op {
                unit.origin = Some(Pose {
                    z: 0.,
                    ..w.actor().pose
                });
                p.autonomous.push(Command::Spawn(unit));
            }
        }
    }
    Ok(())
}

pub(super) fn event(_w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.object != Some(BEACON) || signal != Signal::Update {
        return;
    }
    // The beacon keeps its original ground position even if the caster
    // turns or leaves. Both transitions restart the object's motion clock.
    if t.stage.motion.ends_with("/vpatsowalkerbeaconfront_00.ani") && t.elapsed >= 726. {
        out.extend([
            layer("drop/vpatsowalkerdropbottom_00.ani", 2),
            Command::ObjectMotion(path(DROP), 1.),
            Command::Limit(425.),
        ]);
    } else if t.stage.motion.ends_with(DROP) && t.elapsed >= t.limit {
        // Only the first seven explosion frames carry attack boxes. The
        // floor layer outlives the object, and the buff also applies on miss.
        let blast = Strike::new(
            "passiveobject/character/gunner/attackinfo/at_sowalker_selfboom.atk",
            "",
        )
        .pause(0.);
        out.extend([
            layer("explosion/vpatsowalkerexpback_01.ani", 1),
            layer("explosion/vpatsowalkerexpbottom_00.ani", 2),
            Command::ObjectMotion(path(EXPLOSION), 1.),
            Command::Install(blast),
            Command::Buff("walkerDetonation", 30000.),
        ]);
    }
}
