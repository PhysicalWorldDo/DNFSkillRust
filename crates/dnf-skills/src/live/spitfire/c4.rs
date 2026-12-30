//! C4. Disc impacts attach a charge. Only the charge resolves a hit.
use super::*;
const REMOTE: &str = "passiveobject/character/gunner/animation/c4remote";
const FIRE: &str = "spitfireRemoteFire";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let vp = p.request.variant;
    if vp != 1
        && w.objects().iter().any(|o| {
            let t = &o.track;
            t.object == Some(22283)
                && t.skill() == 77
                && t.variant() == vp
                && t.stage.motion.ends_with("new_c4_bomb.ani")
        })
    {
        p.free = true;
        p.cost = Cost::default();
        p.stages = vec![
            Stage::new("character/gunner/animation/c4remoteexp_body.ani")
                .ms(211.)
                .rate(1.852)
                .on(When::Enter, Command::Set(FIRE, w.now())),
        ];
        return Ok(());
    }
    if vp == 2 {
        p.cost.charges = 2;
    }
    let [_, throw] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let Some(disk) = throw.cues.iter_mut().find_map(|(_, op)| match op {
        Command::Spawn(s) if s.id == 22282 => Some(s),
        _ => None,
    }) else {
        return Err("invalidRule");
    };
    disk.stage = Stage::new("passiveobject/character/gunner/animation/c4ex/disk.ani")
        .ms(79.)
        .rate(1.)
        .strike(Strike::contact_only().area([-17., -25., -25., 35., 50., 50.]));
    disk.velocity = [0.; 3];
    disk.waypoints = vec![(4., [0.; 3]), (79., [400., 0., 0.])];
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if signal != Signal::Update {
        return;
    }
    if t.object == Some(22282)
        && let Some(i) = t.last_target
    {
        let charge = Spawn::new(22283, "")
            .path(format!("{REMOTE}/new_c4_bomb.ani"))
            .life(10020.)
            .target(i)
            .at(0., 1., 119.)
            .on(When::Enter, Command::Local("owner", i as f64));
        out.extend([
            Effect::new("character/gunner/effect/animation/c4remote/hit.ani")
                .rate(1.)
                .into(),
            charge.into(),
            Command::Finish,
        ]);
    }
    if t.object != Some(22283) || t.stage.motion.ends_with("exp1.ani") {
        return;
    }
    let target = t.value("owner") as usize;
    let ms = w.now() - t.start;
    if t.variant() == 1 || ms >= 10320. || w.var(FIRE) >= t.start && w.now() - w.var(FIRE) >= 320. {
        let hit =
            Strike::new("passiveobject/character/gunner/attackinfo/c4remote.atk", "").pause(0.);
        out.extend([
            Command::ObjectMotion(format!("{REMOTE}/exp1.ani"), 1.),
            Command::Limit(565.),
            Command::Targeted(target, hit),
        ]);
    } else if (ms >= 10000. || w.var(FIRE) >= t.start) && !t.stage.motion.ends_with("expready.ani")
    {
        out.extend([
            Command::ObjectMotion(format!("{REMOTE}/expready.ani"), 1.),
            Command::Limit(340.),
        ]);
    }
}
