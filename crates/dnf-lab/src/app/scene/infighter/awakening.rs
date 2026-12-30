//! The skill-cutscene marker opens a separate UI motion. Its clock is
//! independent of the actor's current animation rate and hit stop.
use super::*;
use dnf_sim::world::World;

// etc/ultimateskillcutscene.etc binds 14:5:316 to this motion at (0,0),
// with no horizontal flip or travel, centered in widescreen.
const PORTRAIT: &str = "etc/ultimateskillani/atpriest_infighter_neo.ani";
const IMPERIUM: &str = "etc/ultimateskillani/atpriest_infighter.ani";
const ARDERE: &str = "etc/ultimateskillani/atpriest_vehemens.ani";
const ARDERE_RELEASED: &str = "etc/ultimateskillani/atpriest_vehemens_tension.ani";
// The UI paints the first cel immediately, then advances its own clock.
// From the first visible cel (not the queued input), AIR221, BAG219,
// REDBAG224 and C08 have median later-cell offsets of 28, 23, 25 and
// 22 ms over the ANI delays. Keep the measured hold local to this UI.
const PORTRAIT_FIRST_HOLD_MS: f64 = 25.;
const END_COVER: &str =
    "character/priest/effect/animation/atpugnusvoluntatis/attackb/atpugnusvoluntatisendcovernew_";

// 14:5:307 [start position] and [move dir] from UltimateSkillCutscene.
// Moving entries use pixels per 100 ms. A repeated destination holds
// the portrait for the specified milliseconds. Only this UI timer runs
// at 60 Hz, including the two updates that enter and leave the hold.
fn imperium_x(ms: f64) -> Option<f32> {
    const STEP: f64 = 1000. / 60.;
    // BAG219 / RED231: the first visible travel updates lead to x=-230
    // at 52–60 ms. The stationary part ends at 1014–1023 ms.
    let mut ticks = ((ms - PORTRAIT_FIRST_HOLD_MS) / STEP).floor();
    if ticks < 0. {
        return None;
    }
    let mut x = -400_f64;
    for (to, speed) in [
        (-5., 500.),
        (7., 50.),
        (-5., 50.),
        (-5., 800.),
        (7., 50.),
        (-400., 500.),
    ] {
        let step = speed * STEP / 100.;
        let duration = if x == to {
            (speed / STEP).round() + 2.
        } else {
            ((to - x).abs() / step).ceil()
        };
        if ticks < duration {
            let travel = (to - x).clamp(-step * ticks, step * ticks);
            return Some((x + travel) as f32);
        }
        ticks -= duration;
        x = to;
    }
    None
}

// Camera fit against the world layers, excluding the damage digits and HUD.
// C08 and MISS51 agree on a 400 / 600 vertical pivot and the zoom break
// at the end of the 240 ms shake in ATPugnusVoluntatisAttackANewCam.
pub(in crate::app::scene) struct Focus {
    zoom: f32,
    shake: [f32; 2],
}

impl Focus {
    pub(super) fn sample(w: &World, track: &Track) -> Self {
        let zoom = if track.marker(0, "copyMonster").is_some() {
            let ms = track.elapsed;
            if ms < 240. {
                1.2 - 0.13 * ms / 240.
            } else {
                1. + 0.07 * (1. - (ms - 240.) / (track.limit - 240.).max(1.)).clamp(0., 1.)
            }
        } else {
            1.
        };
        Self {
            zoom: zoom as f32,
            shake: w.screen_shake(),
        }
    }

    pub(in crate::app::scene) fn project(
        &self,
        sprite: &mut SceneSprite<'_>,
        actor: [f32; 2],
        room: &RoomScript,
    ) {
        let [width, height] = room.canvas.map(|dim| dim as f32);
        let center = [width * 0.5, height * 2. / 3.];
        // Both incoming anchors have already undergone the same world pan.
        // Their difference is stable, even at the edge of the training room.
        sprite.anchor = std::array::from_fn(|i| {
            center[i] + (sprite.anchor[i] - actor[i]) * self.zoom + self.shake[i] * room.view_scale
        });
        sprite.scale *= self.zoom;
    }
}

