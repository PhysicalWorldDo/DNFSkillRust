//! Wipe Out. The VP1 opening overlap stops the caster without adding
//! an extra damage event. The bullet field runs on its own clock.
use super::*;
use dnf_sim::control::overlaps;

fn touches(w: &World, t: &Track) -> bool {
    let Some(frame) = t.motion.clock.frames.get(t.frame as usize) else {
        return false;
    };
    let p = t.pose;
    frame.attack_boxes.iter().any(|area| {
        let attack = bounds(area.map(f64::from), VolumeOrigin::new(p.x, p.y, p.z, p.dir));
        w.targets().iter().any(|target| {
            let q = target.pose;
            target.hp > 0
                && target.mode != "immune"
                && overlaps(
                    attack,
                    bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
                )
        })
    })
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if matches!(s, Signal::Button("linked" | "jump" | "Z")) {
        out.push(Command::Local("wipeStop", t.value("wipeStop")));
    }
    if t.variant() != 1 || s != Signal::Update {
        return;
    }
    if t.value("wipeStop") == 0. && touches(w, t) {
        out.extend([Command::Local("wipeStop", 1.), Command::Pause(50.)]);
    }
    if t.value("wipeShot") == 0. && w.now() - t.start >= 398. {
        let field=Spawn::new(109070295,"")
            .path("passiveobject/character/gunner/animation/wipeout/talisman/wipeouttalismanbulletattack.ani")
            .scale(1.14).at(0.,0.,3.).life(602.)
            .strike(Strike::new("passiveobject/character/gunner/attackinfo/wipe_out_talisman.atk","")
                .pulses(14,25.).pause(0.));
        out.extend([Command::Local("wipeShot", 1.), field.into()]);
    }
}
