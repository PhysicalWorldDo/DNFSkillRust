use super::*;
use dnf_runtime::{Media, Scenario};
use std::sync::OnceLock;

fn media() -> Arc<Media> {
    static DATA: OnceLock<Arc<Media>> = OnceLock::new();
    DATA.get_or_init(|| Arc::new(Media::embedded().unwrap()))
        .clone()
}

fn packs() -> Option<ResourceLibrary> {
    let root = resource_root();
    have_test_packs(&root).then(|| test_library(&root))
}

fn moving_session(step: f64) -> Session {
    let mut sc = Scenario::new(BLOOD_SWORD_KEY, 0).unwrap();
    sc.options = serde_json::json!({"stepMs":step,"prepared":true});
    sc.inputs.clear();
    let mut s = Session::new(media(), sc).unwrap();
    s.input("right", true);
    s.input("down", true);
    s
}

#[test]
fn prewarm_resolves_attached_effects_even_when_the_body_uses_a_costume() {
    let mut sc = Scenario::new(SkillKey::new(0, 2, 77), 0).unwrap();
    sc.options["targets"] = serde_json::json!([{"x":713,"y":255,"mode":"lock"}]);
    let mut session = Session::new(media(), sc).unwrap();
    for (at, slash) in [(234., "/firstslash_01.ani"), (468., "/secondslash_03.ani")] {
        session.play_to(at);
        let mut motions = Vec::new();
        visit_track_frames(&session, |motion, frame| {
            assert!(frame < motion.frames.len());
            motions.push(motion.id.clone());
        });
        assert!(
            motions.iter().any(|path| path.ends_with(slash)),
            "{motions:?}"
        );
        assert!(motions.iter().any(|path| path.ends_with("_body.ani")));
    }
}

#[test]
fn movement_pose_follows_display_cadence_without_advancing_the_world() {
    for step in [19.5, 4.] {
        for hz in [60., 144., 240.] {
            let mut s = moving_session(step);
            let mut reference = moving_session(step);
            let dt = 1000. / hz;
            s.advance(2. * step);
            reference.advance(2. * step);
            let w = s.world();
            let mut prior = w.tick_origin();
            let dx = (w.actor().pose.x - prior.x) * dt / step;
            let dy = (w.actor().pose.y - prior.y) * dt / step;
            assert!(dx > 0. && dy > 0.);
            for _ in 0..24 {
                s.advance(dt);
                reference.advance(dt);
                let w = s.world();
                let pose = practice::movement_pose(w).unwrap_or(w.actor().pose);
                assert!((pose.x - prior.x - dx).abs() < 1e-7, "{step}ms @ {hz} Hz");
                assert!((pose.y - prior.y - dy).abs() < 1e-7);
                assert!(pose.x >= w.tick_origin().x && pose.x <= w.actor().pose.x);
                prior = pose;
            }
            assert_eq!(s.world().actor().pose, reference.world().actor().pose);
            assert_eq!(s.world().time(), reference.world().time());
            assert_eq!(
                serde_json::to_value(s.report()).unwrap(),
                serde_json::to_value(reference.report()).unwrap()
            );
        }
    }
}

#[test]
fn movement_pose_updates_live_layers_and_only_reuses_complete_matching_frames() {
    if !have_test_packs(&resource_root()) {
        return;
    }
    let mut app = LabApp::load(true, true).unwrap();
    app.freeze_room_clock = true;
    app.practice.session = moving_session(19.5);
    app.practice.guided = false;
    app.practice.paused = false;
    app.refresh_session();
    app.practice.session.advance(43.);
    app.refresh_session();
    let live = app.gpu_scene.clone().unwrap();
    let generation = app.preview_generation;
    app.refresh_session();
    assert_eq!(generation, app.preview_generation);
    assert!(Arc::ptr_eq(&live, app.gpu_scene.as_ref().unwrap()));
    let now = app.practice.session.world().now();
    app.practice.session.advance(10.);
    assert_eq!(now, app.practice.session.world().now());
    app.refresh_session();
    assert_ne!(generation, app.preview_generation);
    let moving = app.gpu_scene.clone().unwrap();
    assert!(!live.same_as(&moving));

    app.practice.paused = true;
    assert!(app.practice.display_pose().is_none());
    app.refresh_session();
    let paused = app.gpu_scene.clone().unwrap();
    assert!(!moving.same_as(&paused));
    app.practice.paused = false;
    let pan = camera::Trial::default().session_pan(&app.room, &app.practice.session);
    app.draw_recorded(Some(pan), None);
    assert!(paused.same_as(app.gpu_scene.as_ref().unwrap()));
    app.practice.guided = true;
    assert!(app.practice.display_pose().is_none());
}

#[test]
fn movement_pose_stays_monotonic_on_a_quick_diagonal_key_release() {
    let mut s = moving_session(19.5);
    s.advance(40.);
    let read = |s: &Session| practice::movement_pose(s.world()).unwrap_or(s.world().actor().pose);
    let start = read(&s);
    s.input("down", false);
    s.advance(1000. / 144.);
    let mid = read(&s);
    s.input("down", true);
    s.advance(1000. / 144.);
    let end = read(&s);
    assert!(start.x < mid.x && mid.x < end.x);
    assert!(start.y <= mid.y && mid.y <= end.y);
    assert_eq!(s.world().now(), 39.);
}

#[test]
fn movement_pose_drops_the_previous_step_on_stop_turn_cast_and_reset() {
    for action in ["stop", "turn", "cast", "reset"] {
        let mut s = moving_session(19.5);
        s.advance(53.);
        assert!(practice::movement_pose(s.world()).is_some());
        match action {
            "cast" => {
                assert!(s.input("A", true));
                assert!(s.world().active().is_some());
            }
            "reset" => s.reset(),
            _ => {
                s.input("down", false);
                s.input("right", false);
                if action == "turn" {
                    s.input("left", true);
                }
            }
        }
        assert!(practice::movement_pose(s.world()).is_none(), "{action}");
    }
}

