//! Presencia converts the stored row, while projectiles already in flight
//! keep the motion and target with which they were fired.
use super::*;

pub(super) const ORB_ID: u32 = 109072274;
pub(super) const START: &str =
    "passiveobject/character/mage/animation/precencia/primitivechaser/start/ccon_00.ani";
pub(super) const LOOP: &str =
    "passiveobject/character/mage/animation/precencia/primitivechaser/loop/cc_00.ani";
pub(super) const ATTACK: &str =
    "passiveobject/character/mage/animation/precencia/primitivechaser/attack/attack_00.ani";
pub(super) const BURST: &str =
    "passiveobject/character/mage/animation/precencia/primitivechaser/explosion/ccpp_00.ani";

pub(super) fn transform(p: &mut Plan) -> Result<(), &'static str> {
    let [stage] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    // The first idle transition is still on frame 15 of the transform.
    // Only the second one changes the body to Stay.
    stage.duration = Some(1270.);
    stage.invincible = true;
    stage
        .cues
        .push((When::Frame(15), Command::Buff("presencia", 80000.)));
    stage
        .cues
        .push((When::Frame(15), Command::Buff("superArmor", 80000.)));
    Ok(())
}

pub(super) fn convert(w: &World, primitive: bool, out: &mut Vec<Command>) {
    let count = usize::from(resident(w))
        + w.objects()
            .iter()
            .filter(|o| stored_chaser(&o.track))
            .count();
    twinkle::spend(w, FORMATION.len(), out);
    out.push(Command::Set("primitiveChasers", f64::from(primitive)));
    for i in 0..count.min(FORMATION.len()) {
        enqueue_chaser(w, w.selection(), i, primitive, out);
    }
}

pub(super) fn modify(p: &mut Plan) -> Result<(), &'static str> {
    match (p.request.key.id, p.request.variant) {
        (305, 0) => {
            // Quasar B keeps the same frame-six sphere but has no A-end
            // transition, body effect or temporary transformation.
            let [start, _, _] = p.stages.as_mut_slice() else {
                return Err("invalidRule");
            };
            start.motion = "character/mage/animation/quasarexplosionnewbodyb_body.ani".into();
            start.duration = Some(2462.);
            p.stages.truncate(1);
        }
        (304, 2) | (396, 0) => {
            let spin = p.request.key.id == 304;
            let (rate, clock) = if spin {
                (2.39, 239. / 198.)
            } else {
                (1.278, 1659. / 1534.)
            };
            for stage in &mut p.stages {
                stage.rate = Some(rate);
                let duration = stage.duration.as_mut().ok_or("invalidRule")?;
                *duration /= clock;
                stage.cues.retain_mut(|(at, op)| {
                    if let When::Time(t) = at {
                        *t /= clock;
                    }
                    match op {
                        Command::Install(hit) => {
                            hit.open /= clock;
                            hit.close /= clock;
                        }
                        Command::Effect(fx) => {
                            if fx.name.contains("/precenciatransform")
                                || fx.name.contains("/precenciarelease")
                            {
                                return false;
                            }
                            if spin {
                                *at = When::Enter;
                                fx.rate = Some(rate);
                                if let Some(ms) = &mut fx.life {
                                    *ms /= clock;
                                }
                            }
                        }
                        _ => {}
                    }
                    true
                });
                stage
                    .cues
                    .push((When::Enter, Command::Local("livePhaseRate", clock)));
            }
        }
        _ => {}
    }
    Ok(())
}
