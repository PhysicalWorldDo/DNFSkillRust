//! Triple Tap. Both aim modes strike once with the gun and fire twice.
//! The 120 ms body stop is independent of each bullet's 50 ms stop.
use super::*;

pub(super) fn normalize(cast: &mut Cast) -> Result<(), &'static str> {
    let [body, second, third] = cast.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let [swing] = body.attacks.as_mut_slice() else {
        return Err("invalidRule");
    };
    if swing.slot != "48" {
        return Err("invalidRule");
    }
    // The low motion has a longer first box and a lower hit plane.
    // Let each motion provide its own boxes and clock.
    body.ms = None;
    swing.windows.clear();
    swing.at = 0.;
    swing.end = None;
    swing.pause = 120.;
    for shot in [second, third] {
        let [bullet] = shot.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = bullet.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if bullet.id != 22001 {
            return Err("invalidRule");
        }
        bullet.path.clear();
        bullet.layer.ms = Some(500.);
        hit.pause = 50.;
        hit.end = None;
    }
    Ok(())
}

pub(super) fn aim_low(plan: &mut Plan) {
    for (i, stage) in plan.stages.iter_mut().enumerate() {
        stage.motion = stage.motion.replace("tripletabb_", "tripletaba_");
        for (_, cue) in &mut stage.cues {
            match cue {
                Command::Effect(e) => {
                    let prefix = if i == 0 {
                        "outstanding/tripletaba_"
                    } else {
                        "tripletaba_"
                    };
                    e.name = e.name.replace("tripletabb_", prefix);
                }
                Command::Spawn(b) if b.id == 22001 => {
                    b.id = 22002;
                    b.offset = if i == 1 {
                        [113., 0., 84.]
                    } else {
                        [117., 0., 85.]
                    };
                    // Downward shots expire at the floor, not the far wall.
                    b.velocity = [660., -12., -425.];
                    b.stage.duration = Some(b.offset[2] / 0.425);
                }
                _ => {}
            }
        }
    }
}