#[test]
fn scene_cache_keeps_rates_distinct_and_reuses_static_layer_order() {
    use dnf_script::{FrameScript, LayerScript};
    let layer = |id, order, start_frame, kind: &str| LayerScript {
        layer_id: Some(id),
        order,
        start_frame,
        kind: kind.into(),
        ..Default::default()
    };
    let motion = MotionScript {
        id: "clock.ani".into(),
        frames: vec![FrameScript {
            duration_ms: 120.,
            ..Default::default()
        }],
        layers: vec![
            layer(3, 0, 0, ""),
            layer(-1, 2, 1, ""),
            layer(-1, 1, 0, ""),
            layer(-1, 1, 0, ""),
            layer(-2, 0, -1, ""),
            layer(0, 0, 0, "create-draw-only"),
        ],
        ..Default::default()
    };
    let mut cache = Animations::default();
    let normal = cache.clock(&motion, 1.).unwrap();
    let fast = cache.clock(&motion, 1.5).unwrap();
    assert_eq!(normal.duration_ms, 120.);
    assert_eq!(fast.duration_ms, 80.);
    assert!(Arc::ptr_eq(&normal, &cache.clock(&motion, 1.).unwrap()));
    assert!(cache.clock(&motion, 0.).is_none());
    let order = cache.layer_order(&motion);
    assert_eq!(&*order, &[2, 3, 1, 0]);
    assert!(Arc::ptr_eq(&order, &cache.layer_order(&motion)));
    let mut other = motion.clone();
    other.frames[0].duration_ms = 50.;
    assert_eq!(cache.clock(&other, 1.).unwrap().duration_ms, 50.);
    cache.bind(&media().scripts);
    assert!(!Arc::ptr_eq(&normal, &cache.clock(&motion, 1.).unwrap()));
}

fn ground_at(session: &Session, ms: f64) -> Vec<(String, u32)> {
    let room = RoomScript::default();
    let mut view = StageView::new(&session.media().scripts, &room, None);
    view.idle(ms, session);
    view.sprites
        .iter()
        .map(|s| (s.motion.id.clone(), s.frame_index))
        .collect()
}

fn moonlight_transform(
    sprite: &SceneSprite<'_>,
    object_scale: f32,
) -> Option<dnf_render::FrameTransform> {
    SceneSprite {
        transform: None,
        ..*sprite
    }
    .with_object_scale(object_scale)
    .transform
}

