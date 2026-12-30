//! Wait stops new autonomous actions. Movement, dismissal, already
//! launched attacks and explicit commands have independent clocks.
use super::*;

pub(super) const ORDER: &str = "summonWait";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let stage = p.stages.first_mut().ok_or("invalidRule")?;
    let resume = w.has(ORDER);
    let op = if resume {
        Command::RemoveBuff(ORDER)
    } else {
        Command::Buff(ORDER, -1.)
    };
    stage.cues.push((When::Enter, op));
    if !resume {
        stage
            .cues
            .push((When::Enter, Command::Set("whippedWhileWaiting", 0.)));
        return Ok(());
    }
    // Do not catch up missed pulses in a burst. The existing units begin
    // a fresh sequence without repeating the original placement delay.
    for t in w
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|t| t.stage.summon && t.value("dismissAt") == 0.)
    {
        let counter = match t.skill() {
            21..=24 => "spiritPulse",
            25 => "hodorAction",
            44 => "swordAttack",
            45 => "volley",
            46 if t.value("lunacy") == 0. => "action",
            47 => "laser",
            76 => "scythe",
            77 => "marker",
            78 => "iceAttack",
            79 => "sword",
            80 => "dragonAttack",
            96 => "ramosAction",
            311 => "tauAttack",
            _ => continue,
        };
        let mut ops = vec![
            Command::Local("awakened", w.now()),
            Command::Local("waited", 0.),
            Command::Local(counter, if t.skill() == 25 { 1. } else { 0. }),
        ];
        if t.skill() == 96 {
            // The landing itself cannot be repeated by resuming.
            ops.push(Command::Local("cycleAt", 0.));
            ops.push(Command::Local(counter, 1.));
        }
        if t.skill() == 311 {
            ops.push(Command::Local("tauPattern", 0.));
        }
        if (21..=24).contains(&t.skill()) {
            ops.push(Command::Local(
                "whippedResume",
                w.var("whippedWhileWaiting"),
            ));
        }
        stage
            .cues
            .push((When::Enter, Command::Object(t.origin.entity, ops)));
    }
    Ok(())
}

// Express the observed resume offsets in terms of each existing opener.
// No change to the physical age used by projectiles or active effects.
pub(super) fn elapsed(w: &World, t: &Track) -> f64 {
    let at = t.value("awakened");
    if at == 0. {
        return w.now() - t.start;
    }
    let whip = t.value("whippedResume") != 0.;
    let offset = match t.skill() {
        21 | 23 => {
            if whip {
                2053.
            } else {
                2008.
            }
        }
        22 | 24 => {
            if whip {
                2082.
            } else {
                2009.
            }
        }
        25 => 3000.,
        44 => 2060.,
        45 => 2000.,
        46 => 2008.,
        47 => 3614.,
        76 => 2209.,
        77 => 2610.,
        78 => 2500.,
        79 | 80 => 2000.,
        _ => 0.,
    };
    w.now() - at + offset
}

pub(super) fn pending(w: &World, t: &Track, out: &mut Vec<Command>) {
    match t.skill() {
        46 if t.value("action") == 1.
            && t.variant() != 2
            && elapsed(w, t) >= 3007. + t.value("waited") =>
        {
            let q = Pose {
                x: t.value("aimX"),
                y: t.value("aimY"),
                z: 0.,
                ..t.pose
            };
            let dir = if q.x < t.pose.x { -1 } else { 1 };
            louise::needles(t, q, dir, true, out);
            out.push(Command::Local("action", 3.));
        }
        79 => greater::finish_cut(w, t, out),
        96 if (t.value("ramosAction") == 0. && t.value("eclipseReturn") == 0.)
            || (t.value("cycleAt") > 0. && t.value("ramosAction") < 3.) =>
        {
            ramos::attack(w, t, out);
        }
        _ => {}
    }
}
