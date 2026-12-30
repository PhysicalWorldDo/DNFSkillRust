//! Dismissal starts when the cast animation begins. Each minion retains
//! its identity through its exit attack. Already launched objects survive.
use super::*;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let stage = p.stages.get_mut(1).ok_or("invalidRule")?;
    for name in ["00_cast_normal", "01_cast_dodge"] {
        let mut fx = Effect::new(format!(
            "character/mage/effect/animation/unsummonmonster/{name}.ani"
        ))
        .rate(2.291);
        fx.life = Some(314.);
        stage.cues.push((When::Enter, fx.into()));
    }
    for t in w
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|t| t.stage.summon && t.value("dismissAt") == 0.)
    {
        stage.cues.push((
            When::Enter,
            Command::Object(
                t.origin.entity,
                vec![Command::Local("dismissAt", w.now() + 4.)],
            ),
        ));
    }
    // The autonomous Hailom checks line up on a roughly 3 s grid
    // measured from room entry, even across different preceding casts.
    let Some(&level) = w.actor().passives.get(&313).filter(|&&level| level > 0) else {
        return Ok(());
    };
    let first = if w.targets().is_empty() { 1614. } else { 2815. };
    let exit = if w.objects().iter().any(|o| o.track.object == Some(914)) {
        2000.
    } else {
        860.
    };
    let at = first + 3000. * ((w.now() + exit - first) / 3000.).ceil().max(0.);
    let mut source = p.request;
    source.key.id = 313;
    source.level = level;
    let pos = Pose {
        x: w.actor().pose.x + 100.,
        dir: 1,
        z: 0.,
        ..w.actor().pose
    };
    let mut hailom = Spawn::new(918, "")
        .source(source)
        .hide()
        .life(f64::INFINITY)
        .from(pos);
    hailom.stage.summon = true;
    let circle = Spawn::new(48024, "")
        .source(source)
        .from(pos)
        .path("common/commoneffect/animation/summoncircle.ani")
        .life(1604.)
        .on(When::Time(725.), hailom);
    stage
        .cues
        .push((When::Enter, Command::Schedule(at, vec![circle.into()])));
    Ok(())
}

pub(super) fn retire(w: &World, t: &Track, out: &mut Vec<Command>) {
    let age = w.now() - t.value("dismissAt");
    let n = t.value("exitPulse") as usize;
    if t.object == Some(914) {
        // The end attack still belongs to Lamos, not to Dismiss.
        if let Some(&at) = [486., 613., 818., 1023.].get(n)
            && age >= at
        {
            out.push(Command::Local("exitPulse", (n + 1) as f64));
            if let Some((i, _)) = acquire(w, t.pose) {
                out.push(Command::Targeted(i, Strike::contact_only()));
            }
        }
    } else if t.object == Some(902) && n == 0 {
        if let Some((_, q)) = acquire(w, t.pose) {
            // Both discharges occur ~3865 ms from the original ring
            // input despite the two dismissal inputs being 71 ms apart.
            if t.value("action") == 1. && t.variant() != 2 && age < 860. {
                if w.now() - t.start < 3007. + t.value("waited") {
                    return;
                }
                let dir = if q.x < t.pose.x { -1 } else { 1 };
                louise::needles(t, q, dir, true, out);
            }
            meteor(t, q, out);
        }
        out.push(Command::Local("exitPulse", 1.));
    } else if matches!(t.skill(), 76 | 77 | 79) && n == 0 && age >= 10. {
        out.push(Command::Local("exitPulse", 1.));
        if let Some((i, _)) = acquire(w, t.pose) {
            out.push(Command::Targeted(i, Strike::contact_only()));
        }
    }
    // Bounds from the last positive and first negative presence polls.
    if age >= if t.object == Some(914) { 2000. } else { 860. } {
        out.push(Command::Finish);
    }
}

fn meteor(t: &Track, q: Pose, out: &mut Vec<Command>) {
    let pos = Pose {
        x: q.x + 500.,
        z: 400.,
        dir: -1,
        ..q
    };
    let explosion = Spawn::new(30363, "")
        .hide()
        .life(360.)
        .at(0., 0., -30.)
        .strike(Strike::contact_only().area([-65., -40., -50., 130., 80., 100.]));
    let mut stone = Spawn::new(30362, "")
        .hide()
        .from(pos)
        .life(977.)
        .strike(
            Strike::contact_only()
                .area([-51., -25., -42., 102., 50., 84.])
                .window(798., 977.),
        )
        .on(When::Exit, explosion);
    stone.waypoints = vec![
        (0., [0.; 3]),
        (800., [400., 0., -320.]),
        (850., [400., 0., -320.]),
        (977., [463., 0., -370.]),
    ];
    out.push(Command::Schedule(
        t.value("dismissAt") + 1860.,
        vec![stone.into()],
    ));
}