#[test]
fn crown_moonlight_keeps_both_actor_poses_at_unit_scale_and_enlarges_only_the_slashes() {
    let media = media();
    let room = RoomScript {
        canvas: [1700, 956],
        view_scale: 1.59375,
        ..Default::default()
    };
    let moon = SkillKey::new(0, 2, 77);
    let mut enlarged = Vec::new();
    // 7142 records signed body scales of ±1 and slash scales of ±1.35
    // in the same update. Full Moon's linked demonstration also runs 77.
    for key in [moon, SkillKey::new(0, 2, 80)] {
        for dir in [1, -1] {
            let mut sc = Scenario::new(key, 0).unwrap();
            sc.options["dir"] = dir.into();
            sc.options["targets"] = serde_json::json!([
                {"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}
            ]);
            let mut session = Session::new(media.clone(), sc).unwrap();
            for (ms, body, attached) in [
                (
                    234.,
                    "/moonlightslashdemoniccrownfirstslash_body.ani",
                    ["/firstslash_01.ani", "/firstslash_02.ani"],
                ),
                (
                    468.,
                    "/moonlightslashdemoniccrownsecondslash_body.ani",
                    ["/secondslash_02.ani", "/secondslash_03.ani"],
                ),
            ] {
                session.play_to(ms);
                let world = session.world();
                let t = world.active().unwrap();
                assert_eq!(t.request().key, moon);
                assert_eq!(t.request().linked, key.id == 80);
                assert!(t.motion.clock.path.ends_with(body));
                let costume = actor::costume(&media.scripts, key, &world.actor().weapon).unwrap();
                let mut view = StageView::new(&media.scripts, &room, Some(costume));
                view.draw_actor(&session);
                let actor_end = view.sprites.len();
                for fx in world.effects() {
                    view.track(&fx.track, fx.separate);
                }
                assert!(view.warning.is_none());
                let (actor, independent) = view.sprites.split_at(actor_end);
                let root = actor.iter().find(|s| s.motion.id.ends_with(body)).unwrap();
                assert_eq!(actor.len(), 3);
                for animation in attached {
                    let child = actor
                        .iter()
                        .find(|s| s.motion.id.ends_with(animation))
                        .unwrap();
                    assert_eq!(child.anchor, root.anchor);
                    assert_eq!(child.transform, moonlight_transform(child, 1.35));
                }
                let mut counts = [0, 0];
                for fx in independent {
                    let index = match fx.motion.id.rsplit('/').next().unwrap() {
                        "secondslash_00.ani" => 0,
                        "secondslash_01.ani" => 1,
                        other => panic!("unexpected Moonlight effect {other}"),
                    };
                    counts[index] += 1;
                    assert_eq!(fx.transform, moonlight_transform(fx, 1.35));
                }
                assert_eq!(counts, if t.index == 0 { [0, 0] } else { [2, 2] });
                for sprite in &view.sprites {
                    assert_eq!(sprite.facing, dir);
                    assert_eq!(sprite.scale, room.view_scale);
                }
                if root.transform != moonlight_transform(root, 1.) {
                    enlarged.push((key, dir, body, root.transform));
                }
            }
        }
    }
    assert!(enlarged.is_empty(), "scaled Moonlight bodies: {enlarged:?}");
}

#[test]
fn ordinary_moonlight_keeps_the_supplied_scale_for_soulbringer_and_weapon_master() {
    let media = media();
    let room = RoomScript {
        view_scale: 1.59375,
        ..Default::default()
    };
    for branch in [2, 1] {
        let key = SkillKey::new(0, branch, 77);
        let mut sc = Scenario::new(key, 0).unwrap();
        if branch == 2 {
            sc.options["passives"] = serde_json::json!({"341":0});
        }
        let mut session = Session::new(media.clone(), sc).unwrap();
        session.play_to(78.);
        let t = session.world().active().unwrap();
        let motion = media.scripts.motion(&t.motion.clock.path).unwrap();
        assert!(motion.id.ends_with("/moonlightslash1.ani"));
        let mut view = StageView::new(&media.scripts, &room, None);
        view.draw_actor(&session);
        let body = view
            .sprites
            .iter()
            .find(|s| s.motion.id == motion.id)
            .unwrap();
        assert_eq!(body.transform, moonlight_transform(body, 1.));

        // Also exercise a non-unit instance so a blanket body override fails.
        view.sprites.clear();
        view.layers(
            motion,
            Sample {
                clock: &t.motion.clock,
                ms: t.elapsed,
                frame: t.frame as u32,
                rate: t.rate,
                p: t.pose,
                scale: 1.35,
                separate: None,
                rx: None,
            },
            0,
        );
        let body = view
            .sprites
            .iter()
            .find(|s| s.motion.id == motion.id)
            .unwrap();
        assert_eq!(body.transform, moonlight_transform(body, 1.35));
    }
}

#[test]
fn blood_majin_centers_all_three_dash_layers_but_leaves_the_dive_in_world_space() {
    let media = media();
    let room = RoomScript {
        canvas: [1700, 956],
        view_scale: 1.59375,
        ..Default::default()
    };
    for (variant, dir) in [(0, 1), (1, -1)] {
        let mut scenario = Scenario::new(SkillKey::new(0, 3, 345), variant).unwrap();
        scenario.options["dir"] = dir.into();
        if dir == -1 {
            scenario.options["targets"] = serde_json::json!([]);
        }
        let mut session = Session::new(media.clone(), scenario).unwrap();
        let mut passes = std::collections::BTreeSet::new();
        for ms in (0..3500).step_by(20) {
            session.play_to(ms as f64);
            for fx in session.world().effects() {
                let t = &fx.track;
                let name = t.stage.motion.as_str();
                if !name.contains("undercover") || passes.contains(name) {
                    continue;
                }
                let mut view = StageView::new(&media.scripts, &room, None);
                view.track(t, fx.separate);
                if view.sprites.len() != 3 {
                    continue;
                }
                let dive = name == "extreambloodattack6undercover_00";
                assert_eq!(
                    t.draw_scale,
                    if dive { [1.; 2] } else { [1067. / 850., 1.] }
                );
                let anchor = view.sprites[0].anchor;
                view.center_layers();
                for sprite in view.sprites {
                    assert_eq!(sprite.anchor, if dive { anchor } else { [850., anchor[1]] });
                    assert_eq!(sprite.facing, dir);
                }
                passes.insert(name.to_owned());
            }
        }
        assert_eq!(passes.len(), 5, "{passes:?}");
    }
}

#[test]
fn blood_majin_dive_draws_each_streak_between_the_backdrop_and_blood_spray() {
    const STREAK: &str = "/extreambloodattack6undercover_02.ani";
    let media = media();
    let room = RoomScript::default();
    for (variant, dir) in [(0, 1), (1, -1)] {
        let mut scenario = Scenario::new(SkillKey::new(0, 3, 345), variant).unwrap();
        scenario.options["dir"] = dir.into();
        let mut session = Session::new(media.clone(), scenario).unwrap();
        let mut frames = std::collections::BTreeSet::new();
        for ms in (0..3500).step_by(20) {
            session.play_to(ms as f64);
            let effects = session.world().effects();
            let find = |name: &str| effects.iter().find(|e| e.track.stage.motion == name);
            let Some(dive) = find("extreambloodattack6undercover_00") else {
                continue;
            };
            let mut view = StageView::new(&media.scripts, &room, None);
            view.track(&dive.track, dive.separate);
            for sprite in &view.sprites {
                if sprite.motion.id.ends_with(STREAK) {
                    let backdrop = find("newextreambloodfinalback_00").unwrap();
                    let spray = find("extreambloodattack6back_00").unwrap();
                    assert!(backdrop.depth < dive.depth && dive.depth < spray.depth);
                    assert!(spray.depth < 0);
                    frames.insert(sprite.frame_index);
                }
            }
        }
        assert!(frames.iter().copied().eq(0..7), "{frames:?}");
    }
}

#[test]
fn instance_angle_is_local_to_the_root_and_part_of_recorded_scene_identity() {
    use dnf_script::{FrameImage, FrameScript, model::LayerScript};
    let mut scripts = ScriptSet::default();
    let mut root = MotionScript {
        id: "root.ani".into(),
        frames: vec![FrameScript {
            images: vec![FrameImage {
                path: "test.img".into(),
                index: 0,
            }],
            duration_ms: 60.,
            scale: [1., 0.5],
            rotation_rad: 0.125,
            alpha: 1.,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut child = root.clone();
    child.id = "child.ani".into();
    scripts.motions.insert(child.id.clone(), child);
    for depth in [-1, 1] {
        root.layers.push(LayerScript {
            clip: "child.ani".into(),
            layer_id: Some(depth),
            ..Default::default()
        });
    }
    let room = RoomScript {
        view_scale: 1.5,
        ..Default::default()
    };
    let clock = convert_clip(&root, 1.).unwrap();
    let sample = Sample {
        clock: &clock,
        ms: 0.,
        frame: 0,
        rate: 1.,
        p: Pose {
            x: 80.,
            y: 60.,
            z: 10.,
            dir: -1,
        },
        scale: 0.5,
        separate: None,
        rx: None,
    };
    let mut cache = RecordedScene::default();
    for angle in [0., 0.75, -0.5, 0.] {
        let mut view = StageView::new(&scripts, &room, None);
        view.layers_with_angle(&root, sample, 0, angle);
        let [back, body, front] = view.sprites.as_slice() else {
            panic!("expected root between its two children")
        };
        // Object scale lives on the draw transform, independently of the
        // room zoom. All three sprites inherit it, only the root rotates.
        let scaled = SceneSprite {
            motion: &root,
            frame_index: 0,
            transform: None,
            anchor: body.anchor,
            facing: -1,
            avatar: None,
            scale: room.view_scale,
        }
        .with_object_scale(sample.scale as f32);
        assert_eq!(back.transform, scaled.transform);
        assert_eq!(front.transform, scaled.transform);
        assert_eq!(body.motion.id, root.id);
        assert_eq!(body.facing, -1);
        assert_eq!(body.anchor, entity_anchor(&room, 80., 60., 10.));
        assert_eq!(body.scale, room.view_scale);
        let mut expected = scaled.transform.unwrap();
        expected.angle = 0.125 + angle as f32;
        assert_eq!(body.transform, Some(expected));
        assert!(!cache.unchanged(Default::default(), &view));
        assert!(cache.unchanged(Default::default(), &view));
    }
}

#[test]
fn instance_angle_matches_cpu_composition_with_the_angle_in_the_ani() {
    let media = media();
    let motion = media
        .scripts
        .motion("character/mage/effect/animation/dragonspear/addattack/addhit.ani")
        .unwrap();
    let Some(library) = packs() else { return };
    let render = |motion: &MotionScript, frame_index: u32, facing: i32, angle: f64| {
        let frame = &motion.frames[frame_index as usize];
        let sprite = SceneSprite {
            motion,
            frame_index,
            facing,
            anchor: [160., 160.],
            scale: 0.85,
            avatar: None,
            transform: dnf_render::FrameTransform::with_added_angle(frame, None, angle),
        };
        dnf_render::render_scene(&library, 320, 320, [0; 4], &[sprite]).unwrap()
    };
    let angle = 0.733038306;
    let mut baked = motion.clone();
    for frame in &mut baked.frames {
        frame.rotation_rad += angle as f32;
    }
    for facing in [-1, 1] {
        for frame in 0..6 {
            let actual = render(motion, frame, facing, angle);
            let reference = render(&baked, frame, facing, 0.);
            assert!(actual == reference);
            assert!(actual != render(motion, frame, facing, 0.));
        }
    }
}

#[test]
fn the_7142_bag_has_a_right_hand_support_without_changing_the_world_pose() {
    use dnf_sim::world::Target;
    let mut scene = Scenario {
        key: SkillKey::new(1, 1, 12),
        options: serde_json::json!({"targets":[{"mode":"lock"}, {"dir":-1}]}),
        inputs: Vec::new(),
        until: 0.,
    };
    let original = Pose {
        x: 150.,
        y: 250.,
        z: 0.,
        dir: -1,
    };
    let bag = |mode: &str| Target::new("1".into(), original, 1, mode.into());
    let target = bag("lock");
    let right = sandbag_pose(&scene, 0, &target);
    assert_eq!(right, Pose { dir: 1, ..original });
    assert_eq!(target.pose, original);
    assert_eq!(sandbag_pose(&scene, 0, &bag("bag")), right);
    assert_eq!(sandbag_pose(&scene, 0, &bag("mobile")), original);
    assert_eq!(sandbag_pose(&scene, 1, &bag("bag")), original);
    scene.key = SkillKey::new(1, 2, 1);
    assert_eq!(sandbag_pose(&scene, 0, &target), original);

    // Inspect the rendered upright itself, clear of the bag and its feet.
    let media = media();
    let Some(library) = packs() else { return };
    let motion = media
        .scripts
        .motion("monster/poongjintrainingroom/sandbag/animation/stay.ani")
        .unwrap();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut view = StageView::new(&media.scripts, &room, None);
    view.sprite(motion, 0, right, 1., None);
    let mut sample = RgbaCanvas::new(300, 300, [0; 4]);
    draw_sprites(&mut sample, &library, &view.sprites).unwrap();
    for y in 70..170 {
        let row = &sample.rgba[y * 1200..][..1200];
        let visible = |x: usize| row[x * 4 + 3] > 0;
        assert!((200..225).any(visible), "missing upright at {y}");
        assert!(!(75..100).any(visible), "mirrored upright at {y}");
    }
}

#[test]
fn branch_costumes_are_isolated_even_with_an_old_weapon_override() {
    let mut scripts = ScriptSet::default();
    for (job, id) in [
        (0, "training.katana"),
        (1, "training.glove"),
        (1, "training.job1.1"),
        (9, "training.job9.0"),
        (5, "training.job5.5"),
    ] {
        scripts.characters.insert(
            id.into(),
            CharacterScript {
                id: id.into(),
                job,
                ..Default::default()
            },
        );
    }
    let lookup = |job, branch| {
        actor::costume(&scripts, SkillKey::new(job, branch, 12), "glove")
            .map(|costume| costume.id.as_str())
    };
    assert_eq!(lookup(1, 2), Some("training.glove"));
    assert_eq!(lookup(1, 1), Some("training.job1.1"));
    assert_eq!(lookup(1, 3), None);
    assert_eq!(lookup(9, 0), Some("training.job9.0"));
    assert_eq!(lookup(5, 5), Some("training.job5.5"));
    assert_eq!(lookup(10, 0), None);
}

#[test]
fn trial_costume_must_belong_to_the_same_branch_and_body() {
    let mut scripts = ScriptSet::default();
    let key = SkillKey::new(3, 2, 310);
    let original = CharacterScript {
        id: "training.job3.2".into(),
        job: 3,
        weapon: "job3.2".into(),
        body_pattern: "skin/mg_body%04d.img".into(),
        ..Default::default()
    };
    let candidate = CharacterScript {
        id: "trial7142.job3.2".into(),
        outfit: Some("trial7142".into()),
        layers: vec![dnf_script::model::CharacterLayer {
            image: "skin/mg_body0000.img".into(),
            ..Default::default()
        }],
        ..original.clone()
    };
    let get = |s: &ScriptSet| actor::costume(s, key, "glove").unwrap().id.clone();
    scripts
        .characters
        .insert(original.id.clone(), original.clone());
    assert_eq!(get(&scripts), original.id);
    scripts
        .characters
        .insert(candidate.id.clone(), candidate.clone());
    assert_eq!(get(&scripts), candidate.id);
    assert!(actor::costume(&scripts, SkillKey::new(3, 3, 310), "job3.2").is_none());
    for change in [
        CharacterScript {
            job: 1,
            ..candidate.clone()
        },
        CharacterScript {
            weapon: "job3.1".into(),
            ..candidate.clone()
        },
        CharacterScript {
            body_pattern: "skin/other.img".into(),
            ..candidate.clone()
        },
        CharacterScript {
            outfit: None,
            ..candidate.clone()
        },
        CharacterScript {
            layers: vec![],
            ..candidate.clone()
        },
    ] {
        scripts.characters.insert(candidate.id.clone(), change);
        assert_eq!(get(&scripts), original.id);
    }
}

#[test]
fn movement_requires_a_bound_body_and_never_uses_a_same_named_effect() {
    let mut scripts = ScriptSet::default();
    let doc = dnf_script::parse_document(
        r#"skill "1:1:12" schema 1 {
            source "test"
            motion "idle" "character/fighter/animation/stay.ani"
            motion "move" "character/fighter/animation/move.ani"
            clip "character/fighter/effect/dash.ani"
        }"#,
    )
    .unwrap();
    let skill = dnf_script::SkillScript::from_block(&doc.blocks[0]).unwrap();
    for id in skill.motions.values().chain(&skill.clips) {
        scripts.motions.insert(
            id.clone(),
            MotionScript {
                id: id.clone(),
                ..Default::default()
            },
        );
    }
    let key = skill.key;
    scripts.skills.insert(key, skill);
    let media = Media::new(Arc::new(scripts));
    let pose = |gait, rest| actor::ground(&media, key, gait, rest, false).map(|m| m.id.as_str());
    assert_eq!(
        pose(Gait::Idle, false),
        Some("character/fighter/animation/stay.ani")
    );
    assert_eq!(pose(Gait::Idle, true), pose(Gait::Idle, false));
    assert_eq!(
        pose(Gait::Walk, false),
        Some("character/fighter/animation/move.ani")
    );
    assert_eq!(pose(Gait::Run, false), None);
}

#[test]
fn a_missing_rear_weapon_frame_does_not_hide_the_actor_or_double_draw_the_body() {
    let media = media();
    let Some(library) = packs() else { return };
    let costume = media.scripts.character("training.glove").unwrap();
    let motion = media
        .scripts
        .motion("character/fighter/animation/stay.ani")
        .unwrap();
    let sprite = SceneSprite {
        motion,
        frame_index: 0,
        transform: None,
        anchor: [210., 267.],
        facing: -1,
        avatar: Some(costume),
        scale: 1.,
    };
    let mut reference = RgbaCanvas::new(420, 350, [0; 4]);
    let mut actual = reference.clone();
    draw_sprites(&mut reference, &library, std::slice::from_ref(&sprite)).unwrap();
    assert!(reference != actual);
    let mut costume = costume.clone();
    let mut missing = costume.layers[0].clone();
    missing.image = "missing-weapon-layer.img".into();
    costume.layers.insert(0, missing);
    let broken = [SceneSprite {
        avatar: Some(&costume),
        ..sprite
    }];
    assert!(draw_sprites(&mut actual, &library, &broken).is_err());
    actual.rgba.fill(0);
    draw_available(&mut actual, &library, &broken);
    assert!(actual == reference);
}

#[test]
fn spiral_nen_changes_depth_as_the_two_orbs_pass_the_actor() {
    let media = media();
    let key = SkillKey::new(1, 1, 12);
    if !media.scripts.skills.contains_key(&key) {
        return;
    }
    let body = actor::ground(&media, key, Gait::Idle, false, false).unwrap();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut session = Session::new(media.clone(), Scenario::new(key, 0).unwrap()).unwrap();
    // Measured after the first passive_before record, before and after
    // crossing the actor's y. Allow the observed sub-tick position error.
    for (ms, actor_index, reference) in [
        (198., 2, [[645., 241. - 71.], [649., 242. - 74.]]),
        (398., 0, [[668., 261. - 86.], [666., 263. - 85.]]),
    ] {
        let mut view = StageView::new(&media.scripts, &room, None);
        session.advance(ms - session.world().time());
        view.draw_actor(&session);
        assert_eq!(view.sprites.len(), 3);
        assert_eq!(view.sprites[actor_index].motion.id, body.id);
        let orbs = view
            .sprites
            .iter()
            .filter(|s| s.motion.id.ends_with("/spiralnen.ani"));
        assert_eq!(orbs.clone().count(), 2);
        for (orb, expected) in orbs.zip(reference) {
            for (value, target) in orb.anchor.into_iter().zip(expected) {
                assert!((value - target).abs() <= 4., "{ms} ms: {value} vs {target}");
            }
        }
    }
}

#[test]
fn resident_nen_merges_at_the_bag_then_respawns_even_after_event_drain() {
    let media = media();
    let Some(library) = packs() else { return };
    let room = RoomScript {
        view_scale: 1.,
        crop: [400., 0.],
        ..Default::default()
    };
    for id in [12, 15, 16] {
        let key = SkillKey::new(1, 1, id);
        if !media.scripts.skills.contains_key(&key) || six_profession_catalog().find(key).is_none()
        {
            continue;
        }
        let mut session = Session::new(media.clone(), Scenario::new(key, 0).unwrap()).unwrap();
        let costume = actor::costume(&media.scripts, key, &session.world().actor().weapon);
        for (ms, balls, auras) in [
            (75., 2, 0),
            (180., 0, 1),
            (310., 0, 1),
            (750., 0, 0),
            (2110., 2, 0),
        ] {
            session.play_to(ms);
            session.drain_events();
            let mut view = StageView::new(&media.scripts, &room, costume);
            view.draw_actor(&session);
            assert!(
                view.warning.is_none(),
                "{key} at {ms} ms: {:?}",
                view.warning
            );
            let count = |suffix: &str| {
                view.sprites
                    .iter()
                    .filter(|s| s.motion.id.ends_with(suffix))
                    .count()
            };
            assert_eq!(count("/spiralnen.ani"), balls, "{key} at {ms} ms");
            assert_eq!(
                count("/instilwilltonen_nen_aura.ani"),
                auras,
                "{key} at {ms} ms"
            );
            if auras > 0 {
                let aura = view
                    .sprites
                    .iter()
                    .find(|s| s.motion.id.ends_with("/instilwilltonen_nen_aura.ani"))
                    .unwrap();
                assert_eq!(aura.anchor, [313., 145.]);
                assert_eq!(aura.frame_index, if ms == 180. { 2 } else { 7 });
                assert_eq!(
                    count("/instilwilltonen_nen_glow_add.ani"),
                    usize::from(ms == 310.)
                );
            }
            let mut canvas = RgbaCanvas::new(520, 350, [0; 4]);
            draw_sprites(&mut canvas, &library, &view.sprites).unwrap();
        }
        session.reset();
        let mut view = StageView::new(&media.scripts, &room, costume);
        view.draw_actor(&session);
        assert_eq!(view.sprites.len(), 3);
    }
}

#[test]
fn local_job_bindings_composite_each_branch_in_both_directions() {
    let media = media();
    let Some(library) = packs() else { return };
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut canvas = RgbaCanvas::new(420, 350, [0; 4]);
    let mut seen = std::collections::BTreeSet::new();
    for &key in media.scripts.skills.keys() {
        if dnf_skills::catalog::legacy_catalog()
            .profession(key.job, key.branch)
            .is_some()
            || !seen.insert(key.profession())
        {
            continue;
        }
        let profile = dnf_skills::profile::profile(key.profession()).unwrap();
        let costume = actor::costume(&media.scripts, key, profile.weapon)
            .unwrap_or_else(|| panic!("missing costume for {key}"));
        assert_eq!(costume.weapon, profile.weapon, "{key}");
        // 5:5 has no 7142 receipt. Its pose comes from the ATGunner CHR.
        let idle = match (key.job, key.branch) {
            (11, 1) => "ATAnimation/InnerBladeStay.ani",
            (11, 3) => "ATAnimation/StayDaimus.ani",
            (12, 3) => "Animation/PaladinStay.ani",
            (14, 5) => "ATAnimation/InfighterStay.ani",
            (5 | 7 | 8 | 11 | 14, _) => "ATAnimation/Stay.ani",
            (9, 0) => "DSAnimation/Stay.ani",
            _ => "Animation/Stay.ani",
        };
        for (gait, rest, dir) in [
            (Gait::Idle, false, 1),
            (Gait::Idle, true, -1),
            (Gait::Walk, false, -1),
            (Gait::Run, false, 1),
        ] {
            let m = actor::ground(&media, key, gait, rest, false)
                .unwrap_or_else(|| panic!("missing {key} {gait:?}, rest={rest}"));
            if gait == Gait::Idle && !rest {
                assert_eq!(
                    m.id,
                    dnf_script::actor_motion_path(key.job, idle).unwrap(),
                    "{key}"
                );
            }
            let mut view = StageView::new(&media.scripts, &room, Some(costume));
            let pose = Pose {
                x: 210.,
                y: 267.,
                z: 0.,
                dir,
            };
            view.ground_pose(key, m, pose, 0., None);
            assert!(view.warning.is_none(), "{key} {:?}", view.warning);
            assert!(
                view.sprites
                    .iter()
                    .any(|s| s.motion.id == m.id && s.facing == dir),
                "{key} {}",
                m.id
            );
            canvas.rgba.fill(0);
            draw_sprites(&mut canvas, &library, &view.sprites)
                .unwrap_or_else(|e| panic!("{key} {}: {e}", m.id));
            assert!(
                canvas.rgba.chunks_exact(4).any(|p| p[3] > 0),
                "{key} {}",
                m.id
            );
            if (key.job, key.branch, gait, rest) == (13, 1, Gait::Idle, false) {
                // Layer -10001 has its own 62 ms first cel. The 800 ms body
                // must neither freeze it nor apply it to the other lancers.
                view.sprites.clear();
                view.ground_pose(key, m, pose, 100., None);
                let [back, body] = &view.sprites[..] else {
                    panic!("missing or duplicated 13:1 aura")
                };
                assert!(back.motion.id.ends_with("/demoniclancerelease_stay.ani"));
                assert_eq!((back.frame_index, body.frame_index), (1, 0));
                assert_eq!(body.motion.id, m.id);
                view.sprites.clear();
                view.ground_pose(SkillKey::new(13, 2, key.id), m, pose, 100., None);
                assert_eq!(view.sprites.len(), 1);
            }
            if (key.job, key.branch, gait, rest) == (14, 3, Gait::Idle, false) {
                view.sprites.clear();
                view.ground_pose(key, m, Pose { dir: -1, ..pose }, 160., None);
                assert_eq!(view.sprites.len(), 7);
                assert_eq!(view.sprites[6].motion.id, m.id);
                assert_eq!(view.sprites[0].anchor, [249., 228.]);
                for (i, bead) in view.sprites[..6].iter().enumerate() {
                    assert!(bead.motion.id.ends_with(&format!("/stand_{}.ani", i + 1)));
                    assert_eq!((bead.frame_index, bead.facing), (1, -1));
                }
            }
            if (key.job, key.branch, gait, rest) == (2, 3, Gait::Idle, false) {
                for (ms, expected) in [(1490., 20), (1500., 0)] {
                    view.sprites.clear();
                    view.ground_pose(key, m, pose, ms, None);
                    let drones: Vec<_> = view
                        .sprites
                        .iter()
                        .filter(|s| s.motion.id.ends_with("/hs-1_3rd_08_hologram_body.ani"))
                        .map(|s| (s.frame_index, s.anchor[0]))
                        .collect();
                    assert_eq!(drones, [(expected, 255.), (expected, 155.)], "{ms} ms");
                }
            }
        }
    }
    assert_eq!(seen.len(), 63);
}

#[test]
fn nen_shot_uses_the_clock_of_each_observed_phase_for_layer_10001() {
    // 7142, 1:1:12 level 52, right-facing. The cast and its front layer
    // advance together. On release, child frame 2 occurs on body frame 3.
    let media = media();
    let key = SkillKey::new(1, 1, 12);
    if !media.scripts.skills.contains_key(&key) {
        return;
    }
    let mut session = Session::new(media.clone(), Scenario::new(key, 0).unwrap()).unwrap();
    let costume = actor::costume(&media.scripts, key, &session.world().actor().weapon).unwrap();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    for (phase, ms, frame, effect_frame) in [("cast", 64., 2, 2), ("shoot", 260., 3, 2)] {
        session.play_to(ms);
        let id = format!("character/fighter/animation/energyball{phase}_body.ani");
        let mut view = StageView::new(&media.scripts, &room, Some(costume));
        view.track(session.world().active().unwrap(), None);
        let [actor, front] = &view.sprites[..] else {
            panic!("unexpected {phase} layers")
        };
        assert_eq!(actor.motion.id, id);
        assert_eq!(actor.frame_index, frame);
        assert_eq!(actor.avatar.unwrap().id, costume.id);
        assert_eq!(
            front.motion.id,
            format!("character/fighter/effect/animation/energyball/{phase}.ani")
        );
        assert_eq!(front.frame_index, effect_frame);
        assert_eq!(actor.anchor, front.anchor);
        assert_eq!(actor.facing, front.facing);
    }
}

#[test]
fn stance_frames_and_draw_order_match_the_legacy_stage_at_each_tick() {
    use serde_json::json;
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    type Cell = (usize, u32, [f32; 2], [f32; 2], f32, [u8; 4]);
    fn rgba(f: &dnf_script::FrameScript) -> [u8; 4] {
        let mut c = [255; 4];
        if let Some(tint) = f.events.iter().find(|e| e.tag == "rgba") {
            for (channel, value) in c.iter_mut().zip(&tint.args) {
                *channel = value.as_i64().unwrap_or(255) as u8;
            }
        }
        c[3] = (f.alpha * 255.).round() as u8;
        c
    }
    #[derive(serde::Deserialize)]
    struct Reference {
        key: String,
        paths: Vec<String>,
        rows: Vec<(f64, Vec<Cell>)>,
    }
    let Some(dir) = std::env::var_os("DNF_LEGACY_ROOT").map(PathBuf::from) else {
        return;
    };
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/reference-stances.mjs");
    if !file.is_file() || !dir.join("striker/stage.mjs").is_file() {
        return;
    }
    let media = media();
    let mut transforms = serde_json::Map::new();
    for job in &dnf_skills::catalog::legacy_catalog().professions {
        let key = dnf_core::ProfessionKey::new(job.job, job.branch).skill(5);
        let mut stack = vec![media.resolve(key, "rest").unwrap()];
        while let Some(m) = stack.pop() {
            if transforms.contains_key(&m.id) {
                continue;
            }
            let frames = m
                .frames
                .iter()
                .map(|f| {
                    f.images.first().map(|im| {
                        json!({"pos":f.offset,"scale":f.scale,"angle":f.rotation_rad,
                    "rgba":rgba(f),"body":im.path.contains('%')})
                    })
                })
                .collect::<Vec<_>>();
            transforms.insert(m.id.clone(), json!(frames));
            stack.extend(
                m.layers
                    .iter()
                    .map(|l| media.scripts.motion(&l.clip).unwrap()),
            );
        }
    }
    let mut child = match Command::new("node")
        .arg(file)
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        result => result.unwrap(),
    };
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&transforms).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut jobs = 0;
    let mut total = 0;
    for line in String::from_utf8(output.stdout).unwrap().lines() {
        let data: Reference = serde_json::from_str(line).unwrap();
        let mut scene = Scenario::new(data.key.parse().unwrap(), 0).unwrap();
        scene.options["targets"] = serde_json::json!([]);
        let session = Session::new(media.clone(), scene).unwrap();
        jobs += 1;
        let room = RoomScript::default();
        for (ms, cells) in data.rows {
            let mut stage = StageView::new(&media.scripts, &room, None);
            stage.idle(ms, &session);
            let actual: Vec<Cell> = stage
                .sprites
                .iter()
                .map(|s| {
                    let i = data.paths.iter().position(|p| p == &s.motion.id).unwrap();
                    let n = s.frame_index;
                    let f = &s.motion.frames[n as usize];
                    if let Some(t) = s.transform {
                        let [r, g, b] = t.tint;
                        (
                            i,
                            n,
                            t.offset,
                            t.scale,
                            t.angle,
                            [r, g, b, t.alpha].map(|c| (c * 255.).round() as u8),
                        )
                    } else {
                        (i, n, f.offset, f.scale, f.rotation_rad, rgba(f))
                    }
                })
                .collect();
            assert_eq!(actual, cells, "{} {ms} ms", data.key);
            total += 1;
        }
    }
    assert_eq!(jobs, 6);
    assert!(total > 3000);
    eprintln!("{jobs} professions, {total} stance samples compared with StageBoard");
}

#[test]
fn all_six_empty_room_poses_loop_with_their_attached_layers() {
    let media = media();
    // Legacy authored/evidence/stance.test.mjs, including the root ANI.
    for (key, duration, n) in [
        ("0:1:9", 9450., 16),
        ("0:2:60", 12120., 18),
        ("0:3:103", 9750., 30),
        ("0:4:21", 10260., 19),
        ("0:5:284", 8560., 23),
        ("1:2:1", 10640., 18),
    ] {
        let mut scene = Scenario::new(key.parse().unwrap(), 0).unwrap();
        scene.options["targets"] = serde_json::json!([]);
        let mut session = Session::new(media.clone(), scene).unwrap();
        let m = media
            .resolve(session.scene().key.profession().skill(5), "rest")
            .unwrap();
        let clock = convert_clip(m, 1.).unwrap();
        assert_eq!(clock.duration_ms, duration);
        assert_eq!(m.layers.len() + 1, n);
        let mut seen = std::collections::BTreeSet::new();
        for f in &clock.frames {
            let steps = ground_at(&session, f.start_ms);
            assert!(
                steps.iter().any(|(id, _)| id == &m.id),
                "{key} missing {}",
                m.id
            );
            assert_eq!(steps, ground_at(&session, f.start_ms + duration), "{key}");
            seen.extend(steps.into_iter().map(|(id, _)| id));
        }
        assert_eq!(seen.len(), n, "{key} {seen:?}");
        session.input("right", true);
        assert!(ground_at(&session, 0.)[0].0.ends_with("/move.ani"));
        assert_ne!(ground_at(&session, 0.), ground_at(&session, 230.));
        session.input("right", false);
        session.input("right", true);
        assert!(ground_at(&session, 0.)[0].0.ends_with("/dash.ani"));
        assert_ne!(ground_at(&session, 0.), ground_at(&session, 230.));
        session.input("right", false);
        assert!(ground_at(&session, 0.).iter().any(|(id, _)| id == &m.id));
    }
}

#[test]
fn camouflage_only_dims_the_mechanic_avatar_until_reset() {
    let media = media();
    let room = RoomScript::default();
    let key = SkillKey::new(2, 3, 43);
    let mut scene = Scenario::new(key, 0).unwrap();
    scene.inputs.clear();
    let mut session = Session::new(media.clone(), scene).unwrap();
    let inspect = |s: &Session, faded: bool| {
        let mut view = StageView::new(&media.scripts, &room, None);
        view.draw_actor(s);
        let mut avatar = false;
        for sprite in &view.sprites {
            let f = &sprite.motion.frames[sprite.frame_index as usize];
            let body = f.images.iter().any(|im| im.path.contains('%'));
            avatar |= body;
            let alpha = sprite.transform.map_or(f.alpha, |p| p.alpha);
            if body || sprite.motion.id.contains("/hs1/") {
                let expected = if body && faded {
                    f.alpha * 128. / 255.
                } else {
                    f.alpha
                };
                assert!(
                    (alpha - expected).abs() < 0.001,
                    "{} {alpha} vs {expected}",
                    sprite.motion.id
                );
            }
        }
        assert!(avatar);
    };
    inspect(&session, false);
    assert!(session.input("A", true));
    session.input("A", false);
    session.advance(1000.);
    inspect(&session, true);
    session.reset();
    inspect(&session, false);
}

#[test]
fn frenzy_loops_in_combat_but_the_rest_layers_only_play_in_an_empty_room() {
    let media = media();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let key = SkillKey::new(0, 3, 103);
    let mut session = Session::new(media.clone(), Scenario::new(key, 0).unwrap()).unwrap();
    let costume = actor::costume(&media.scripts, key, "heavy");
    let Some(library) = packs() else { return };
    assert!(!session.world().targets().is_empty());
    for (time, aura) in [(0., 0), (110., 1), (810., 0), (3320., 1), (5320., 5)] {
        session.advance(time - session.world().time());
        let mut view = StageView::new(&media.scripts, &room, costume);
        view.draw_actor(&session);
        assert!(view.warning.is_none());
        let last = view.sprites.last().unwrap();
        assert!(last.motion.id.ends_with("/frenzy/buff.ani"));
        assert_eq!(last.frame_index, aura);
        assert_eq!(view.sprites.len(), 2);
        assert!(view.sprites[0].motion.id.ends_with("/stay.ani"));
        for sprite in &mut view.sprites {
            sprite.anchor = [200., 260.];
        }
        let mut canvas = RgbaCanvas::new(400, 320, [0; 4]);
        draw_sprites(&mut canvas, &library, &view.sprites).unwrap();
        let original = canvas.rgba.clone();
        canvas.rgba.fill(0);
        view.sprites.pop();
        draw_sprites(&mut canvas, &library, &view.sprites).unwrap();
        assert!(original != canvas.rgba, "invisible aura at {time}");
    }
    session.input("left", true);
    session.advance(100.);
    let mut view = StageView::new(&media.scripts, &room, costume);
    view.draw_actor(&session);
    assert!(view.sprites[0].motion.id.ends_with("/move.ani"));
    assert!(
        view.sprites
            .iter()
            .all(|s| s.facing == -1 && s.anchor == view.sprites[0].anchor)
    );
    session.input("left", false);
    assert!(session.press_skill(key.profession().skill(76), 0));
    let mut view = StageView::new(&media.scripts, &room, costume);
    view.draw_actor(&session);
    assert_eq!(view.sprites.len(), 1);
    assert!(view.sprites[0].motion.id.ends_with("/stay.ani"));

    let mut scene = Scenario::new(key, 0).unwrap();
    scene.options["targets"] = serde_json::json!([]);
    let mut empty = Session::new(media.clone(), scene).unwrap();
    empty.advance(3320.);
    let mut view = StageView::new(&media.scripts, &room, costume);
    view.draw_actor(&empty);
    let i = view
        .sprites
        .iter()
        .position(|s| s.motion.id.ends_with("/berserker_3rd_berserker.ani"))
        .unwrap();
    assert_eq!(view.sprites[i].frame_index, 32);
    assert!(
        view.sprites[..i]
            .iter()
            .any(|s| s.motion.id.contains("/berserker_3rd/"))
    );
    assert!(
        view.sprites[i + 1..]
            .iter()
            .any(|s| s.motion.id.contains("/berserker_3rd/"))
    );
    assert!(
        view.sprites
            .last()
            .unwrap()
            .motion
            .id
            .ends_with("/frenzy/buff.ani")
    );
    for sprite in &mut view.sprites {
        sprite.anchor = [200., 260.];
    }
    let mut canvas = RgbaCanvas::new(400, 320, [0; 4]);
    draw_sprites(&mut canvas, &library, &view.sprites).unwrap();
    let full = canvas.rgba.clone();
    view.sprites
        .retain(|s| !s.motion.id.contains("/berserker_3rd/"));
    canvas.rgba.fill(0);
    draw_sprites(&mut canvas, &library, &view.sprites).unwrap();
    assert!(full != canvas.rgba, "empty-room ribbons were invisible");
}

#[test]
fn practical_shift_recovers_on_the_last_cel_until_movement_or_timeout() {
    let key = SkillKey::new(3, 3, 416);
    for walk in [false, true] {
        let mut s = Session::new(media(), Scenario::new(key, 0).unwrap()).unwrap();
        s.play_to(255.);
        assert!(s.world().active().is_none());
        let recovery = |s: &Session| {
            ground_at(s, 110.).iter().any(|(path, frame)| {
                path.ends_with("/warpondamagebmappear_body.ani") && *frame == 1
            })
        };
        assert!(recovery(&s), "{:?}", ground_at(&s, 110.));
        if walk {
            s.input("left", true);
            s.advance(30.);
            s.input("left", false);
        } else {
            s.advance(200.);
        }
        assert!(!recovery(&s));
    }
}

#[test]
fn thirst_overrides_the_ordinary_target_stance_until_movement() {
    let media = media();
    let mut session =
        Session::new(media, Scenario::new("0:3:23".parse().unwrap(), 0).unwrap()).unwrap();
    assert!(ground_at(&session, 0.)[0].0.ends_with("/stay.ani"));
    session.input("A", true);
    session.input("A", false);
    session.advance(2500.);
    assert!(session.world().has("thirst"));
    assert!(
        ground_at(&session, 100.)[0]
            .0
            .ends_with("/staysacrifice.ani")
    );
    session.input("up", true);
    assert!(ground_at(&session, 100.)[0].0.ends_with("/move.ani"));
}

/// Resolve the actual body, costume, weapon and effect frames from the local
/// packs. A timeline-only check would miss an unavailable equipment frame.
#[test]
fn all_ground_frames_composite_from_the_local_packs() {
    let media = media();
    let Some(lib) = packs() else { return };
    let mut sample = RgbaCanvas::new(420, 350, [0; 4]);
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    for key in ["0:1:9", "0:2:60", "0:3:103", "0:4:21", "0:5:284", "1:2:1"] {
        let mut scene = Scenario::new(key.parse().unwrap(), 0).unwrap();
        scene.options["targets"] = serde_json::json!([]);
        let mut session = Session::new(media.clone(), scene).unwrap();
        let skill = session.scene().key.profession().skill(5);
        let id = format!("training.{}", session.world().actor().weapon);
        let costume = media
            .scripts
            .character(&id)
            .unwrap_or_else(|| panic!("absent {id}"));
        for (row, action) in ["rest", "move", "dash"].into_iter().enumerate() {
            if row > 0 {
                session.input("right", false);
                session.input("right", true);
            }
            let path = if row == 2 && skill.job == 1 {
                "character/fighter/animation/dash.ani"
            } else {
                action
            };
            let m = media.resolve(skill, path).unwrap();
            let clock = convert_clip(m, 1.).unwrap();
            for frame in &clock.frames {
                let mut view = StageView::new(&media.scripts, &room, Some(costume));
                view.idle(frame.start_ms, &session);
                assert!(
                    view.sprites.iter().any(|s| s.motion.id == m.id),
                    "{key} {action} {}",
                    frame.frame
                );
                for s in &mut view.sprites {
                    s.anchor = [210., 267.];
                }
                sample.rgba.fill(0);
                draw_sprites(&mut sample, &lib, &view.sprites)
                    .unwrap_or_else(|e| panic!("{key} {action} frame {}: {e}", frame.frame));
                assert!(sample.rgba.chunks_exact(4).any(|p| p[3] > 0));
            }
        }
    }
}

#[test]
fn accel_drive_front_layers_honor_the_same_act_frame_zero_delay_as_their_owner() {
    let media = media();
    let key = SkillKey::new(14, 5, 315);
    let mut session = Session::new(media.clone(), Scenario::new(key, 0).unwrap()).unwrap();
    let room = RoomScript::default();
    for (ms, frame) in [(1330., 1), (1390., 2)] {
        session.play_to(ms);
        let t = &session.world().objects()[0].track;
        assert_eq!(t.object, Some(109128449));
        assert_eq!(t.frame, frame);
        let mut view = StageView::new(&media.scripts, &room, None);
        view.track(t, None);
        assert!(view.warning.is_none());
        // The front ANI has a blank frame 0 on the root and its ALS
        // children. The ink and shock wave must both appear at frame 1.
        for suffix in ["frontfinish_00.ani", "frontfinish_22.ani"] {
            let layer = view
                .sprites
                .iter()
                .find(|s| s.motion.id.ends_with(suffix))
                .unwrap();
            assert_eq!(layer.frame_index, frame as u32, "{suffix} at {ms}");
        }
    }
}
