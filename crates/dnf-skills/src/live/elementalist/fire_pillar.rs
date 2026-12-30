//! Flame Strike checks the floor as it expands, then erupts once on
//! each acquired target. The first overlap itself never settles a hit.
use super::*;
use dnf_sim::control::overlaps;

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    let [_, cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    // The old tail always produced a burst at the sample bag's coordinates.
    cast.cues
        .retain(|(_, op)| !matches!(op, Command::Timeline(_)));
    let floor = cast
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Spawn(u) if u.id == 109070309 => Some(u),
            _ => None,
        })
        .ok_or("invalidRule")?;
    floor.stage.name = "flameFloor".into();
    floor.stage.duration = Some(1202.);
    floor
        .stage
        .cues
        .retain(|(_, op)| !matches!(op, Command::Install(_) | Command::Local("liveWindows", _)));
    Ok(())
}

pub(super) fn acquire(w: &World, t: &Track, out: &mut Vec<Command>) {
    let Some(frame) = t.motion.clock.frames.get(t.frame as usize) else {
        return;
    };
    if frame.attack_boxes.is_empty() {
        return;
    }
    let p = t.pose;
    let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
    for (i, target) in w.targets().iter().enumerate() {
        if t.targets.contains(&i) || target.hp <= 0 || target.mode == "immune" {
            continue;
        }
        let q = target.pose;
        let hurt = bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        if !frame
            .attack_boxes
            .iter()
            .any(|b| overlaps(bounds(scale_box(b.map(f64::from), t.scale), origin), hurt))
        {
            continue;
        }
        let mut burst = Effect::new(
            "passiveobject/character/mage/animation/flamestrike/lv95assimilate/flamestrikeb_02.ani",
        )
        .scale(1.30588233);
        burst.target = Some(i);
        burst.face = Some(1);
        burst.life = Some(1043.);
        let hit = Spawn::new(30582, "")
            .hide()
            .life(10.)
            .strike(Strike::new("", "").pause(0.))
            .lock(i);
        out.push(Command::Remember(i));
        out.push(Command::Schedule(
            w.now() + 605.,
            vec![burst.into(), hit.into()],
        ));
    }
}
