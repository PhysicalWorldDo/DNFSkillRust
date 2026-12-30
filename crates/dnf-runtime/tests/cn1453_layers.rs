//! Colour, clocks and expiry of actor-side SPECTRUM. Static children and
//! marker-driven copies have their own motions, never a second attack.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn empty_room(id: u32, vp: u32) -> Session {
    let mut scene = Scenario::new(SkillKey::new(14, 5, id), vp).unwrap();
    scene.options["targets"] = json!([]);
    Session::new(MEDIA.clone(), scene).unwrap()
}

#[test]
fn ducking_step_leaves_full_color_costume_poses_only_until_the_jab() {
    // BAG191x08, AIR192x08 and FAR196x01: the first image stays at
    // takeoff. It is still visible just before the body changes motion.
    for (dir, hit) in [(1, true), (1, false), (-1, false)] {
        let key = SkillKey::new(14, 5, 293);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["x"] = 700.into();
        scene.options["targets"] = if hit {
            json!([{"mode":"lock","dx":100}])
        } else {
            json!([])
        };
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        let x = session.world().actor().pose.x;
        session.play_to(16.);
        let trails = session.world().afterimages();
        assert_eq!(trails.len(), 1);
        let first = &trails[0];
        assert_eq!(first.color, [255, 255, 255, 127]);
        assert!(!first.mono);
        assert_eq!(first.pose.x, x);
        assert_eq!(first.pose.dir, dir);
        assert_eq!(first.fade(80.), 0.5);
        session.play_to(60.);
        assert_eq!(session.world().afterimages().len(), 1);
        let middle = session.world().actor().pose;
        session.play_to(112.);
        let trails = session.world().afterimages();
        assert_eq!(trails.len(), 2);
        assert_eq!(trails[1].pose, middle);
        assert_eq!(trails[1].fade(140.), 0.5);
        session.play_to(124.);
        assert_eq!(session.world().active().unwrap().index, 1);
        assert!(session.world().afterimages().is_empty());
        session.play_to(540.);
        assert_eq!(session.report().contacts.len(), usize::from(hit));
        assert!(session.world().afterimages().is_empty());
        assert!(session.report().missing.is_empty());
    }
}

#[test]
fn rage_leaves_blue_ten_ms_trails_on_each_dash_but_not_on_the_following_punches() {
    // BAG219x04 shows blue outlines at 26, 409 and 980 ms, gone by
    // 64, 489 and 1009 ms, despite the 1 s fade clock in each header.
    for dx in [100, -100] {
        let key = SkillKey::new(14, 5, 307);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["x"] = 700.into();
        scene.options["targets"] = json!([{"mode":"lock","dx":dx}]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        let mut counts = [0; 3];
        for ms in (4..=1296).step_by(4) {
            s.play_to(ms as f64);
            let track = s.world().active().unwrap();
            let trails = s.world().afterimages();
            if !matches!(track.index, 0 | 2 | 4) {
                assert!(trails.is_empty(), "image left in attack at {ms}");
                continue;
            }
            let index = track.index / 2;
            counts[index] = counts[index].max(trails.len());
            for item in trails {
                assert_eq!(item.path, track.motion.clock.path);
                assert!(item.mono);
                assert_eq!(item.color, [20, 130, 240, 255]);
                assert!(item.fade(ms as f64) > 0.89);
            }
        }
        // The pose remains live through the observed 8 ms hand-off.
        // Sampling from takeoff gives 0..50, 0..100, 0..50 inclusive.
        assert_eq!(counts, [6, 11, 6]);
        s.play_to(2900.);
        assert!(s.world().afterimages().is_empty());
        assert_eq!(s.report().contacts.len(), 7);
        assert!(s.report().missing.is_empty());
    }
}

#[test]
fn both_rage_skids_follow_the_feet_and_keep_their_own_facing_after_the_turn() {
    // BAG219x04: relative to the actor the SkidSpark peaks stay within
    // two screen pixels, even when the second dash reaches the far side.
    for dir in [1, -1] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 307), 0).unwrap();
        scene.options["x"] = 720.into();
        scene.options["dir"] = (-dir).into();
        scene.options["targets"] = json!([{"mode":"lock","x":720 + 100 * dir}]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        let mut starts = [None; 2];
        let mut turns = [false; 2];
        for ms in (4..=1360).step_by(4) {
            s.play_to(ms as f64);
            let w = s.world();
            let t = w.active().unwrap();
            for e in w.effects() {
                let fx = &e.track;
                let skid = match fx.motion.clock.path.rsplit('/').next().unwrap() {
                    "atimperiumrage02dash_00.ani" => 0,
                    "atimperiumrage03dash_00.ani" => 1,
                    _ => continue,
                };
                assert_eq!(fx.rate, 1.);
                assert_eq!(fx.pose.dir, if skid == 0 { dir } else { -dir });
                assert_eq!((fx.pose.x, fx.pose.y), (t.pose.x, t.pose.y));
                turns[skid] |= fx.pose.dir != t.pose.dir;
                assert!(fx.frame < 7);
                let first = starts[skid].get_or_insert(fx.start);
                assert_eq!(*first, fx.start);
                assert!((fx.elapsed - fx.frame as f64 * 50.).abs() < 50.001);
            }
        }
        assert_eq!(turns, [true, true]);
        for (start, expected) in starts.into_iter().zip([368.18, 959.84]) {
            assert!((start.unwrap() - expected).abs() <= 10., "{starts:?}");
        }
        assert!(s.report().missing.is_empty());
    }
}

