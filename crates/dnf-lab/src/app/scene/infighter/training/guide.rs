//! The trial's range hint is a visual response to the current poses.
//! It neither selects a skill target nor grants a hit or control.
use super::*;
use dnf_render::FrameTransform;
use dnf_sim::world::World;

const NEAR: [u8; 4] = [255, 54, 0, 255];
const FAR: [u8; 4] = [255, 192, 0, 255];

fn rim(actor: Pose, target: Pose) -> Option<[u8; 4]> {
    // K290 and K292: turning away switches it off. At 150 the edge is
    // still gold, and becomes orange at 149.167. K291: 29.167 vs 30.
    // K293: the matching floor cue starts between 400.833 and 398.75.
    // BAL123 keeps the edge while airborne. Neither Z nor the planted
    // totem determines the two planar distances.
    let x = (target.x - actor.x) * f64::from(actor.dir);
    (x > 0. && x < 400. && (target.y - actor.y).abs() < 30.).then_some(if x < 150. {
        NEAR
    } else {
        FAR
    })
}

impl<'a> StageView<'a> {
    pub(in crate::app::scene) fn trial_target(
        &mut self,
        w: &World,
        target: &Target,
        pose: Pose,
        bag: &'a MotionScript,
        idle: u32,
        ms: f64,
    ) {
        let start = self.sprites.len();
        self.training_target(target, pose, bag, idle, ms);
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) || w.actor().hp <= 0 || target.hp <= 0 {
            return;
        }
        let Some(color) = rim(w.actor().pose, target.pose) else {
            return;
        };
        // WORM124: only the body has a rim. Never copy either stone
        // layer. Awakening cut-ins draw the body without this room hint.
        let Some(index) = (start..self.sprites.len())
            .find(|&i| !matches!(self.sprites[i].motion.id.as_str(), NUGOL_BACK | NUGOL_FRONT))
        else {
            return;
        };
        let s = &self.sprites[index];
        let frame = &s.motion.frames[s.frame_index as usize];
        let transform = FrameTransform::with_spectrum(frame, s.transform, color, true, 1.);
        // BAL123x00 and WORM124x01: the solid part of the rim is
        // approximately 3-4 pixels at 2.4x, independent of body scale.
        let radius = 1.5 * s.scale;
        let border = [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]].map(|[x, y]| SceneSprite {
            anchor: [s.anchor[0] + x * radius, s.anchor[1] + y * radius],
            transform,
            ..*s
        });
        self.sprites.extend(border);
        self.sprites[index..].rotate_right(4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};
    use serde_json::json;

    #[test]
    fn range_follows_the_actor_and_facing_in_both_directions() {
        for dir in [-1, 1] {
            let actor = Pose {
                x: 720.,
                y: 214.,
                z: 0.,
                dir,
            };
            for (dx, dy, expected) in [
                (-120., 0., None),
                (100., -29.167, Some(NEAR)),
                (100., -30., None),
                (100., 30., None),
                (149.167, 0., Some(NEAR)),
                (150., 0., Some(FAR)),
                (208.75, 0., Some(FAR)),
                (398.75, 0., Some(FAR)),
                (400.833, 0., None),
            ] {
                let target = Pose {
                    x: actor.x + dx * f64::from(dir),
                    y: actor.y + dy,
                    z: 175.,
                    dir: -dir,
                };
                assert_eq!(rim(actor, target), expected, "{dir} {dx} {dy}");
            }
        }
    }

    #[test]
    fn the_rim_uses_the_hit_frame_without_recoloring_stones_or_other_jobs() {
        let media = std::sync::Arc::new(Media::embedded().unwrap());
        let bag = media
            .scripts
            .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
            .unwrap();
        let room = RoomScript {
            view_scale: 2.4,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 304);
        for (skill, body, dx, ms, expected) in [
            (key, "kingNugol", 100, 0., Some(NEAR)),
            (key, "mechanicalGoblin", 100, 0., Some(NEAR)),
            (key, "skasaTraining", 100, 0., Some(NEAR)),
            (key, "balrog", 100, 300., Some(NEAR)),
            (key, "balrog", 100, 1200., Some(FAR)),
            (key, "bag", 227, 0., Some(FAR)),
            (key, "bag", -120, 0., None),
            (SkillKey::new(1, 1, 12), "bag", 100, 0., None),
        ] {
            let mut scene = Scenario::new(skill, 0).unwrap();
            scene.options["targets"] = json!([{"body":body,"dx":dx}]);
            let mut session = Session::new(media.clone(), scene).unwrap();
            session.play_to(ms);
            let w = session.world();
            let t = &w.targets()[0];
            let mut view = StageView::new(&media.scripts, &room, None);
            view.trial_target(w, t, sandbag_pose(session.scene(), 0, t), bag, 0, ms);
            assert!(view.warning.is_none());
            let mut sprites = view.sprites.as_slice();
            if body == "kingNugol" {
                assert_eq!(sprites.first().unwrap().motion.id, NUGOL_BACK);
                assert_eq!(sprites.last().unwrap().motion.id, NUGOL_FRONT);
                sprites = &sprites[1..sprites.len() - 1];
            }
            let Some(color) = expected else {
                assert_eq!(sprites.len(), 1, "{body}");
                continue;
            };
            assert_eq!(sprites.len(), 5, "{body} at {ms}");
            let base = &sprites[4];
            let frame = &base.motion.frames[base.frame_index as usize];
            let transform = FrameTransform::with_spectrum(frame, base.transform, color, true, 1.);
            for s in &sprites[..4] {
                assert_eq!(s.motion.id, base.motion.id);
                assert_eq!(s.frame_index, base.frame_index);
                assert_eq!(s.facing, base.facing);
                assert_eq!(s.transform, transform, "{body} at {ms}");
                let shift =
                    (s.anchor[0] - base.anchor[0]).abs() + (s.anchor[1] - base.anchor[1]).abs();
                assert!((shift - 3.6).abs() < 0.001);
            }
        }
    }
}
