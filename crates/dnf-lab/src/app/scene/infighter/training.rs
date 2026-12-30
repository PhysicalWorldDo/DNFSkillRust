use super::*;
use dnf_sim::world::Target;

mod guide;

// Monster 109015602 uses Stay_Training.act, whose on-set behavior changes
// the image in Stay.ani from skasa_p1.img to the second-phase skin.
const SKASA: &str = "contents/2022/bakalraid/monster/skasa/animation/stay.ani";
const NUGOL_BACK: &str = "monster/poongjintrainingroom/kingnugol/animation/staystones_b.ani";
const NUGOL_FRONT: &str = "monster/poongjintrainingroom/kingnugol/animation/staystones_f.ani";

impl<'a> StageView<'a> {
    pub(in crate::app::scene) fn training_target(
        &mut self,
        target: &Target,
        pose: Pose,
        bag: &'a MotionScript,
        idle: u32,
        ms: f64,
    ) {
        if let Some((name, cell)) = target.training_motion() {
            // KingNugol/Action/Stay.act orders the two stationary stone
            // layers at depths -1 and +1 around the animated body.
            let mut draw = |id: &str, frame| {
                if let Some(motion) = self.scripts.motion(id) {
                    self.sprite(motion, frame, pose, 1., None);
                } else {
                    self.warning
                        .get_or_insert_with(|| format!("缺少训练目标动作 {id}"));
                }
            };
            if target.is_king_nugol() {
                draw(NUGOL_BACK, 0);
            }
            draw(name, cell as u32);
            if target.is_king_nugol() {
                draw(NUGOL_FRONT, 0);
            }
            return;
        }
        if !target.is_skasa_training() {
            self.sprite(bag, idle, pose, 1., None);
            return;
        }
        let Some(motion) = self.scripts.motion(SKASA) else {
            self.warning
                .get_or_insert_with(|| format!("缺少冰龙动作 {SKASA}"));
            return;
        };
        self.timed_layer(motion, pose, ms, 1., true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn balrog_uses_the_frame_hull_and_scale_of_the_rendered_pose() {
        let media = Arc::new(Media::embedded().unwrap());
        let bag = media
            .scripts
            .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
            .unwrap();
        let mut scene = Scenario::new(SkillKey::new(14, 5, 312), 0).unwrap();
        scene.options["targets"] = json!([{"body":"balrog","dx":100}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        let mut view = StageView::new(&media.scripts, &room, None);
        for (ms, expected, height) in [
            (0., 0, 134.),
            (408., 32, 116.),
            (722., 32, 119.),
            (916., 33, 144.),
            (1312., 34, 92.),
            (1888., 35, 88.),
            (2328., 36, 17.),
        ] {
            s.play_to(ms);
            view.sprites.clear();
            let t = &s.world().targets()[0];
            view.training_target(t, sandbag_pose(s.scene(), 0, t), bag, 0, ms);
            assert!(view.warning.is_none());
            assert_eq!(view.sprites.len(), 1);
            let sprite = &view.sprites[0];
            let f = &sprite.motion.frames[sprite.frame_index as usize];
            assert_eq!(sprite.motion.id, t.training_motion().unwrap().0);
            assert_eq!(f.images[0].index, expected, "{ms}");
            assert!(f.images[0].path.ends_with("/balrog/balrog.img"));
            assert_eq!(f.scale, [0.75, 0.8]);
            assert_eq!(f.damage_boxes[0].height, height, "{ms}");
        }
    }

    #[test]
    fn nugol_stones_bracket_the_same_body_cell_used_by_the_lift() {
        let media = Arc::new(Media::embedded().unwrap());
        let bag = media
            .scripts
            .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
            .unwrap();
        let mut scene = Scenario::new(SkillKey::new(14, 5, 312), 0).unwrap();
        scene.options["targets"] = json!([{"body":"kingNugol","dx":100}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        let mut view = StageView::new(&media.scripts, &room, None);
        for (ms, expected) in [
            (0., 9),
            (160., 10),
            (380., 9),
            (556., 9),
            (680., 9),
            (958., 11),
        ] {
            s.play_to(ms);
            view.sprites.clear();
            let t = &s.world().targets()[0];
            view.training_target(t, sandbag_pose(s.scene(), 0, t), bag, 0, ms);
            assert!(view.warning.is_none());
            assert_eq!(view.sprites.len(), 3);
            assert!(view.sprites.iter().all(|s| s.facing == -1));
            assert_eq!(view.sprites[0].motion.id, NUGOL_BACK);
            assert_eq!(view.sprites[2].motion.id, NUGOL_FRONT);
            let body = &view.sprites[1];
            let frame = &body.motion.frames[body.frame_index as usize];
            assert_eq!(body.motion.id, t.training_motion().unwrap().0);
            assert_eq!(frame.images[0].index, expected, "{ms}");
            assert_eq!(frame.damage_boxes.len(), 3);
            assert_eq!(frame.offset, [-214., -290.]);
            assert_eq!(frame.scale, [1.5; 2]);
        }
    }

    #[test]
    fn goblin_down_uses_its_own_collision_boxes_even_on_shared_image_cells() {
        let media = Media::embedded().unwrap();
        for (name, cells, counts) in [
            ("stay", &[0][..], &[6][..]),
            ("damage1", &[6], &[5]),
            ("damage2", &[7], &[4]),
            ("down", &[6, 7, 8, 9, 10], &[5, 1, 1, 1, 1]),
            ("sit", &[11], &[4]),
        ] {
            let path = format!("monster/poongjintrainingroom/hmecagoblin/animation/{name}.ani");
            let m = media.scripts.motion(&path).unwrap();
            assert_eq!(m.frames.len(), cells.len());
            for (i, f) in m.frames.iter().enumerate() {
                assert_eq!(f.images[0].index, cells[i]);
                assert_eq!(f.duration_ms, 80.);
                assert_eq!(f.scale, [1.2; 2]);
                assert_eq!(f.offset, [-123., -197.]);
                assert_eq!(f.damage_boxes.len(), counts[i]);
            }
            if name == "down" {
                let b = m.frames[1].damage_boxes[0];
                assert_eq!(
                    [b.x, b.y, b.z, b.width, b.depth, b.height],
                    [-42., -15., 27., 20., 30., 56.]
                );
            }
        }
    }

    #[test]
    fn goblin_renders_the_same_cell_as_its_collision_clock() {
        let media = Arc::new(Media::embedded().unwrap());
        let bag = media
            .scripts
            .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
            .unwrap();
        let mut scene = Scenario::new(SkillKey::new(14, 5, 312), 0).unwrap();
        scene.options["targets"] = json!([{"body":"mechanicalGoblin","dx":100}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        let mut view = StageView::new(&media.scripts, &room, None);
        for (ms, expected) in [(0., 0), (164., 6), (280., 7), (340., 8), (820., 0)] {
            s.play_to(ms);
            view.sprites.clear();
            let t = &s.world().targets()[0];
            view.training_target(t, sandbag_pose(s.scene(), 0, t), bag, 0, ms);
            let sprite = &view.sprites[0];
            assert_eq!(sprite.facing, -1);
            assert_eq!(sprite.motion.id, t.goblin_motion().unwrap().0);
            assert_eq!(
                sprite.motion.frames[sprite.frame_index as usize].images[0].index,
                expected
            );
        }
    }

    #[test]
    fn skasa_keeps_its_direction_clock_and_body_next_to_an_ordinary_bag() {
        let media = Arc::new(Media::embedded().unwrap());
        let bag = media
            .scripts
            .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
            .unwrap();
        let mut scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
        scene.options["targets"] = json!([
             {"body":"skasaTraining","calibration":"cn7142","dx":100},
             {"id":"ordinary","mode":"lock","dx":100}
        ]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        let mut view = StageView::new(&media.scripts, &room, None);
        for ms in [0., 139., 140., 420., 1260., 1399., 1400., 1681.] {
            view.sprites.clear();
            for (i, t) in s.world().targets().iter().enumerate() {
                view.training_target(t, sandbag_pose(s.scene(), i, t), bag, 0, ms);
            }
            assert!(view.warning.is_none());
            assert_eq!(view.sprites.len(), 2);
            let dragon = &view.sprites[0];
            assert_eq!(dragon.motion.id, SKASA);
            assert_eq!(dragon.facing, -1);
            let index = (ms / 140.) as u32 % 10;
            assert_eq!(dragon.frame_index, index);
            let frame = &dragon.motion.frames[index as usize];
            assert_eq!(frame.images[0].index, index);
            assert!(frame.images[0].path.ends_with("/skasa_p2.img"));
            assert_eq!(frame.offset, [-1300., -1187.]);
            let b = frame.damage_boxes[0];
            assert_eq!(
                [b.x, b.y, b.z, b.width, b.depth, b.height],
                [-119., -17., -50., 618., 55., 463.]
            );
            assert_eq!(view.sprites[1].motion.id, bag.id);
        }
        for (ms, count) in [(4300., 0), (4460., 1), (5332., 1), (5350., 0)] {
            s.play_to(ms);
            view.sprites.clear();
            view.infighter_copy(&s, bag, 0);
            assert_eq!(view.sprites.len(), count);
            if let Some(copy) = view.sprites.first() {
                assert_eq!(copy.motion.id, SKASA);
                assert_eq!(copy.facing, -1);
            }
        }
    }
}
