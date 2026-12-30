use super::*;
use dnf_render::FrameTransform;
use dnf_sim::world::World;

// K13 and K14 alternate white and yellow at a 500 ms period, including
// while the avatar stands still. The phase continues across skill changes.
fn edge_color(ms: f64) -> [u8; 4] {
    let distance = (ms.rem_euclid(500.) - 250.).abs();
    let blue = (127.5 + (125. - distance) * 2.).round() as u8;
    [255, 255, blue, 255]
}

// In the first unpaused 200 ms the costume itself contracts from 150%
// to 100% about the actor anchor. C16x02 stays at 132% during hit stop.
// PRE62C repeats the effect on a new armored action, even with the buff.
fn opening_scale(w: &World) -> Option<f32> {
    const DURATION: f64 = 200.;
    const RELEASE_DELAY: f64 = 24.;
    let t = w.active()?;
    // Blow Shot 02 ends on three unarmored frames. AIR220/AIR238
    // restart the silhouette at 371/372 ms on the third motion.
    // The armored 01 -> 02 transition does not restart it.
    let reacquired = t.skill() == 301 && t.index == 2;
    if !(t.index == 0 || reacquired) || t.active_ms >= DURATION + RELEASE_DELAY {
        return None;
    }
    let age = if t.stage.armor
        && w.library().frame_damage_type(&t.motion.clock.path, 0) == Some("SUPERARMOR")
    {
        t.active_ms
    } else if t.skill() == 315
        && let Some(buff) = w.buffs().get("superArmor")
        && buff.origin.cast == t.origin.cast
    {
        // C01, C07, C08, C25, MISS52/54 and PRE62/65B show the new
        // release 18..31 ms after state entry. C53 already has armor.
        w.time() - buff.start - RELEASE_DELAY
    } else {
        return None;
    };
    (0.0..DURATION)
        .contains(&age)
        .then_some((1.5 - 0.5 * age / DURATION) as f32)
}

// BAG191x02 and AIR192x02: the white rim narrows over the first
// 120 ms, then remains one source pixel wide. GOB201 keeps it through
// the pull, without restarting the flash at the throw's motion change.
fn white_radius(w: &World) -> Option<f32> {
    let t = w.active().filter(|a| a.stage.invincible)?;
    let start = if t.skill() == 288 {
        t.start
    } else {
        w.last_cast_start(t.skill()).unwrap_or(t.start)
    };
    let progress = ((w.time() - start) / 120.).clamp(0., 1.);
    Some((2. - progress) as f32)
}