impl<'a> StageView<'a> {
    // C08: finish numbers are visible before the cover, washed out with
    // the scene, then visible again through gaps in EndTransition.img.
    // The cover track outlives the actor. Keep the digit ages continuous.
    pub(in crate::app::scene) fn infighter_end_cover(&mut self, digits: &mut Vec<SceneSprite<'a>>) {
        let Some(index) = self
            .sprites
            .iter()
            .position(|sprite| sprite.motion.id.starts_with(END_COVER))
        else {
            return;
        };
        // EndTransition is a screen overlay. In B01 and C08 the room
        // returns at y=1092, but the diagonal cuts stay at y=720 on a
        // 1440p canvas, independent of the actor camera and any hit.
        let center = self.room.canvas.map(|size| size as f32 * 0.5);
        for layer in &mut self.sprites[index..] {
            if layer.motion.id.starts_with(END_COVER) {
                layer.anchor = center;
            }
        }
        if digits.is_empty() {
            return;
        }
        for i in &mut self.rx_overlays {
            if *i >= index {
                *i += digits.len();
            }
        }
        self.sprites.splice(index..index, digits.drain(..));
    }

    // copyMonster and deleteMonster enclose one visual representative of the
    // attack2 contacts. Do not turn it into an additional simulation target.
    pub(in crate::app::scene) fn infighter_copy(
        &mut self,
        session: &Session,
        target_motion: &'a MotionScript,
        idle: u32,
    ) {
        let w = session.world();
        let Some(actor) = w.active() else { return };
        if actor.request().key != SkillKey::new(14, 5, 316)
            || actor.marker(0, "copyMonster").is_none()
            || actor
                .motion
                .markers
                .iter()
                .any(|m| m.tag == "deleteMonster" && actor.frame >= m.frame)
        {
            return;
        }
        let victim = w
            .objects()
            .iter()
            .map(|o| &o.track)
            .find(|t| t.origin.cast == actor.origin.cast && t.object == Some(109137634))
            .and_then(|t| {
                t.first_contact.keys().find_map(|&i| {
                    let target = w.targets().get(i)?;
                    (target.hp > 0).then(|| (target, sandbag_pose(session.scene(), i, target)))
                })
            });
        if let Some((target, victim)) = victim {
            // The fixed bag's support is on the right in C08 and C16. Its
            // base projects about 19 px below the pivot at a 2.4x room scale.
            let mut pose = actor.pose;
            pose.dir = victim.dir;
            if !target.is_skasa_training() {
                pose.z -= 8.;
            }
            self.training_target(target, pose, target_motion, idle, w.time());
        }
    }

    pub(in crate::app::scene) fn infighter_portrait(
        &mut self,
        w: &World,
    ) -> Option<SceneSprite<'a>> {
        let track = w.active()?;
        let key = track.request().key;
        if (key.job, key.branch) != (14, 5) {
            return None;
        }
        let [width, height] = self.room.canvas.map(|v| v as f32);
        let scale = height / 600.;
        if key.id == 307 {
            let ms = w.time() - w.last_cast_start(key.id)?;
            let facing = w.last_cast_pose(key.id)?.dir;
            let x = imperium_x(ms)? * scale;
            let Some(motion) = self.scripts.motion(IMPERIUM) else {
                self.warning
                    .get_or_insert_with(|| format!("缺少觉醒立绘 {IMPERIUM}"));
                return None;
            };
            return Some(SceneSprite {
                motion,
                frame_index: self
                    .animations
                    .clock(motion, 1.)?
                    .frame_at(ms, false)?
                    .frame as u32,
                transform: None,
                anchor: [if facing == 1 { x } else { width - x }, 480. * scale],
                facing,
                avatar: None,
                scale,
            });
        }
        if track.index != 0 {
            return None;
        }
        // ultimateskillcutscene.etc: both Vehemens portraits have a
        // screen-left origin. Their -1066 offset and negative X scale
        // already mirror the cropped IMG. Do not flip with the actor.
        let (path, left) = match (key.id, track.marker(0, "skill cutscene")?) {
            (313, [1.]) => (ARDERE, true),
            (313, [2.]) => (ARDERE_RELEASED, true),
            (316, [1.]) => (PORTRAIT, false),
            _ => return None,
        };
        let Some(motion) = self.scripts.motion(path) else {
            self.warning
                .get_or_insert_with(|| format!("缺少觉醒立绘 {path}"));
            return None;
        };
        let clock = self.animations.clock(motion, 1.)?;
        let ms = (w.time() - track.start - PORTRAIT_FIRST_HOLD_MS).max(0.);
        let cel = clock.frame_at(ms, false)?;
        Some(SceneSprite {
            motion,
            frame_index: cel.frame as u32,
            transform: None,
            anchor: [
                if left {
                    0.
                } else {
                    (width - 1067. * scale) * 0.5
                },
                0.,
            ],
            facing: 1,
            avatar: None,
            scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn imperium_keeps_the_entry_side_through_dash_turns_and_event_drains() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            canvas: [2560, 1440],
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 307);
        let mut view = StageView::new(&media.scripts, &room, None);
        for dir in [-1, 1] {
            let mut scene = Scenario::new(key, 0).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(view.infighter_portrait(s.world()).is_none());
            assert!(s.press_skill(key, 0));
            s.input("A", false);
            let start = s.world().last_cast_start(307).unwrap();
            assert_eq!(s.world().last_cast_pose(307).unwrap().dir, dir);
            // BAG219 (right) and RED231 (left) use the same screen clock.
            // The actor itself crosses the victim several times.
            for (t, expected_x) in [
                (60., -230.),
                (110., -5.),
                (130., 3.),
                (145., 7.),
                (190., -5.),
                (560., -5.),
                (980., -5.),
                (1030., 4.),
                (1048., 7.),
                (1088., -161.),
            ] {
                s.play_to(start + t);
                s.drain_events();
                let p = view.infighter_portrait(s.world()).unwrap();
                let x = if dir == 1 {
                    p.anchor[0]
                } else {
                    2560. - p.anchor[0]
                };
                assert_eq!(p.motion.id, "etc/ultimateskillani/atpriest_infighter.ani");
                assert_eq!(p.frame_index, 0);
                assert_eq!(p.facing, dir);
                assert!((p.anchor[1] - 1152.).abs() < 0.01);
                assert!((x / 2.4 - expected_x).abs() < 5., "{dir} at {t} got {x}");
            }
            s.play_to(start + 1170.);
            assert!(view.infighter_portrait(s.world()).is_none());
            assert!(s.world().active().is_some());
        }
    }