#[test]
fn rage_charge_shades_the_actor_and_its_background_flash_independently() {
    // BAG219x04. A white 228 room pixel falls to 112 after the opening,
    // then to 59 during 04_body. The cyan flash lies behind that last
    // cover and its brightest pixels still cannot exceed 135.
    let key = SkillKey::new(14, 5, 307);
    let mut session = Session::new(MEDIA.clone(), Scenario::new(key, 0).unwrap()).unwrap();
    let colors = |s: &Session, top| {
        s.world()
            .screen_flashes(top)
            .map(|(c, _)| c)
            .collect::<Vec<_>>()
    };
    session.play_to(60.);
    assert_eq!(colors(&session, false), [[0, 0, 0, 52]]);
    session.play_to(280.);
    assert_eq!(colors(&session, false), [[0, 0, 0, 130]]);
    // 02_body #5 omits LAYER and EFFECT. The totem's dark bands also
    // get the white +30 foreground tint (BAG219x04, 747.35 ms).
    session.play_to(748.);
    assert_eq!(colors(&session, true), [[255, 255, 255, 30]]);
    session.play_to(800.);
    assert!(colors(&session, true).is_empty());
    // 03_body #9 explicitly specifies the bottom layer instead.
    session.play_to(1540.);
    assert_eq!(colors(&session, false).last(), Some(&[255, 255, 255, 30]));
    assert!(colors(&session, true).is_empty());
    session.play_to(1700.);
    assert!(colors(&session, true).is_empty());
    session.play_to(2120.);
    assert_eq!(colors(&session, false), [[0, 0, 0, 130]]);
    assert_eq!(colors(&session, true), [[0, 0, 0, 120]]);
    session.play_to(2192.);
    let room = colors(&session, false);
    assert_eq!(room.len(), 2);
    assert_eq!(&room[0][..3], &[0; 3]);
    assert!(room[0][3] > 0 && room[0][3] < 130);
    assert_eq!(room[1], [192, 255, 255, 140]);
    assert_eq!(colors(&session, true), [[0, 0, 0, 120]]);
    session.play_to(2272.);
    assert!(colors(&session, true).is_empty());
    session.play_to(2320.);
    assert_eq!(colors(&session, false).len(), 1);
    session.play_to(2360.);
    assert!(colors(&session, false).is_empty());
    assert_eq!(session.report().contacts.len(), 7);
    let mut empty = empty_room(307, 0);
    empty.play_to(80.);
    assert!(empty.report().begin.is_empty());
    assert!(colors(&empty, true).is_empty() && colors(&empty, false).is_empty());
}

#[test]
fn hurricane_takes_the_start_and_loop_trails_from_their_own_bodies() {
    for (vp, suffix) in [(0, "loop_body.ani"), (1, "loopvp_body.ani")] {
        let mut session = empty_room(302, vp);
        session.play_to(116.);
        assert!(session.world().afterimages().is_empty());
        session.play_to(124.);
        let trails = session.world().afterimages();
        assert_eq!(trails.len(), 1, "vp{vp}");
        let start = &trails[0];
        assert!(start.path.ends_with("start_body.ani"));
        assert_eq!(start.color, [20, 130, 240, 255]);
        assert!((start.fade(180.) - 0.5).abs() < 0.04);
        assert_eq!(start.fade(248.), 0.);
        session.play_to(256.);
        assert!(session.world().afterimages().is_empty());
        let loop_start = session.world().active().unwrap().start;
        session.play_to(loop_start + 176.);
        assert!(session.world().afterimages().is_empty());
        session.play_to(loop_start + 185.);
        let trails = session.world().afterimages();
        assert_eq!(trails.len(), 1, "vp{vp}");
        let image = &trails[0];
        assert!(image.path.ends_with(suffix));
        assert_eq!(image.color, [20, 130, 240, 255]);
        assert!((image.fade(loop_start + 270.) - 0.5).abs() < 0.04);
        assert_eq!(image.fade(loop_start + 368.), 0.);
        session.play_to(2000.);
        assert!(session.world().afterimages().is_empty());
        assert!(session.report().hits.is_empty());
    }
}