impl<'a> StageView<'a> {
    pub(in crate::app::scene) fn infighter_outline(&mut self, w: &World, start: usize) {
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) || w.actor().hp <= 0 {
            return;
        }
        let immune = white_radius(w);
        let armored = w.has("superArmor") || w.active().is_some_and(|a| a.stage.armor);
        if (!armored && immune.is_none()) || CutIn::sample(w).hide_room {
            return;
        }
        let color = edge_color(w.time());
        let opening = armored.then(|| opening_scale(w)).flatten();
        let end = self.sprites.len();
        for i in start..end {
            let s = &self.sprites[i];
            let frame = &s.motion.frames[s.frame_index as usize];
            // MISS52, 315 frames 8..14. Stacking the four shifted
            // silhouettes behind a translucent costume fills its body.
            if s.transform.map_or(frame.alpha, |f| f.alpha) < 1.
                || !frame.images.iter().any(|img| img.path.contains('%'))
            {
                continue;
            }
            // MISS67: the armor silhouette contracts underneath a separate
            // white outline. The costume itself remains on top of both.
            let glow = opening.map(|factor| {
                let transform = FrameTransform::with_spectrum(frame, s.transform, color, true, 1.);
                SceneSprite { transform, ..*s }.with_object_scale(factor)
            });
            if immune.is_none() && glow.is_some() {
                self.sprites.extend(glow);
                continue;
            }
            let edge = if immune.is_some() { [255; 4] } else { color };
            let transform = FrameTransform::with_spectrum(frame, s.transform, edge, true, 1.);
            let radius = immune.unwrap_or(1.) * s.scale;
            let border = [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]].map(|[x, y]| SceneSprite {
                motion: s.motion,
                frame_index: s.frame_index,
                transform,
                anchor: [s.anchor[0] + x * radius, s.anchor[1] + y * radius],
                facing: s.facing,
                avatar: s.avatar,
                scale: s.scale,
            });
            self.sprites.extend(glow);
            self.sprites.extend(border);
        }
        let n = self.sprites.len() - end;
        self.sprites[start..].rotate_right(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn transparent_accel_drive_actor_is_not_filled_by_armor_copies() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 2.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 315);
        let outfit = actor::costume(&media.scripts, key, "job14.5").unwrap();
        let mut sc = Scenario::new(key, 0).unwrap();
        sc.inputs.clear();
        let mut s = Session::new(media.clone(), sc).unwrap();
        assert!(s.press_skill(key, 0));
        s.advance(700.);
        assert!(s.world().has("superArmor"));
        let mut view = StageView::new(&media.scripts, &room, Some(outfit));
        view.draw_actor(&s);
        let mut bodies = view
            .sprites
            .iter()
            .filter(|item| item.motion.id.ends_with("/atacceldrive_body.ani"));
        let body = bodies.next().unwrap();
        let frame = &body.motion.frames[body.frame_index as usize];
        assert!(frame.alpha < 0.3);
        assert_eq!(
            bodies.count(),
            0,
            "armor must not turn a transparent frame opaque"
        );
    }

    #[test]
    fn armor_edge_tracks_only_the_current_costume_and_clears_with_the_state() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 2.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 315);
        let outfit = actor::costume(&media.scripts, key, "job14.5").unwrap();
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        let mut s = Session::new(media.clone(), scene).unwrap();
        let count = |s: &Session| {
            let mut view = StageView::new(&media.scripts, &room, Some(outfit));
            view.draw_actor(s);
            assert!(view.warning.is_none(), "{:?}", view.warning);
            let bodies: Vec<_> = view
                .sprites
                .iter()
                .filter(|item| {
                    item.motion.frames[item.frame_index as usize]
                        .images
                        .iter()
                        .any(|im| im.path.contains('%'))
                })
                .collect();
            let center = bodies.last().unwrap();
            for copy in &bodies[..bodies.len() - 1] {
                assert_eq!(copy.motion.id, center.motion.id);
                assert_eq!(copy.frame_index, center.frame_index);
                assert_eq!(copy.facing, center.facing);
                let dx = (copy.anchor[0] - center.anchor[0]).abs();
                let dy = (copy.anchor[1] - center.anchor[1]).abs();
                assert_eq!(dx + dy, 2.);
            }
            bodies.len()
        };
        assert_eq!(count(&s), 1);
        assert!(s.press_skill(key, 0));
        s.advance(2750.);
        assert!(s.world().has("superArmor"));
        assert_eq!(count(&s), 5);
        s.input("left", true);
        s.advance(90.);
        assert_eq!(count(&s), 5);
        s.input("left", false);
        assert!(s.press_skill(SkillKey::new(14, 5, 309), 0));
        s.advance(7500.);
        assert!(!s.world().has("superArmor"));
        assert_eq!(count(&s), 1);
        s.reset();
        assert_eq!(count(&s), 1);
    }

    #[test]
    fn weaving_and_successful_grab_trace_the_invulnerable_pose_without_persistent_armor() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 2.,
            ..Default::default()
        };
        let make = |id, mobile| {
            let mut scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
            if mobile {
                scene.options["targets"] =
                    serde_json::json!([{"body":"mechanicalGoblin","dx":100}]);
            }
            Session::new(media.clone(), scene).unwrap()
        };
        let border = |s: &Session| {
            let key = s.world().selection().key;
            let outfit = actor::costume(&media.scripts, key, "job14.5").unwrap();
            let mut view = StageView::new(&media.scripts, &room, Some(outfit));
            view.draw_actor(s);
            let sprites: Vec<_> = view
                .sprites
                .iter()
                .filter(|item| {
                    item.motion.frames[item.frame_index as usize]
                        .images
                        .iter()
                        .any(|img| img.path.contains('%'))
                })
                .collect();
            let center = *sprites.last().unwrap();
            let frame = &center.motion.frames[center.frame_index as usize];
            let expected =
                FrameTransform::with_spectrum(frame, center.transform, [255; 4], true, 1.);
            sprites
                .iter()
                .filter(|copy| copy.transform == expected)
                .map(|copy| {
                    let x = (copy.anchor[0] - center.anchor[0]).abs();
                    let y = (copy.anchor[1] - center.anchor[1]).abs();
                    ((x + y) / copy.scale * 100.).round() as u32
                })
                .collect::<Vec<_>>()
        };
        let mut dodge = make(288, false);
        dodge.play_to(40.);
        let intro = border(&dodge);
        assert_eq!(intro.len(), 4);
        assert!(intro.iter().all(|v| *v > 100 && *v <= 200));
        for ms in [144., 292.] {
            dodge.play_to(ms);
            assert_eq!(border(&dodge), [100; 4]);
        }
        dodge.play_to(320.);
        assert!(dodge.world().active().is_some());
        assert!(border(&dodge).is_empty());
        let mut step = make(293, false);
        step.play_to(64.);
        assert_eq!(border(&step).len(), 4);
        step.play_to(165.);
        assert!(border(&step).is_empty());
        let mut high = Scenario::new(SkillKey::new(14, 5, 303), 2).unwrap();
        high.options["targets"] = serde_json::json!([]);
        let mut dash = Session::new(media.clone(), high).unwrap();
        dash.play_to(80.);
        assert!(opening_scale(dash.world()).is_some());
        assert_eq!(border(&dash).len(), 4);
        for mobile in [true, false] {
            let mut grab = make(291, mobile);
            grab.play_to(20.);
            assert!(border(&grab).is_empty());
            grab.play_to(156.);
            assert_eq!(border(&grab).len(), if mobile { 4 } else { 0 });
        }
    }

    fn armor_echo(s: &Session) -> Option<f32> {
        let room = RoomScript {
            view_scale: 2.4,
            ..Default::default()
        };
        let media = s.media();
        let key = s.world().selection().key;
        let outfit = actor::costume(&media.scripts, key, "job14.5").unwrap();
        let mut view = StageView::new(&media.scripts, &room, Some(outfit));
        view.draw_actor(s);
        let mut bodies = view.sprites.iter().filter(|item| {
            item.motion.frames[item.frame_index as usize]
                .images
                .iter()
                .any(|im| im.path.contains('%'))
        });
        let shadow = bodies.next()?;
        let actor = bodies.next_back()?;
        if bodies.next().is_some() {
            return None;
        }
        let factor = opening_scale(s.world()).unwrap();
        assert_eq!(shadow.scale, actor.scale);
        assert_eq!(
            shadow.transform,
            SceneSprite { ..*shadow }
                .with_object_scale(factor)
                .transform,
        );
        assert_eq!(shadow.motion.id, actor.motion.id);
        assert_eq!(shadow.frame_index, actor.frame_index);
        assert_eq!(shadow.facing, actor.facing);
        assert_eq!(shadow.anchor, actor.anchor);
        Some(factor)
    }

    #[test]
    fn blow_shot_only_reopens_the_echo_on_reacquiring_armor() {
        // AIR220/AIR238, BAG219, RED241: flash after the unarmored
        // end of motion 02, never on the 01 -> 02 hand-off.
        let media = Arc::new(Media::embedded().unwrap());
        let key = SkillKey::new(14, 5, 301);
        for (hit, prewait, second, third) in [
            (false, 0., 144., 360.),
            (true, 0., 196., 484.),
            (true, 36000., 188., 464.),
        ] {
            let mut scene = Scenario::new(key, 0).unwrap();
            scene.inputs.clear();
            if !hit {
                scene.options["targets"] = serde_json::json!([]);
            }
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.advance(prewait);
            assert!(s.press_skill(key, 0));
            s.advance(16.);
            assert!(armor_echo(&s).is_some_and(|x| x > 1.4));
            s.play_to(prewait + second + 16.);
            assert_eq!(s.world().active().unwrap().index, 1);
            assert_eq!(armor_echo(&s), None);
            s.play_to(prewait + third - 12.);
            assert!(!s.world().active().unwrap().stage.armor);
            assert_eq!(armor_echo(&s), None);
            s.play_to(prewait + third + 8.);
            assert_eq!(s.world().active().unwrap().index, 2);
            assert!(armor_echo(&s).is_some_and(|x| x > 1.44));
            s.play_to(prewait + third + 100.);
            assert!(armor_echo(&s).is_some_and(|x| (x - 1.25).abs() <= 0.02));
            s.play_to(prewait + third + 326.);
            assert_eq!(armor_echo(&s), None);
        }
    }

    #[test]
    fn armor_echo_follows_the_opening_pose_and_freezes_on_contact() {
        // C16x02 and MISS38 share an initial 1.50x silhouette. The
        // empty swing keeps shrinking through the 60 ms contact stop.
        let media = Arc::new(Media::embedded().unwrap());
        let key = SkillKey::new(14, 5, 311);
        for (dir, hit) in [(1, false), (1, true), (-1, true)] {
            let mut scene = Scenario::new(key, 1).unwrap();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if hit {
                serde_json::json!([{"dx":100, "mode":"lock"}])
            } else {
                serde_json::json!([])
            };
            let mut s = Session::new(media.clone(), scene).unwrap();
            for (at, ratio) in [
                (4., 1.50),
                (80., if hit { 1.32 } else { 1.30 }),
                (120., if hit { 1.32 } else { 1.20 }),
            ] {
                s.play_to(at);
                let observed = armor_echo(&s).unwrap();
                assert!((observed - ratio).abs() < 0.026, "t={at} ratio={observed}");
            }
            s.play_to(275.);
            assert_eq!(armor_echo(&s), None);
            s.play_to(670.);
            assert_eq!(armor_echo(&s), None);
        }
    }

    #[test]
    fn fresh_release_can_flash_armor_without_restarting_on_a_buff_refresh() {
        let media = Arc::new(Media::embedded().unwrap());
        let key = SkillKey::new(14, 5, 315);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        let mut s = Session::new(media, scene).unwrap();
        assert!(s.press_skill(key, 0));
        s.advance(12.);
        assert_eq!(armor_echo(&s), None);
        s.advance(20.);
        assert!(armor_echo(&s).is_some_and(|ratio| ratio > 1.45));
        s.advance(2472.);
        s.refresh_cooldowns();
        assert!(s.press_skill(key, 0));
        s.advance(32.);
        assert_eq!(armor_echo(&s), None);
        s.advance(2472.);
        assert!(s.press_skill(SkillKey::new(14, 5, 302), 2));
        s.advance(16.);
        assert!(armor_echo(&s).is_some_and(|ratio| ratio > 1.43));
    }

    #[test]
    fn gold_white_cycle_is_independent_of_attack_frame_and_returns_after_500_ms() {
        for t in [0., 38., 124., 295., 438.] {
            assert_eq!(edge_color(t), edge_color(t + 500.));
        }
        assert_eq!(edge_color(0.), [255, 255, 0, 255]);
        assert_eq!(edge_color(250.), [255, 255, 255, 255]);
        assert!((120..=135).contains(&edge_color(125.)[2]));
    }
}
