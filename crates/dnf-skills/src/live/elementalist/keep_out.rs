//! The reach is an acquisition check. Only the exploding doll deals damage.
use super::*;
use dnf_sim::control::overlaps;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let [start, success] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let rate = start.rate.unwrap_or(1.);
    let fail = "character/mage/animation/keepoutfail_body.ani";
    w.library()
        .timed_motion(p.request.key, fail, rate, None)
        .ok_or("missingMotion")?;
    start.name = "keepOutProbe".into();
    start.duration = None;
    start.strike = None;
    start
        .cues
        .retain(|(_, op)| !matches!(op, Command::Install(_) | Command::Local("liveWindows", _)));
    for (_, op) in &mut success.cues {
        if let Command::Spawn(doll) = op
            && doll.id == 26727
        {
            doll.stage.duration = None;
            doll.stage.cues.retain(|(_, op)| {
                !matches!(op, Command::Install(_) | Command::Local("liveWindows", _))
            });
            let mut hit =
                Strike::new("passiveobject/character/mage/attackinfo/keepout.atk", "").pause(50.);
            hit.stagger = Some(1.);
            doll.stage.strike = Some(hit);
        }
    }
    success.cues.push((When::Enter, Command::StopAfter));
    p.stages.push(Stage::new(fail).rate(rate));
    Ok(())
}
pub(super) fn probe(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.value("dollAttached") != 0. {
        return;
    }
    if s == Signal::Exit {
        out.push(Command::Goto(2));
        return;
    }
    // Frame 6 has geometry, but the attackEnable marker is on frame 7.
    if s != Signal::Update || t.frame < 8 {
        return;
    }
    let Some(frame) = t.motion.clock.frames.get(t.frame as usize) else {
        return;
    };
    let p = t.pose;
    let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
    for b in w.targets() {
        if b.hp <= 0 || b.mode == "immune" {
            continue;
        }
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        if frame
            .attack_boxes
            .iter()
            .any(|v| overlaps(bounds(v.map(f64::from), origin), hurt))
        {
            out.extend([Command::Local("dollAttached", 1.), Command::Pause(120.)]);
            break;
        }
    }
}
