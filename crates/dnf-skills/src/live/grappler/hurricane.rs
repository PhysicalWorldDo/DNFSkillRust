//! Hurricane Super Suplex. Missing the first shockwave prolongs the
//! airborne search, but the landing explosion still occurs.
use super::*;

pub(super) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [_, turn, _, _, finish] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let [wave] = turn.objects.as_mut_slice() else {
        return Err("invalidRule");
    };
    let [blast] = finish.objects.as_mut_slice() else {
        return Err("invalidRule");
    };
    if wave.id != 26533 || blast.id != 26534 {
        return Err("invalidRule");
    }
    turn.attacks.clear();
    blast.layer.at = 3.;
    for (obj, ms) in [(wave, 890.), (blast, 1665.)] {
        let [hit] = obj.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        obj.layer.ms = Some(ms);
        hit.pause = 50.;
    }
    Ok(())
}

pub(super) fn prepare(w: &World, plan: &mut Plan) {
    let air = w
        .active()
        .is_some_and(|a| a.stage.name == "airWalkJump" && a.pose.z > 0.);
    let turn = &mut plan.stages[1];
    turn.duration = Some(485.);
    if air {
        turn.cues.push((
            When::Enter,
            Command::Local("liftTime", w.active().unwrap().start + 100.),
        ));
        plan.interrupt = true;
        plan.air = true;
        plan.stages.remove(0);
        for stage in &mut plan.stages {
            stage.name = "airHurricane".into();
        }
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let air = t.stage.name == "airHurricane";
    let phase = t.index + usize::from(air);
    match (phase, s) {
        (1, Signal::Travel) => {
            let fraction = t.fraction();
            let z = if air {
                let sec = (w.now() - t.value("liftTime")) / 1000.;
                crate::fighter::jump::height(0., crate::fighter::jump::LIFT, sec)
            } else {
                54. + 46. * 4. * fraction * (1. - fraction)
            };
            out.push(Command::Position([t.from.x, t.from.y, z]));
        }
        (1, Signal::Update) if t.elapsed >= 7. => {
            // The grab confirms the wave without dealing an extra hit.
            let Some(i) = victim(w, t, [-99., -60., -32., 198., 120., 150.]) else {
                return;
            };
            let Some(record) = six_profession_catalog().find(t.request().key) else {
                return;
            };
            let Ok(cast) = rule(record, t.variant()) else {
                return;
            };
            let turn = &cast.stages[1];
            let mut wave = turn.objects[0].spawn(w, 1, 0, Some(i), false);
            wave.offset[2] = -t.pose.z;
            on_hit_fx(&turn.fx, i, out);
            out.extend([wave.into(), Command::Next]);
        }
        (2, Signal::Travel) => {
            if let Some(Command::Position(p)) = out.last_mut() {
                // The imported climb begins at 56. Air casts can start
                // higher but reach the same 360 px apex.
                p[2] = t.from.z + (p[2] - t.from.z) * (360. - t.from.z) / 304.;
            }
        }
        _ => {}
    }
}
