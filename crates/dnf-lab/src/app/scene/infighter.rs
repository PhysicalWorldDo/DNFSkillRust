use super::*;
mod awakening;
pub(super) mod gauge;
pub(super) mod spirit;

#[derive(Default)]
pub(super) struct CutIn {
    pub fade_room: bool,
    pub hide_room: bool,
    pub hide_targets: bool,
    pub focus: Option<awakening::Focus>,
}

impl CutIn {
    pub(super) fn sample(world: &dnf_sim::world::World) -> Self {
        // The passive full-charge flash runs on a separate ANI clock. It can
        // start between casts and finish while another skill is playing.
        // The training master belongs behind the 299 portrait, including
        // the part of the wipe that continues beyond the caster's recovery.
        let room = || Self {
            fade_room: spirit::Backdrop::sample(world).is_some()
                || (world.flag("infighterAggressive")
                    && world.screen_flashes(false).any(|(c, _)| c[..3] == [0; 3])),
            ..Self::default()
        };
        let Some(track) = actor_motion_for_scene(world) else {
            return room();
        };
        match track.request().key {
            // The training master darkens with the room under Imperium
            // Rage. The target and actor stay visible above the first fade.
            key if key == SkillKey::new(14, 5, 307) => Self {
                fade_room: world.screen_flashes(false).any(|(c, _)| c[..3] == [0; 3]),
                ..Self::default()
            },
            // Before hideMapObject, the 60 ms flash darkens map NPCs with
            // the floor. C08/B01/C16: monk and banner agree within 0.21%.
            key if key == SkillKey::new(14, 5, 316) && track.index == 0 && track.frame == 0 => {
                Self {
                    fade_room: true,
                    ..Self::default()
                }
            }
            key if key == SkillKey::new(14, 5, 316) => Self {
                fade_room: false,
                hide_room: true,
                hide_targets: true,
                focus: Some(awakening::Focus::sample(world, track)),
            },
            // Only the released Vehemens motion hides the room. Read the
            // active ANI even if the Tension buff expires during the cast.
            key if key == SkillKey::new(14, 5, 313)
                && track
                    .motion
                    .markers
                    .iter()
                    .filter(|m| m.frame <= track.frame)
                    .filter(|m| matches!(m.tag.as_str(), "hideMapObject" | "releaseMapObject"))
                    .max_by_key(|m| m.frame)
                    .is_some_and(|m| m.tag == "hideMapObject") =>
            {
                Self {
                    hide_room: true,
                    ..Self::default()
                }
            }
            _ => room(),
        }
    }
}

mod totem;
mod training;

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn vp_reach_does_not_resize_the_infighter_or_costume() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.59375,
            ..Default::default()
        };
        for (id, vp, size) in [
            (302, 1, 1.5),
            (304, 1, 1.4),
            (308, 1, 1.4),
            (309, 2, 1.3),
            (311, 1, 1.3),
            (312, 1, 1.7),
        ] {
            let key = SkillKey::new(14, 5, id);
            let costume = actor::costume(&media.scripts, key, "job14.5").unwrap();
            let mut session = Session::new(media.clone(), Scenario::new(key, vp).unwrap()).unwrap();
            session.play_to(72.);
            let track = session.world().active().unwrap();
            assert_eq!(track.scale, size, "{id}");
            let mut view = StageView::new(&media.scripts, &room, Some(costume));
            view.draw_actor(&session);
            let mut bodies = view
                .sprites
                .iter()
                .filter(|s| s.motion.id == track.motion.clock.path);
            // At 72 ms the armor flash is drawn behind the real costume.
            let shadow = bodies.next().unwrap();
            let actor = bodies.next().unwrap();
            assert!(bodies.next().is_none());
            assert_eq!(shadow.scale, room.view_scale);
            assert_eq!(actor.scale, room.view_scale);
            assert_ne!(actor.transform, shadow.transform);
            let enlarged = SceneSprite { ..*actor }.with_object_scale(size as f32);
            assert_ne!(actor.transform, enlarged.transform, "{id} VP{vp}");
        }
    }

    #[test]
    fn tension_bottom_flash_dims_npcs_even_when_no_skill_is_active() {
        // K70 at +4 ms: the monk retains 35.32%, the banner 35.33%.
        let media = Arc::new(Media::embedded().unwrap());
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut s = Session::new(media, scene).unwrap();
        s.advance(34999.);
        assert!(!CutIn::sample(s.world()).fade_room);
        s.advance(5.);
        let w = s.world();
        assert!(w.active().is_none());
        assert!(w.flag("infighterAggressive"));
        assert_eq!(w.screen_flashes(false).next().unwrap().0, [0, 0, 0, 165]);
        let released = CutIn::sample(w);
        assert!(released.fade_room);
        assert!(!released.hide_room && !released.hide_targets);
        s.advance(615.);
        assert!(CutIn::sample(s.world()).fade_room);
        s.advance(235.);
        assert!(s.world().flag("infighterAggressive"));
        assert!(!CutIn::sample(s.world()).fade_room);
    }

    #[test]
    fn imperium_rage_keeps_the_target_and_actor_above_the_room_fade() {
        let media = Arc::new(Media::embedded().unwrap());
        let scene = Scenario::new(SkillKey::new(14, 5, 307), 0).unwrap();
        let mut session = Session::new(media, scene).unwrap();
        for ms in [64., 560., 1240., 2040., 2240., 2380., 2800.] {
            session.play_to(ms);
            let view = CutIn::sample(session.world());
            assert_eq!(view.fade_room, ms < 2300.);
            assert!(!view.hide_room && !view.hide_targets);
            assert_eq!(session.world().targets().len(), 1);
        }
    }

    #[test]
    fn ordinary_vehemens_keeps_the_room_and_pugnus_hides_it_without_removing_the_target() {
        let media = Arc::new(Media::embedded().unwrap());
        for (id, at) in [(313, 800.), (316, 3000.)] {
            let scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
            let mut session = Session::new(media.clone(), scene).unwrap();
            assert!(!CutIn::sample(session.world()).hide_room);
            for ms in [30., 76.] {
                session.play_to(ms);
                let opening = CutIn::sample(session.world());
                assert_eq!(opening.fade_room, id == 316);
                assert!(!opening.hide_room && !opening.hide_targets);
                if opening.fade_room {
                    let (color, _) = session.world().screen_flashes(false).next().unwrap();
                    assert_eq!(&color[..3], &[0; 3]);
                    assert_eq!(color[3] == 255, ms > 60.);
                }
            }
            session.play_to(at);
            let view = CutIn::sample(session.world());
            assert!(!view.fade_room);
            assert_eq!(view.hide_room, id == 316);
            assert_eq!(view.hide_targets, id == 316);
            assert_eq!(view.focus.is_some(), id == 316);
            assert_eq!(session.world().targets().len(), 1);
            session.play_to(session.scene().until);
            assert!(!CutIn::sample(session.world()).hide_room);
            assert!(!CutIn::sample(session.world()).fade_room);
        }
    }
}
