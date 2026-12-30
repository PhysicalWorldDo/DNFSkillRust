use super::*;

mod aura;
mod outline;
mod screen;

const TOTEM: &str =
    "character/priest/effect/animation/atwilloffist/weaponobject/infightertotem.ani";

const ACTIVE: &str =
    "character/priest/effect/animation/atwilloffist/weaponobject/infightertotemrelease.ani";

const CHANGE: &str =
    "character/priest/effect/animation/atwilloffist/weaponobject/atwilloffistweaponeffectchange";

impl<'a> StageView<'a> {
    fn totem_flash(&mut self, pose: Pose, age: f64, red: bool, side: &str) {
        let color = if red { "a" } else { "b" };
        let path = format!("{CHANGE}{color}{side}_00.ani");
        let Some(clip) = self.scripts.motion(&path) else {
            self.warning
                .get_or_insert_with(|| format!("缺少图腾切换动画 {path}"));
            return;
        };
        self.timed_layer(clip, pose, age, 1., false);
    }

    /// BAG191, BAG219, UI0/1/2: the planted weapon occludes the actor
    /// and ordinary punch flashes. The bottom loop stays on the ground.
    /// Foreground bursts pass over the pole as one complete ANI tree.
    pub(in crate::app::scene) fn infighter_weapon(
        &mut self,
        session: &'a Session,
    ) -> Option<SceneSprite<'a>> {
        let first = self.sprites.len();
        self.infighter_totem(session);
        // Preserve the resident order while the room is at rest.
        actor_motion_for_scene(session.world())?;
        let pole = self.sprites[first..]
            .iter()
            .position(|s| matches!(s.motion.id.as_str(), TOTEM | ACTIVE))?;
        Some(self.sprites.remove(first + pole))
    }

    fn infighter_totem(&mut self, session: &'a Session) {
        let w = session.world();
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) || w.actor().hp <= 0 {
            return;
        }
        // CN 56.8.12, room 7142. At 1.59375x the resting weapon is 111 px
        // ahead. It stays next to the bag as the actor advances and turns.
        let spawn = session.initial_pose();
        let pose = Pose {
            x: dnf_sim::world::edge(spawn.x + 70. * f64::from(spawn.dir)),
            z: 0.,
            ..spawn
        };
        // K16 W switches both light layers together. The pole stays on
        // its original ground position, independent of avatar movement.
        let red = w.flag("infighterAggressive");
        let (path, since) = if red {
            (ACTIVE, w.var("infighterReleaseStart"))
        } else {
            (TOTEM, w.var("infighterReleaseEnd"))
        };
        // K16 and K70. The paired change clips run once, with a fresh
        // floor loop underneath. The gauge keeps its old icon through
        // most of its exit, so its displayed digits are not a clock here.
        let elapsed = (w.time() - since).max(0.);
        let transition = (red || since > 0.) && elapsed < 900.;
        if transition {
            self.totem_flash(pose, elapsed, red, "bottom");
        }
        self.resident_layer(Resident {
            pose,
            path,
            frame: None,
            elapsed,
            separate: None,
        });
        if transition && elapsed < 720. {
            self.totem_flash(pose, elapsed, red, "front");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn the_weapon_covers_ordinary_punches_but_not_foreground_bursts() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        // Windows from BAG219, UI0, C25x01, BAG260x00 and C53x00.
        // Each pair exercises an actual effect root on the frame in question.
        for (skill, variant, ms, clip, above) in [
            (298, 0, 156., "atfaketwistfront_04", false),
            (301, 0, 96., "atblowshotshock01_01", false),
            (301, 0, 712., "atblowshotshock03front_02", false),
            (307, 0, 180., "atimperiumrage01hit_14", false),
            (297, 0, 152., "atdivinecrushfront_04", true),
            (300, 0, 660., "atmasspistolb_11", true),
            (305, 0, 640., "atgiganticcannonnewfinisha_05", true),
            (309, 0, 264., "atviolentcrush01hit_10", true),
            (311, 0, 1060., "atbrutalcombinationfinish_09", true),
            (312, 1, 704., "atfatalimpact03front_11", true),
            (313, 0, 480., "atarderevehemensfront_31", true),
            (315, 0, 100., "attensionfullchargefront_08", true),
            (315, 0, 756., "atacceldrivefront2nd_14", false),
        ] {
            let mut scenario = Scenario::new(SkillKey::new(14, 5, skill), variant).unwrap();
            scenario.options["targets"] = serde_json::json!([{"mode":"lock","dx":100}]);
            let mut session = Session::new(media.clone(), scenario).unwrap();
            session.play_to(ms);
            let w = session.world();
            let fx = w
                .effects()
                .iter()
                .find(|fx| {
                    fx.track
                        .motion
                        .clock
                        .path
                        .ends_with(&format!("/{clip}.ani"))
                })
                .unwrap_or_else(|| panic!("{skill} {clip} at {ms}"));
            let mut view = StageView::new(&media.scripts, &room, None);
            let pole = view.infighter_weapon(&session).expect("planted weapon");
            let first = view.sprites.len();
            view.foreground(&[(fx.depth, &fx.track, fx.separate)], Some(pole));
            assert!(view.warning.is_none(), "{skill} {:?}", view.warning);
            let drawn = &view.sprites[first..];
            assert!(drawn.len() >= 2, "no visible frame for {clip}");
            let found = drawn
                .iter()
                .position(|sp| matches!(sp.motion.id.as_str(), TOTEM | ACTIVE));
            assert_eq!(
                found,
                Some(if above { 0 } else { drawn.len() - 1 }),
                "{skill} {clip}"
            );
        }
    }

    #[test]
    fn both_rage_directions_put_the_pole_above_the_punch_and_keep_the_floor_below_it() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 307);
        for (dir, prewait, path) in [(1, 0., TOTEM), (-1, 36000., ACTIVE)] {
            let mut scene = Scenario::new(key, 0).unwrap();
            scene.inputs.clear();
            scene.options["x"] = 720.into();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = serde_json::json!([{"mode":"lock","x":720 + 100 * dir}]);
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.advance(prewait);
            assert!(s.press_skill(key, 0));
            for ms in [38., 181., 416., 748., 998., 2139., 2224., 3000.] {
                s.play_to(prewait + ms);
                let mut view = StageView::new(&media.scripts, &room, None);
                let weapon = view.infighter_weapon(&s);
                let pole = |sp: &&SceneSprite<'_>| matches!(sp.motion.id.as_str(), TOTEM | ACTIVE);
                assert!(view.warning.is_none());
                if ms == 3000. {
                    assert!(weapon.is_none());
                    assert_eq!(view.sprites.iter().filter(pole).count(), 1);
                    continue;
                }
                assert!(
                    view.sprites
                        .iter()
                        .any(|sp| sp.motion.id.contains("bottom"))
                );
                assert_eq!(view.sprites.iter().filter(pole).count(), 0);
                let weapon = weapon.unwrap();
                assert_eq!(weapon.motion.id, path);
                assert_eq!(weapon.anchor[0], 720. + 70. * dir as f32);
            }
        }
    }

    #[test]
    fn totem_flashes_only_when_tension_changes_and_does_not_restart_on_spend() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 315);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        let mut s = Session::new(media.clone(), scene).unwrap();
        let sample = |s: &Session, phase: &str, n: usize| {
            let mut view = StageView::new(&media.scripts, &room, None);
            view.infighter_totem(s);
            assert!(view.warning.is_none(), "{:?}", view.warning);
            let flashes: Vec<_> = view
                .sprites
                .iter()
                .filter(|item| item.motion.id.contains("weaponeffectchange"))
                .collect();
            assert_eq!(flashes.len(), n, "at {}", s.world().time());
            for sp in flashes {
                assert!(sp.motion.id.contains(phase), "{}", sp.motion.id);
                assert_eq!(sp.anchor[0], s.initial_pose().x as f32 + 70.);
            }
        };
        sample(&s, "", 0);
        assert!(s.press_skill(key, 0));
        s.advance(100.);
        sample(&s, "changea", 3);
        s.advance(700.);
        sample(&s, "changeabottom", 2);
        s.advance(2400.);
        sample(&s, "", 0);
        assert!(s.press_skill(SkillKey::new(14, 5, 309), 0));
        s.advance(1400.);
        sample(&s, "", 0);
        let end = s.world().var("infighterTensionDeadline");
        assert!(end > s.world().time());
        s.advance(end - s.world().time() + 120.);
        sample(&s, "changeb", 3);
        s.advance(840.);
        sample(&s, "", 0);
        s.reset();
        sample(&s, "", 0);
    }

    #[test]
    fn tension_ignition_switches_both_totem_layers_without_moving_the_weapon() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 315);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(media.clone(), scene).unwrap();
        let anchor = session.initial_pose().x as f32 + 70.;
        let check = |s: &Session, red: bool| {
            let mut view = StageView::new(&media.scripts, &room, None);
            view.infighter_totem(s);
            assert!(view.warning.is_none(), "{:?}", view.warning);
            let paths: Vec<_> = view
                .sprites
                .iter()
                .map(|sp| sp.motion.id.as_str())
                .collect();
            assert_eq!(paths.len(), 4, "{paths:?}");
            assert!(view.sprites.iter().all(|sp| sp.anchor[0] == anchor));
            let loop_key = if red { "weaponloopb" } else { "weaponloopa" };
            assert!(
                paths[0].contains(loop_key)
                    && paths[1].contains(loop_key)
                    && paths[3].contains(loop_key),
                "{paths:?}"
            );
            assert!(paths[2].contains("infightertotem"));
        };
        check(&session, false);
        assert!(session.press_skill(key, 0));
        session.advance(3200.);
        check(&session, true);
        assert!(session.press_skill(SkillKey::new(14, 5, 309), 0));
        session.advance(2500.);
        check(&session, true);
        session.advance(5200.);
        check(&session, false);
        session.reset();
        check(&session, false);
    }

    #[test]
    fn planted_totem_keeps_its_position_and_clock_through_movement() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 286);
        let outfit = actor::costume(&media.scripts, key, "job14.5").unwrap();
        assert_eq!(outfit.id, "trial7142.job14.5");
        assert!(outfit.layers.iter().all(|layer| layer.kind != 12));
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["x"] = 700.into();
        scene.options["y"] = 220.into();
        scene.options["dir"] = (-1).into();
        let mut session = Session::new(media.clone(), scene).unwrap();
        let check = |session: &Session, frame| {
            let mut view = StageView::new(&media.scripts, &room, Some(outfit));
            view.infighter_totem(session);
            assert!(view.warning.is_none(), "{:?}", view.warning);
            assert_eq!(view.sprites.len(), 4);
            assert!(view.sprites.iter().all(|s| s.anchor == [630., 220.]));
            assert_eq!(view.sprites[0].frame_index, frame);
            assert_eq!(view.sprites[1].frame_index, frame);
            assert_eq!(view.sprites[2].motion.id, TOTEM);
            assert_eq!(view.sprites[2].frame_index, 0);
            assert_eq!(view.sprites[3].frame_index, frame);
        };
        check(&session, 0);
        session.input("right", true);
        session.advance(120.);
        assert!(session.world().actor().pose.x > 700.);
        check(&session, 2);
        session.reset();
        check(&session, 0);
    }
}
