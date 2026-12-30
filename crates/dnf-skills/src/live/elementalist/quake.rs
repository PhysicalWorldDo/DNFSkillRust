//! The fissure keeps its own clock after the caster is free to move.
use super::*;

const CRACK: &str = "passiveobject/character/mage/animation/elementalquake/quakebottom_crack.ani";
pub(super) fn prepare(p: &mut Plan) {
    if p.request.variant == 1 {
        for stage in &mut p.stages {
            stage.reduction = 0.5;
        }
    }
    if p.request.variant != 2 {
        p.stages[2].name = "quakeLoop".into();
    }
    for (_, op) in &mut p.stages[1].cues {
        if let Command::Spawn(u) = op
            && u.id == 26218
        {
            u.stage.name = "quakeGround".into();
            u.stage
                .cues
                .push((When::Time(400.), Command::ObjectMotion(CRACK.into(), 1.)));
        }
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.stage.name == "quakeGround" {
        if let Signal::Contact(i) = s
            && t.frame < 17
        {
            // Refresh on each quake up to the next wave, including hit stop.
            let next = if t.frame < 5 {
                5
            } else if t.frame < 10 {
                10
            } else {
                17
            };
            out.push(Command::Status(
                i,
                "overpower",
                t.frame_start(next) - t.elapsed + 50.,
            ));
        }
        if matches!(s, Signal::Frame(0 | 5 | 10 | 17)) && t.stage.motion == CRACK {
            let mut hit = Strike::new(
                "passiveobject/character/mage/attackinfo/elementalquakeattack.atk",
                "",
            )
            .pause(50.);
            hit.stagger = Some(1.);
            out.push(Command::Install(hit));
        }
        return;
    }
    if s == Signal::Update {
        // Only successful contacts delay the third wave. A removed field
        // must never strand the caster in the channel loop.
        if w.objects().iter().any(|o| {
            o.track.origin.cast == t.origin.cast
                && o.track.object == Some(26218)
                && o.track.frame >= 10
                && o.track.stage.motion == CRACK
        }) || w.now() - t.start >= 1580.
        {
            out.push(Command::Next);
        } else if t.elapsed >= t.motion.clock.duration_ms {
            out.push(Command::LoopClip);
        }
    }
}