    #[test]
    fn end_cover_washes_out_damage_until_its_own_fade_after_idle() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        let scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
        let mut session = Session::new(media.clone(), scene).unwrap();
        let mut hud = crate::app::hud::infighter_damage::DamageHud::default();
        for (ms, covered) in [
            (6320., false),
            (6480., true),
            (6640., true),
            (6672., true),
            (6860., true),
            (7010., true),
        ] {
            session.play_to(ms);
            hud.sync(&session);
            let w = session.world();
            let mut view = StageView::new(&media.scripts, &room, None);
            for effect in w.effects() {
                view.track(&effect.track, effect.separate);
            }
            let mut digits = hud.sprites(w, |x, y, z| [x, y - z], room.view_scale, room.canvas);
            assert!(!digits.is_empty());
            let before = view.sprites.len();
            let count = digits.len();
            let font = digits[0].motion.id.clone();
            view.infighter_end_cover(&mut Vec::new());
            if covered {
                for layer in &mut view.sprites {
                    if layer.motion.id.starts_with(END_COVER) {
                        assert_eq!(layer.anchor, [1280., 720.], "empty target at {ms}");
                        layer.anchor = [1290., 1092.];
                    }
                }
            }
            view.infighter_end_cover(&mut digits);
            assert_eq!(digits.is_empty(), covered, "{ms}");
            if covered {
                assert_eq!(view.sprites.len(), before + count);
                let cover = view
                    .sprites
                    .iter()
                    .position(|p| p.motion.id.starts_with(END_COVER))
                    .unwrap();
                assert!(
                    view.sprites[cover..]
                        .iter()
                        .filter(|p| p.motion.id.starts_with(END_COVER))
                        .all(|p| p.anchor == [1280., 720.]),
                    "cover at {ms}"
                );
                assert!(
                    view.sprites[cover - count..cover]
                        .iter()
                        .all(|s| s.motion.id == font)
                );
                assert_eq!(w.active().is_none(), ms > 6681.);
            }
        }
    }

    #[test]
    fn first_end_transition_cell_reveals_the_room_before_the_cast_ends() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        for empty in [true, false] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
            if empty {
                scene.options["targets"] = serde_json::json!([]);
            }
            let mut session = Session::new(media.clone(), scene).unwrap();
            for ms in [6050., 6656., 6668., 6676., 6688.] {
                session.play_to(ms);
                let w = session.world();
                let cut = CutIn::sample(w);
                let mut view = StageView::new(&media.scripts, &room, None);
                view.draw_actor(&session);
                let in_scene = ms < 6660.;
                assert_eq!(cut.hide_room, in_scene, "room at {ms}");
                assert_eq!(cut.hide_targets, in_scene, "targets at {ms}");
                assert_eq!(cut.focus.is_some(), in_scene, "camera at {ms}");
                assert_eq!(w.active().is_some(), ms < 6681., "cast at {ms}");
                assert!(!view.sprites.is_empty(), "actor at {ms}");
                assert_eq!(
                    view.sprites
                        .iter()
                        .any(|s| s.motion.id.contains("atpugnusvoluntatisattackbnew")),
                    in_scene,
                    "Attack B at {ms}"
                );
                if let Some(t) = w.active() {
                    assert_eq!(t.motion.clock.duration_ms, 1260.);
                    assert!((t.limit - 1280.149).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn attack_a_places_the_colored_trail_above_the_opaque_ground() {
        let media = Arc::new(Media::embedded().unwrap());
        let scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
        let mut session = Session::new(media, scene).unwrap();
        session.play_to(4830.);
        let depth = |tail: &str| {
            session
                .world()
                .effects()
                .iter()
                .find(|effect| effect.track.motion.clock.path.ends_with(tail))
                .unwrap()
                .depth
        };
        let trail = depth("attackanewback_00.ani");
        assert!(depth("attackanewbottom_00.ani") < trail);
        assert!(trail < 0 && depth("attackanewfront_01.ani") > 0);
    }

    #[test]
    fn attack_a_copies_a_contact_only_between_the_two_source_markers() {
        let media = Arc::new(Media::embedded().unwrap());
        let bag = media
            .scripts
            .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
            .unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        for (targets, copies) in [
            (serde_json::json!([]), 0),
            (
                serde_json::json!([{"id":"immune","dx":100,"mode":"immune"}]),
                0,
            ),
            (
                serde_json::json!([{"id":"high","dx":100,"mode":"lock","box":[0,0,1100,10,10,10]}]),
                0,
            ),
            (serde_json::json!([{"id":"bag","dx":100,"mode":"lock"}]), 1),
        ] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
            let count = targets.as_array().unwrap().len();
            scene.options["targets"] = targets;
            let mut session = Session::new(media.clone(), scene).unwrap();
            for (ms, expected) in [
                (4300., 0),
                (4440., copies),
                (5332., copies),
                (5348., 0),
                (5408., 0),
                (6800., 0),
            ] {
                session.play_to(ms);
                let mut view = StageView::new(&media.scripts, &room, None);
                view.infighter_copy(&session, bag, 0);
                assert_eq!(view.sprites.len(), expected, "{count} targets at {ms}");
                assert_eq!(session.world().targets().len(), count);
                if let Some(sprite) = view.sprites.first_mut() {
                    let pivot = session.world().actor().pose;
                    let actor = entity_anchor(&room, pivot.x as f32, pivot.y as f32, 0.);
                    let camera = CutIn::sample(session.world()).focus.unwrap();
                    camera.project(sprite, actor, &room);
                    assert_eq!(sprite.facing, 1);
                    assert_eq!(sprite.motion.id, bag.id);
                    if ms > 5000. {
                        assert!((sprite.anchor[0] - 1280.).abs() < 1.);
                        assert!((sprite.anchor[1] - 980.).abs() < 3.);
                    }
                }
            }
        }
    }

    #[test]
    fn focus_stays_on_screen_and_only_attack_a_zooms() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 2.4,
            ..Default::default()
        };
        let mut scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
        scene.options["targets"] = serde_json::json!([]);
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(70.);
        assert!(CutIn::sample(session.world()).focus.is_none());
        for (ms, expected) in [
            (120., 1.),
            (1790., 1.),
            (4410., 1.18),
            (4530., 1.115),
            (4650., 1.066),
            (4830., 1.051),
            (5070., 1.029),
            (5370., 1.003),
            (5430., 1.),
            (5970., 1.),
        ] {
            session.play_to(ms);
            let focus = CutIn::sample(session.world()).focus.unwrap();
            assert!(
                (focus.zoom - expected).abs() < 0.01,
                "zoom {} at {ms}",
                focus.zoom
            );
            for actor in [[1670., 1021.], [-65., 955.]] {
                let mut sprite = SceneSprite {
                    motion: media.scripts.motion(PORTRAIT).unwrap(),
                    frame_index: 0,
                    transform: None,
                    anchor: actor,
                    facing: -1,
                    avatar: None,
                    scale: room.view_scale,
                };
                focus.project(&mut sprite, actor, &room);
                assert_eq!(
                    sprite.anchor,
                    [
                        1280. + focus.shake[0] * room.view_scale,
                        960. + focus.shake[1] * room.view_scale,
                    ]
                );
                assert_eq!(sprite.scale, room.view_scale * focus.zoom);
            }
        }
        session.play_to(6710.);
        assert!(CutIn::sample(session.world()).focus.is_none());
    }

    #[test]
    fn ardere_uses_the_cast_marker_for_the_portrait_and_map_boundary() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            canvas: [3120, 1440],
            ..Default::default()
        };
        let mut view = StageView::new(&media.scripts, &room, None);
        let key = SkillKey::new(14, 5, 313);
        for (release, clip) in [(false, ARDERE), (true, ARDERE_RELEASED)] {
            for dir in [-1, 1] {
                let mut scene = Scenario::new(key, 0).unwrap();
                scene.inputs.clear();
                scene.options["dir"] = dir.into();
                let mut s = Session::new(media.clone(), scene).unwrap();
                if release {
                    assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
                    s.input("A", false);
                    s.advance(4100.);
                }
                assert_eq!(s.world().flag("infighterAggressive"), release);
                assert!(s.press_skill(key, 0));
                s.input("A", false);
                s.advance(4.);
                let start = s.world().active().unwrap().start;
                // AIR221 and REDBAG224 show the initial cell for 58.3
                // and 50 ms respectively. The next cells retain the
                // source durations, including the final 20 ms cells.
                for (ms, frame) in [
                    (4., 0),
                    (32., 0),
                    (54., 0),
                    (55., 1),
                    (178., 5),
                    (578., 15),
                    (726., 21),
                    (744., 21),
                ] {
                    s.play_to(start + ms);
                    let sprite = view.infighter_portrait(s.world()).unwrap();
                    assert_eq!(sprite.motion.id, clip);
                    assert_eq!(sprite.frame_index, frame);
                    assert_eq!((sprite.anchor, sprite.facing), ([0., 0.], 1));
                    assert_eq!(sprite.scale, 2.4);
                    assert_eq!(CutIn::sample(s.world()).hide_room, release && ms >= 110.);
                }
                s.play_to(start + 745.);
                assert!(view.infighter_portrait(s.world()).is_none());
                for frame in [81, 82] {
                    while s.world().active().unwrap().frame < frame {
                        s.advance(4.);
                    }
                    let cut = CutIn::sample(s.world());
                    assert_eq!(cut.hide_room, release && frame == 81);
                    assert!(!cut.hide_targets);
                }
                s.reset();
                assert!(!CutIn::sample(s.world()).hide_room);
                assert!(view.infighter_portrait(s.world()).is_none());
            }
        }
        assert!(view.warning.is_none());
    }

    #[test]
    fn portrait_obeys_the_source_cutscene_marker_and_screen_clock() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            canvas: [2560, 1440],
            ..Default::default()
        };
        let mut view = StageView::new(&media.scripts, &room, None);
        for dir in [-1, 1] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
            scene.options["dir"] = dir.into();
            let mut session = Session::new(media.clone(), scene).unwrap();
            assert!(view.infighter_portrait(session.world()).is_none());
            session.play_to(4.);
            let start = session.world().active().unwrap().start;
            for (ms, image) in [
                (4., 2),
                (43., 2),
                (68., 2),
                (69., 3),
                (113., 4),
                (494., 14),
                (524., 15),
                (554., 16),
                (583., 16),
            ] {
                session.play_to(start + ms);
                let sprite = view.infighter_portrait(session.world()).unwrap();
                assert_eq!(sprite.motion.id, PORTRAIT);
                let cel = &sprite.motion.frames[sprite.frame_index as usize];
                assert_eq!(cel.images[0].index, image, "{dir} at {ms} ms");
                assert_eq!(sprite.facing, 1);
                assert_eq!(sprite.scale, 2.4);
                assert!(sprite.anchor[0].abs() < 0.5);
                assert_eq!(sprite.anchor[1], 0.);
            }
            session.play_to(start + 584.);
            assert!(view.infighter_portrait(session.world()).is_none());
            assert_eq!(session.world().targets().len(), 1);
            session.play_to(4480.);
            assert!(view.infighter_portrait(session.world()).is_none());
            session.reset();
            assert!(view.infighter_portrait(session.world()).is_none());
        }
        assert!(view.warning.is_none());
    }
}
