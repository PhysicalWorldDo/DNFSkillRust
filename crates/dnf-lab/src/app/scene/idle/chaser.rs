//! 3:3:123 consumes one existing orb. Its replacement belongs to skill
//! 320, and is confirmed by the successful hit, not by a cast-time timer.
use super::*;
use dnf_sim::world::World;

pub(super) const LOOP: &str =
    "passiveobject/character/mage/animation/evolutionchaser/evolutionchaserloop_02.ani";
const START: &str =
    "passiveobject/character/mage/animation/evolutionchaser/evolutionchaserstart01_00.ani";
const FOLLOW: &str =
    "passiveobject/character/mage/animation/evolutionchaser/evolutionchaserstart01_03.ani";

struct Layer {
    path: &'static str,
    pose: Pose,
    ms: f64,
}

// The first five cels of Start01 and one complete Loop02 in chaserb.
// As with the ordinary idle orb, interpolate only the local hover offset.
fn hover(age: f64, loop_at: f64) -> (f64, f64) {
    if age < loop_at {
        let ms = age.min(300.);
        (
            drift(ms, 60., &[-30, -31, -31, -31, -31, -31]),
            drift(ms, 60., &[60, 58, 57, 59, 61, 63]),
        )
    } else {
        let ms = age - loop_at;
        (
            drift(
                ms,
                60.,
                &[-31, -30, -29, -29, -29, -29, -29, -29, -30, -31, -31, -31],
            ),
            drift(ms, 60., &[63, 62, 60, 59, 58, 60, 61, 62, 60, 59, 59, 60]),
        )
    }
}

fn sample(now: f64, actor: Pose, var: impl Fn(&str) -> f64) -> Option<(Layer, Option<Layer>)> {
    let start = var("liveChaserStart");
    let end = start + var("liveChaserEnd");
    if (start..end).contains(&now) {
        let dir = var("liveChaserDir");
        return Some((
            Layer {
                path: LOOP,
                pose: Pose {
                    x: var("liveChaserX") + dir * var("liveChaserBallX"),
                    y: var("liveChaserY") + var("liveChaserBallY"),
                    z: var("liveChaserZ") + var("liveChaserBallZ"),
                    dir: dir as i32,
                },
                // State 9 restarts the two synchronized 60ms loop tracks.
                ms: var("liveChaserFrame") * 60.,
            },
            None,
        ));
    }
    let born = var("liveChaserBorn");
    if born < end || now < born {
        return None;
    }
    let age = now - born;
    let loop_at = var("liveChaserLoop");
    let (x, z) = hover(age, loop_at);
    let pose = Pose {
        x: actor.x + x * f64::from(actor.dir),
        y: actor.y + 5.,
        z: actor.z + z,
        ..actor
    };
    let ball = if now < born + loop_at {
        // 756.367ms in chaserb still draws #4 after 5x60ms. Keep that
        // final cel and its attachments until the observed loop switch.
        Layer {
            path: START,
            pose,
            ms: age.min(300_f64.next_down()),
        }
    } else {
        Layer {
            path: LOOP,
            pose,
            ms: (now - (born + loop_at)).max(0.),
        }
    };
    // Start01's type 4 layer is excluded from the static ALS expansion.
    // #19705, #19715, #19716 draw it after the new loop, still at y+1.
    let fx_at = born + var("liveChaserFx");
    let fx = (fx_at..born + var("liveChaserFxEnd"))
        .contains(&now)
        .then(|| Layer {
            path: FOLLOW,
            pose: Pose {
                y: pose.y + 1.,
                ..pose
            },
            ms: now - fx_at,
        });
    Some((ball, fx))
}

pub(super) fn draw(view: &mut StageView<'_>, world: &World) {
    let Some((ball, fx)) = sample(world.time(), world.actor().pose, |name| world.var(name)) else {
        return;
    };
    for layer in std::iter::once(ball).chain(fx) {
        let Some(m) = view.scripts.motion(layer.path) else {
            view.warning
                .get_or_insert_with(|| format!("3:3:123 缺少炫纹层 {}", layer.path));
            continue;
        };
        view.timed_layer(m, layer.pose, layer.ms, 1., layer.path == LOOP);
    }
}

#[cfg(test)]
mod tests;