#[test]
fn legacy_kicks_still_emit_their_own_monochrome_trail() {
    let scene = Scenario::new(SkillKey::new(1, 2, 82), 2).unwrap();
    let mut session = Session::new(MEDIA.clone(), scene).unwrap();
    for ms in (0..=2400).step_by(20) {
        session.play_to(ms as f64);
        let world = session.world();
        if let Some(image) = world.afterimages().first() {
            assert!(image.path.ends_with("randomkickvploop_body.ani"));
            assert_eq!(image.color, [80, 188, 223, 127]);
            assert!(image.mono);
            assert_eq!(image.fade(world.now() + 300.), 0.);
            return;
        }
    }
    panic!("missing legacy VP2 trail");
}

#[test]
fn accel_drive_echoes_keep_the_body_rate_and_finish_independently() {
    // C04/C01/MISS52 and C53/MISS51. Last visible cel 208 of copy 3.
    // These are image bounds, not the contact time of the ACT shockwave.
    for (charged, observed) in [(false, &[990., 992., 998.][..]), (true, &[972., 974.][..])] {
        let mut session = empty_room(315, 0);
        if charged {
            session.advance(35_020.);
        }
        assert_eq!(session.world().flag("infighterAggressive"), charged);
        let start = session.world().now();
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.input("A", false);
        let mut first = [None; 3];
        let mut last = [0.; 3];
        let mut cells = [0_u8; 3];
        for _ in 0..280 {
            session.advance(4.);
            let w = session.world();
            for effect in w.effects() {
                let t = &effect.track;
                let path = &t.motion.clock.path;
                let Some(index) = [
                    "spectrum1_body.ani",
                    "spectrum2_body.ani",
                    "spectrum3_body.ani",
                ]
                .iter()
                .position(|suffix| path.ends_with(suffix)) else {
                    continue;
                };
                first[index].get_or_insert(w.now() - start);
                last[index] = w.now() - start;
                cells[index] |= 1 << t.frame;
            }
        }
        assert_eq!(cells, [0b11_1111; 3]);
        for (begin, end) in first.into_iter().zip(last) {
            let duration = end - begin.unwrap() + 4.;
            let expected = if charged { 244. } else { 250. };
            assert!((duration - expected).abs() <= 10., "{charged} {duration}");
        }
        for &at in observed {
            assert!((last[2] - at).abs() <= 10., "{charged} {last:?} {at}");
        }
        assert!(session.report().hits.is_empty());
    }
}

#[test]
fn hurricane_vp2_and_spectrum_marker_objects_do_not_create_actor_trails() {
    for (id, vp) in [(302, 2), (315, 0)] {
        let mut session = empty_room(id, vp);
        for ms in (0..=1600).step_by(40) {
            session.play_to(ms as f64);
            assert!(session.world().afterimages().is_empty(), "{id} {ms}");
        }
    }
}

#[test]
fn brutal_second_trail_holds_its_world_anchor_and_shares_the_punch_clock() {
    // Trail02N/D register at hit2 in C02 and UI7, and at the same
    // unscaled offset on C16 / MISS38. The latter pair distinguishes
    // the 60 ms stop from a longer duration on the first image.
    let key = SkillKey::new(14, 5, 311);
    for (vp, dir, hit) in [(0, 1, true), (0, -1, true), (1, 1, false), (1, 1, true)] {
        let mut scene = Scenario::new(key, vp).unwrap();
        scene.options["dir"] = dir.into();
        if !hit {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        let mut starts = [None; 5];
        let mut stepped = false;
        for i in 1..=234 {
            s.play_to(f64::from(i) * 4.);
            let w = s.world();
            let Some(fx) = w.effects().iter().find(|fx| {
                fx.track
                    .motion
                    .clock
                    .path
                    .ends_with("/atbrutalcombination02front_02.ani")
            }) else {
                continue;
            };
            let t = w.active().unwrap();
            let draw = &fx.track;
            if draw.frame >= 5 {
                break;
            }
            starts[draw.frame as usize].get_or_insert(w.now());
            assert!(t.stage.motion.ends_with("atbrutalcombination2_body.ani"));
            assert_eq!(draw.pose.x, t.from.x + 80. * f64::from(dir));
            assert_eq!(draw.pose.dir, dir);
            assert_eq!(draw.scale, if vp == 0 { 1. } else { 1.3 });
            assert_eq!(draw.rate, t.rate);
            stepped |= t.pose.x == t.from.x + 60. * f64::from(dir);
        }
        assert!(stepped);
        let [first, second, _, _, fifth] = starts.map(Option::unwrap);
        let expected = if vp == 0 { 490. } else { 72. };
        let stop = if hit { 60. } else { 0. };
        let cel = if vp == 0 { 35. } else { 36. };
        assert!((first - expected).abs() <= 10., "{starts:?}");
        assert!((second - first - stop - cel).abs() <= 10., "{starts:?}");
        assert!((fifth - first - stop - 4. * cel).abs() <= 10., "{starts:?}");
        s.play_to(1660.);
        assert!(!s.world().effects().iter().any(|fx| {
            fx.track
                .motion
                .clock
                .path
                .ends_with("/atbrutalcombination02front_02.ani")
        }));
    }
}
