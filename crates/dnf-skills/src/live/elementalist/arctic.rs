//! Arctic Burst. The field and the manually placed pillar both keep
//! running after the mage returns to idle.
use super::*;

const DIR: &str = "passiveobject/character/mage/animation/elementalpotential/icearea";
const ATK: &str = "passiveobject/character/mage/attackinfo/elementalpotential";

pub(super) fn prepare(p: &mut Plan) {
    if p.request.variant == 2 {
        return lightning::prepare(p);
    }
    if p.request.variant == 1 {
        p.cost.charges = 2;
    }
    for (_, op) in p.stages.iter_mut().flat_map(|s| &mut s.cues) {
        if let Command::Spawn(u) = op
            && u.id == 26219
        {
            u.stage.name = "arcticField".into();
        }
    }
}

fn bottom(explosion: bool) -> Effect {
    let name = if explosion {
        "explosionbottomp"
    } else {
        "bottomp"
    };
    let mut fx = Effect::new(format!("{DIR}/vp/vpicefield{name}_00.ani")).depth(2);
    fx.life = Some(if explosion { 904. } else { 964. });
    fx
}

pub(super) fn pillar() -> Spawn {
    let hit = Strike::new(format!("{ATK}icepillar.atk"), "").pause(0.);
    let mut unit = Spawn::new(109127724, "")
        .path(format!("{DIR}/vp/vpicefieldfronticep_03.ani"))
        .life(970.)
        .strike(hit.clone())
        .on(When::Enter, bottom(false))
        .on(
            When::Time(964.),
            Command::ObjectMotion(format!("{DIR}/vp/vpicefieldexplosionfrontp_03.ani"), 1.),
        )
        .on(When::Time(964.), bottom(true))
        .on(When::Time(964.), Command::Install(hit));
    unit.stage.name = "arcticPillar".into();
    unit
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object == Some(109127724) {
        if let Signal::Contact(i) = s
            && t.stage.motion.ends_with("/vpicefieldfronticep_03.ani")
        {
            out.push(Command::Status(i, "freeze", 3000.));
        }
        return;
    }
    // A wave that hits multiple enemies still stops the field only once.
    // Measure subsequent sweeps on the field clock so rounding each
    // 50 ms pause to simulation ticks does not accumulate across all eight.
    if matches!(s, Signal::Contact(_)) && t.value("iceHitWave") != t.value("iceWaves") {
        out.extend([
            Command::Local("iceHitWave", t.value("iceWaves")),
            Command::Local("iceDelay", t.value("iceDelay") + 52.5),
        ]);
    }
    if s != Signal::Update {
        return;
    }
    let stacked = t.variant() == 1;
    let count = t.value("iceWaves");
    let elapsed = w.now() - t.start - 300. - t.value("iceDelay");
    if count == 0. {
        if t.elapsed < 300. {
            return;
        }
        out.extend([
            Command::ObjectMotion(format!("{DIR}/field2.ani"), 1.),
            Command::Limit(f64::INFINITY),
        ]);
    } else if count >= 8. {
        if elapsed >= (if stacked { 2305. } else { 2905. })
            && t.stage.motion.ends_with("/field2.ani")
        {
            out.extend([
                Command::Close,
                Command::ObjectMotion(format!("{DIR}/field2disappear.ani"), 1.),
            ]);
        }
        return;
    } else {
        // Empty-room timings. VP1's first interval is shorter than
        // subsequent ones. The field pauses for accepted hits only.
        let at = if stacked {
            280. + 320. * (count - 1.)
        } else {
            397. + 400. * (count - 1.)
        };
        if elapsed < at {
            return;
        }
    }
    let mut hit = Strike::new(format!("{ATK}icefield.atk"), "").pause(50.);
    hit.stagger = Some(1.5);
    hit.scale = if stacked { 1.748 } else { 1.294 };
    out.extend([
        Command::Install(hit),
        Command::Local("iceWaves", count + 1.),
    ]);
}
