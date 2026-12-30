//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(1, 1, id), variant).unwrap();
    scene.inputs.clear();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}
fn tap(s: &mut Session, key: &str) {
    assert!(s.input(key, true), "{key}: {:?}", s.report().refused);
    s.input(key, false);
}
fn near(at: f64, expected: f64) {
    assert!((at - expected).abs() < 19.5, "{at} vs {expected}");
}
fn check_times(actual: impl Iterator<Item = f64>, expected: &[f64]) {
    let times: Vec<_> = actual.collect();
    assert_eq!(times.len(), expected.len(), "{times:?} vs {expected:?}");
    for (at, &reference) in times.into_iter().zip(expected) {
        near(at, reference);
    }
}

#[test]
fn s002_crouch_slides_on_entry_then_counters_or_cancels() {
    for (key, bag, end) in [("X", true, 827.), ("X", false, 742.), ("jump", true, 463.)] {
        let mut s = session(2, 0, 1, bag);
        s.input("right", true);
        tap(&mut s, "A");
        s.advance(45.);
        s.input("right", false);
        s.advance(415.);
        tap(&mut s, key);
        s.advance(1800.);
        let r = s.report();
        assert_eq!(r.actor[0], 633.);
        assert_eq!(r.begin.len(), 1);
        assert_eq!(r.end.len(), 1);
        near(r.end[0].0, end);
        assert_eq!(r.motions.len(), if key == "X" { 2 } else { 1 });
        check_times(
            r.contacts.iter().map(|v| v.0),
            if key == "X" && bag { &[511.] } else { &[] },
        );
        assert!(r.hits.is_empty() && r.missing.is_empty(), "{r:?}");
        assert!(!s.input("X", true));
    }
    let mut s = session(2, 0, 1, true);
    tap(&mut s, "A");
    s.advance(2100.);
    let r = s.report();
    near(r.end[0].0, 2004.);
    assert!(r.contacts.is_empty());
    assert_eq!(r.actor[0], 613.);
}

#[test]
fn s005_uppercut_only_freezes_on_contact() {
    for (dir, bag, x, end, contacts) in [
        (1, true, 752., 404., &[101.][..]),
        (-1, true, 473., 289., &[][..]),
        (1, false, 753., 288., &[][..]),
    ] {
        let mut s = session(5, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(212.);
        assert_eq!(s.report().actor[0] == 613., dir == 1 && bag);
        s.advance(500.);
        let r = s.report();
        check_times(r.contacts.iter().map(|v| v.0), contacts);
        near(r.end[0].0, end);
        assert!((r.actor[0] - x).abs() <= 1.);
    }
}

#[test]
fn s006_missed_kick_only_raises_dust() {
    for (dir, bag, end) in [(1, true, 242.), (-1, true, 157.), (1, false, 155.)] {
        let mut s = session(6, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1300.);
        let r = s.report();
        near(r.end[0].0, end);
        let hit = bag && dir == 1;
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[64.] } else { &[] },
        );
        assert_eq!(r.objects.len(), usize::from(hit));
        assert_eq!(r.effects.len(), if hit { 2 } else { 1 });
        if hit {
            assert_eq!(r.objects[0].1, 26802);
            near(r.objects[0].0, 63.);
        }
    }
}

#[test]
fn s008_illusion_explodes_on_the_bag_even_when_facing_away() {
    for dir in [1, -1] {
        let mut s = session(8, 0, dir, true);
        tap(&mut s, "A");
        s.advance(490.);
        assert_eq!(s.world().objects()[0].track.pose.x, 713.);
        s.advance(1400.);
        let r = s.report();
        near(r.end[0].0, 242.);
        check_times(
            r.contacts.iter().map(|v| v.0),
            &[465., 502., 549., 590., 631., 674., 714., 756., 799., 839.],
        );
        assert_eq!(r.objects.len(), 1);
        assert!(s.world().objects().is_empty());
    }
    let mut scene = Scenario::new(SkillKey::new(1, 1, 8), 0).unwrap();
    scene.options["targets"] = json!([{"id":"bag","x":713,"y":255,"mode":"lock"}]);
    scene.inputs = serde_json::from_value(json!([
        {"time":0,"key":"A","down":true},
        {"time":350,"key":"target","down":true,"params":{"id":"bag","x":702,"y":255}},
        {"time":545,"key":"target","down":true,"params":{"id":"bag","x":1100,"y":255}}
    ]))
    .unwrap();
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(800.);
    assert_eq!(s.world().objects()[0].track.pose.x, 702.);
    assert_eq!(s.report().contacts.len(), 2);
}

#[test]
fn s009_suplex_attempt_pauses_on_a_locked_target_without_settling_damage() {
    for (dir, bag, end) in [(1, true, 390.), (-1, true, 305.), (1, false, 301.)] {
        let mut s = session(9, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(600.);
        let r = s.report();
        near(r.end[0].0, end);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if bag && dir == 1 { &[7.] } else { &[] },
        );
        assert!(r.hits.is_empty());
        assert_eq!(r.effects.len(), 1);
        assert_eq!(r.actor[0], 613.);
    }
}

#[test]
fn s012_energy_ball_flies_until_contact_or_room_exit() {
    for (dir, bag, removed) in [(1, true, 382.), (-1, true, 979.), (1, false, 1437.)] {
        let mut s = session(12, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(210.);
        let t = &s.world().objects()[0].track;
        if dir == 1 && bag {
            assert!(
                (t.pose.x - 713.).abs() < 2. && t.pose.z == 62.,
                "{:?}",
                t.pose
            );
        } else {
            assert_eq!(t.pose.z, 63.);
        }
        s.advance(1600.);
        let r = s.report();
        near(r.end[0].0, 600.);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if bag && dir == 1 { &[111.] } else { &[] },
        );
        assert_eq!(r.effects.len(), usize::from(bag && dir == 1));
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.removals.len(), 1);
        near(r.removals[0].0, removed);
    }
    let mut scene = Scenario::new(SkillKey::new(1, 1, 12), 0).unwrap();
    scene.options["targets"] = json!([{"x":1080,"y":255,"mode":"lock"}]);
    scene.inputs.clear();
    let mut s = Session::new(crate::media(), scene).unwrap();
    tap(&mut s, "A");
    s.advance(1800.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 1);
    assert!(r.contacts[0].0 > 600.);
    assert_eq!(r.effects.len(), 1);
    near(r.removals[0].0 - r.contacts[0].0, 278.);
}

#[test]
fn s013_sand_hit_stop_only_extends_the_projectile_that_connects() {
    let mut times = vec![];
    for (dir, bag, removed) in [(1, true, 492.), (-1, true, 471.), (1, false, 474.)] {
        let mut s = session(13, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(650.);
        let r = s.report();
        near(r.end[0].0, 211.);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if bag && dir == 1 { &[109.] } else { &[] },
        );
        assert_eq!(r.removals.len(), 1);
        near(r.removals[0].0, removed);
        times.push((r.end[0].0, r.removals[0].0));
    }
    assert_eq!(times[1], times[2]);
    assert_eq!(times[0].0, times[1].0);
    assert!((times[0].1 - times[1].1 - 20.).abs() < 5.);
}

#[test]
fn s015_roar_variants_keep_per_target_fx_and_release_the_clone_on_time() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(15, v, dir, bag);
            tap(&mut s, "A");
            s.advance(435.);
            if v == 2 {
                let x = 613. + 170. * f64::from(dir);
                assert_eq!(s.world().objects().len(), 2);
                for obj in s.world().objects() {
                    assert_eq!(obj.track.pose.x, x);
                }
            }
            s.advance(1550.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(r.motions.len(), if v == 2 { 1 } else { 2 });
            near(r.end[0].0, if v == 2 { 195. } else { 335. });
            check_times(
                r.objects.iter().map(|v| v.0),
                if v == 2 { &[195., 400.] } else { &[196.] },
            );
            let at = if v == 2 { 406. } else { 206. };
            check_times(
                r.contacts.iter().map(|v| v.0),
                if bag { std::slice::from_ref(&at) } else { &[] },
            );
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|(_, m)| m.ends_with("dragonboom_normal.ani"))
                    .count(),
                usize::from(v == 1 && bag)
            );
            assert_eq!(r.removals.len(), r.objects.len());
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn s015_delayed_roar_does_not_follow_a_turn_after_recovery() {
    let mut s = session(15, 2, 1, true);
    tap(&mut s, "A");
    s.advance(220.);
    assert!(s.world().active().is_none());
    s.input("left", true);
    s.advance(220.);
    assert!(s.report().actor[0] < 613.);
    assert_eq!(s.world().objects().len(), 2);
    for obj in s.world().objects() {
        assert_eq!(obj.track.pose.x, 783.);
    }
    assert_eq!(s.report().contacts.len(), 1);
}

#[test]
fn s016_energy_field_has_distinct_stationary_moving_and_burst_clocks() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(16, v, dir, bag);
            tap(&mut s, "A");
            s.advance(3200.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(r.end.len(), 1);
            near(r.end[0].0, [1396., 547., 1005.][v as usize]);
            assert_eq!(r.objects[0].1, [21006, 109049297, 109129316][v as usize]);
            let times: Vec<_> = r.contacts.iter().map(|v| v.0).collect();
            match v {
                0 if bag && dir == 1 => {
                    check_times(
                        times.into_iter(),
                        &[
                            270., 397., 457., 515., 575., 633., 690., 753., 811., 869., 922., 983.,
                            1044., 1103., 1158.,
                        ],
                    );
                    near(r.removals[0].0, 1364.);
                }
                1 if bag => {
                    assert_eq!(r.objects.len(), 16, "{:?}", r.objects);
                    assert!(r.objects[1..].iter().all(|v| v.1 == 30582));
                    assert_eq!(times.len(), 16, "{times:?}");
                    near(times[0], 412.);
                    for (i, at) in times[1..].iter().enumerate() {
                        near(*at, 418. + 50. * i as f64);
                    }
                }
                2 if bag => check_times(times.into_iter(), &[557.]),
                _ => {
                    assert!(times.is_empty());
                    assert_eq!(r.objects.len(), 1);
                    if v == 0 {
                        near(r.removals[0].0, 1188.);
                    }
                }
            }
            assert_eq!(r.objects.len(), r.removals.len());
            assert!(r.hits.is_empty());
        }
    }
}

#[test]
fn s017_air_walk_requires_liftoff_and_rebounds_only_on_contact() {
    let mut grounded = session(17, 0, 1, true);
    assert!(!grounded.input("A", true));
    assert!(grounded.report().costs.is_empty());
    for (dir, bag, input, repeat, hits, end) in [
        (1, true, 220., 0., &[269.][..], 1230.),
        (1, true, 430., 0., &[480.][..], 1509.),
        (-1, true, 220., 0., &[][..], 1095.),
        (1, false, 220., 0., &[][..], 1098.),
        (1, true, 220., 520., &[269., 806.][..], 1859.),
        (1, false, 220., 700., &[][..], 1100.),
    ] {
        let mut s = session(17, 0, dir, bag);
        tap(&mut s, "jump");
        s.advance(input);
        assert!(s.input("A", true), "{:?}", s.report());
        if repeat > 0. {
            s.input("A", false);
            s.advance(repeat - input);
            tap(&mut s, "A");
        }
        s.advance(2300.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1);
        assert!(r.refused.is_empty() && r.missing.is_empty(), "{r:?}");
        assert_eq!(r.end.len(), 2, "{r:?}");
        check_times(r.contacts.iter().map(|v| v.0), hits);
        near(r.end[1].0, end);
        assert_eq!(r.actor[2], 0.);
        assert_eq!(
            r.effects
                .iter()
                .filter(|(_, m)| m.ends_with("stomp/hit.ani"))
                .count(),
            hits.len()
        );
        assert!(s.world().active().is_none());
    }
}

#[test]
fn s017_hotbar_can_jump_before_selecting_the_air_walk_shortcut() {
    let mut s = session(5, 0, 1, true);
    tap(&mut s, "jump");
    s.advance(221.);
    assert!((s.report().actor[2] - 79.).abs() <= 4., "{:?}", s.report());
    assert!(
        s.press_skill(SkillKey::new(1, 1, 17), 0),
        "{:?}",
        s.report().refused
    );
    s.advance(410.);
    assert!((s.report().actor[2] - 206.).abs() <= 5.);
    s.advance(650.);
    assert_eq!(s.report().contacts.len(), 1);
    assert_eq!(s.report().actor[2], 0.);
    assert!(s.world().cooldown(17) > 6500.);
    s.reset();
    assert!(s.world().active().is_none());
    assert!(s.report().contacts.is_empty());
}

#[test]
fn s024_implosion_recoils_and_can_catch_the_bag_late_when_facing_left() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(24, v, dir, bag);
            tap(&mut s, "A");
            s.advance(1190.);
            let x = s.world().objects()[0].track.pose.x;
            let offset = if v == 1 { 105. } else { 31. };
            assert!(
                (x - 613. - f64::from(dir) * offset).abs() < 2.,
                "{v} {dir} {x}"
            );
            s.advance(2150.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            near(r.end[0].0, if v == 1 { 374. } else { 1217. });
            assert_eq!(
                r.actor[0],
                613. - f64::from(dir) * if v == 1 { 0. } else { 76. }
            );
            let expected: &[f64] = match (v, dir, bag) {
                (_, _, false) => &[],
                (0, 1, _) => &[522., 616., 715., 817., 915.],
                (0, _, _) => &[569., 615., 714., 814., 913.],
                (1, _, _) => &[561., 661., 761., 861., 961.],
                (2, 1, _) => &[522.],
                _ => &[564.],
            };
            check_times(r.contacts.iter().map(|v| v.0), expected);
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.removals.len(), 1);
        }
    }
}

#[test]
fn s025_flash_strike_separates_contact_blast_and_healing() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(25, v, dir, bag);
            tap(&mut s, "A");
            s.advance(2450.);
            let r = s.report();
            let times: Vec<_> = r.contacts.iter().map(|x| x.0).collect();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(
                r.objects.len(),
                if v == 2 { 3 } else { 12 },
                "{v}/{dir} {:?} {:?}",
                r.objects,
                times
            );
            assert_eq!(r.removals.len(), r.objects.len());
            let end = [1108., 957., 822.][v as usize];
            near(r.end[0].0, end);
            let dx = match (v, bag, dir) {
                (1, _, _) => 0.,
                (_, false, _) => 200.,
                (_, _, -1) => 27.,
                (2, _, _) => 32.,
                _ => 29.,
            };
            assert!(
                (r.actor[0] - 613. - dx * f64::from(dir)).abs() <= 5.,
                "{v}/{dir}/{bag} {:?} {:?}",
                r.actor,
                r.objects
            );
            let wanted: &[f64] = match (v, bag) {
                (_, false) => &[],
                (0, _) => &[168., 179., 326., 334., 517., 527., 828., 836.],
                (1, _) => &[289., 422., 581., 701.],
                _ => &[336., 345.],
            };
            check_times(times.into_iter(), wanted);
        }
    }
}
#[test]
fn s025_jump_skips_the_third_image_without_losing_the_second_blast() {
    for (v, end) in [(0, 907.), (1, 854.)] {
        let mut s = session(25, v, 1, true);
        s.input("right", true);
        tap(&mut s, "A");
        s.advance(280.);
        s.input("right", false);
        s.advance(130.);
        tap(&mut s, "jump");
        s.advance(1700.);
        let r = s.report();
        near(r.end[0].0, end);
        assert_eq!(r.objects.len(), 9, "{:?}", r.objects);
        assert_eq!(r.actor[0], if v == 1 { 613. } else { 647. });
        assert_eq!(r.contacts.len(), if v == 1 { 3 } else { 6 });
    }
    let mut s = session(25, 2, 1, true);
    s.input("right", true);
    tap(&mut s, "A");
    s.advance(280.);
    s.input("right", false);
    s.advance(800.);
    assert_eq!(s.report().actor[0], 662.);
}

#[test]
fn s026_brilliance_resumes_fall_and_landing_frames() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(26, 0, dir, bag);
        tap(&mut s, "A");
        let mut elapsed = 0.;
        for (at, frame) in [(745., 12), (1160., 12), (1230., 13), (1280., 14)] {
            s.advance(at - elapsed);
            elapsed = at;
            let t = s.world().active().unwrap();
            assert_eq!(t.frame, frame, "{at}");
            if at == 745. {
                assert!((t.pose.z - 199.).abs() < 4.);
            }
            if frame >= 13 {
                assert_eq!(t.pose.z, 0.);
            }
        }
        s.advance(1360.);
        let r = s.report();
        near(r.end[0].0, 1300.);
        assert_eq!(r.objects.len(), 1);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if bag { &[717.] } else { &[] },
        );
    }
}

#[test]
fn s030_khai_attaches_once_on_cast_and_clears_on_reset() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(30, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(125.);
        assert!(!s.world().has("khai"));
        s.advance(85.);
        assert!(s.world().has("khai"));
        s.advance(1900.);
        let r = s.report();
        check_times(r.buffs.iter().map(|v| v.0), &[195.]);
        check_times(r.end.iter().map(|v| v.0), &[196.]);
        assert_eq!(r.effects.len(), 3);
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.missing.is_empty());
        assert!(s.world().has("khai"));
        s.reset();
        assert!(!s.world().has("khai"));
    }
    let mut s = session(30, 0, 1, true);
    tap(&mut s, "A");
    s.advance(82.);
    assert!(s.input("shift", true));
    s.advance(400.);
    assert!(s.report().buffs.is_empty());
    assert_eq!(s.report().end[0].2, "interrupted");
}

#[test]
fn s036_sun_breath_attaches_once_on_cast_and_clears_on_reset() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(36, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(125.);
        assert!(!s.world().has("sunBreath"));
        s.advance(85.);
        assert!(s.world().has("sunBreath"));
        s.advance(1900.);
        let r = s.report();
        check_times(r.buffs.iter().map(|v| v.0), &[162.]);
        check_times(r.end.iter().map(|v| v.0), &[282.]);
        assert_eq!(r.effects.len(), 0);
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.missing.is_empty());
        assert!(s.world().has("sunBreath"));
        s.reset();
        assert!(!s.world().has("sunBreath"));
    }
    let mut s = session(36, 0, 1, true);
    tap(&mut s, "A");
    s.advance(82.);
    assert!(s.input("shift", true));
    s.advance(400.);
    assert!(s.report().buffs.is_empty());
    assert_eq!(s.report().end[0].2, "interrupted");
}

#[test]
fn s042_guard_remains_after_recovery_but_cannot_spawn_if_interrupted() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(42, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(175.);
        assert!(s.report().objects.is_empty());
        s.advance(2225.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 21044);
        near(r.objects[0].0, 207.);
        near(r.end[0].0, 326.);
        assert!(r.effects[0].1.ends_with("nenguardexloopfront_03.ani"));
        near(r.effects[0].0, 616.);
        assert!(r.removals.is_empty() && r.contacts.is_empty() && r.missing.is_empty());
        s.reset();
        tap(&mut s, "A");
        s.advance(150.);
        assert!(s.input("shift", true));
        s.advance(5500.);
        assert!(s.report().objects.is_empty());
    }
}

#[test]
fn s046_single_kick_advances_even_when_it_misses() {
    for (dir, bag, x, end) in [
        (1, true, 652., 332.),
        (-1, true, 574., 247.),
        (1, false, 652., 246.),
    ] {
        let mut s = session(46, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(78.);
        let hit = dir == 1 && bag;
        assert_eq!(s.report().actor[0] == x, !hit);
        s.advance(425.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[34.] } else { &[] },
        );
        near(r.end[0].0, end);
        assert_eq!(r.actor[0], x);
        assert!(r.objects.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s058_kick_uses_unpaused_time_and_keeps_airborne_height() {
    for (dir, bag, n, ms) in [
        (1, true, 3, 1206.),
        (-1, true, 1, 1031.),
        (1, false, 0, 946.),
    ] {
        for air in [false, true] {
            let mut s = session(58, 0, dir, bag);
            let start = if air {
                tap(&mut s, "jump");
                s.advance(220.);
                220.
            } else {
                0.
            };
            tap(&mut s, "A");
            s.advance(570.);
            let z = s.world().actor().pose.z;
            assert!((z - if air { 77. } else { 30. }).abs() <= 3., "{z}");
            assert_eq!(s.world().effects().len(), 2);
            s.advance(840.);
            let r = s.report();
            check_times(
                r.contacts.iter().map(|v| v.0 - start),
                &[7., 244., 477.][..n],
            );
            near(
                r.end.last().unwrap().0 - start,
                ms + if air { 114. } else { 0. },
            );
            assert!((r.actor[0] - (613. + 322. * f64::from(dir))).abs() <= 2.);
            assert_eq!(r.actor[2], 0.);
            assert!(r.missing.is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn s058_cancel_during_hit_stop_drops_wind_and_releases_movement() {
    for (at, key, release, x, y, ms, n) in [
        (275., "right", 45., 699., 255., 629., 2),
        (520., "down", 510., 779., 288., 868., 3),
    ] {
        let mut s = session(58, 0, 1, true);
        s.input(key, true);
        tap(&mut s, "A");
        s.advance(release);
        s.input(key, false);
        s.advance(at - release);
        assert!(s.world().active().unwrap().freeze > 0.);
        tap(&mut s, "jump");
        assert!(s.world().effects().is_empty());
        s.advance(14.);
        assert!(s.world().effects().is_empty());
        s.advance(1100.);
        let r = s.report();
        assert_eq!(r.contacts.len(), n);
        assert!(
            (r.actor[0] - x).abs() <= 4. && (r.actor[1] - y).abs() <= 2.,
            "{:?}",
            r.actor
        );
        near(r.end[0].0, ms);
    }
}

#[test]
fn s058_steering_stops_during_contact_and_on_key_release() {
    let mut s = session(58, 0, 1, true);
    s.input("up", true);
    tap(&mut s, "A");
    s.advance(255.);
    s.input("up", false);
    let y = s.report().actor[1];
    assert!((y - 238.).abs() < 2., "{y}");
    s.advance(1150.);
    let r = s.report();
    assert_eq!(r.actor[1], y);
    check_times(r.contacts.iter().map(|v| v.0), &[8., 244., 477.]);
    near(r.end[0].0, 1205.);
}

#[test]
fn s067_six_blooms_stay_planted_through_the_long_sample() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(67, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(12420.);
        let r = s.report();
        check_times(
            r.objects.iter().map(|v| v.0),
            &[6., 42., 79., 117., 159., 196.],
        );
        assert!(r.removals.is_empty() && r.contacts.is_empty() && r.missing.is_empty());
        assert_eq!(s.world().objects().len(), 6);
        for (o, (dx, y)) in s.world().objects().iter().zip([
            (129., 233.),
            (0., 211.),
            (-129., 233.),
            (-129., 276.),
            (0., 298.),
            (129., 276.),
        ]) {
            let p = o.track.pose;
            assert_eq!((p.x, p.y, p.z), (613. + f64::from(dir) * dx, y, 0.));
        }
        assert_eq!(
            s.world()
                .effects()
                .iter()
                .filter(|fx| fx.track.motion.clock.path.contains("nenflower3loop_"))
                .count(),
            12
        );
        s.advance(250.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

fn tiger_session(dir: i32, bag: bool) -> Session {
    let mut s = session(79, 0, dir, bag);
    assert!(!s.input("X", true));
    s.input("X", false);
    tap(&mut s, "A");
    s.advance(352.);
    assert!(!s.world().has("whiteTiger"));
    s.advance(898.);
    assert!(s.world().has("whiteTiger"));
    near(s.report().buffs[0].0, 394.);
    s
}
#[test]
fn s079_tiger_x_only_chains_during_recovery() {
    let mut s = tiger_session(1, true);
    for dt in [250., 220., 580.] {
        tap(&mut s, "X");
        s.advance(dt);
    }
    let r = s.report();
    check_times(r.contacts.iter().map(|v| v.0), &[1293., 1531., 1760.]);
    check_times(
        r.effects.iter().skip(1).map(|v| v.0),
        &[1292., 1530., 1759.],
    );
    near(r.end.last().unwrap().0, 1959.);
    assert!(r.missing.is_empty() && r.hits.is_empty());
    assert_eq!(r.costs.len(), 1);
    for (dir, bag) in [(-1, true), (1, false)] {
        let mut s = tiger_session(dir, bag);
        tap(&mut s, "X");
        s.advance(800.);
        let r = s.report();
        assert!(r.contacts.is_empty());
        assert_eq!(r.effects.len(), 2);
        assert_eq!(r.motions.len(), 2);
    }
}
#[test]
fn s079_air_attack_pauses_the_jump_then_lands() {
    let mut s = tiger_session(1, true);
    tap(&mut s, "jump");
    s.advance(230.);
    tap(&mut s, "X");
    s.advance(437.);
    assert!(
        (s.report().actor[2] - 164.).abs() < 4.,
        "{:?}",
        s.report().actor
    );
    s.advance(840.);
    let r = s.report();
    check_times(r.contacts.iter().map(|v| v.0), &[1514.]);
    near(r.end.last().unwrap().0, 2430.);
    assert_eq!(r.actor[2], 0.);
    assert!(r.missing.is_empty());
}
#[test]
fn s079_running_x_uses_the_dash_body() {
    let mut s = tiger_session(1, true);
    s.input("right", true);
    s.advance(45.);
    s.input("right", false);
    s.advance(45.);
    s.input("right", true);
    s.advance(150.);
    assert!((s.report().actor[0] - 696.).abs() <= 3.);
    tap(&mut s, "X");
    s.advance(330.);
    s.input("right", false);
    s.advance(500.);
    let r = s.report();
    check_times(r.contacts.iter().map(|v| v.0), &[1535.]);
    near(r.end.last().unwrap().0, 1823.);
    assert!((r.actor[0] - 825.).abs() <= 5., "{:?}", r.actor);
    assert!(r.missing.is_empty());
}

#[test]
fn s079_interruption_before_attachment_does_not_replace_x() {
    let mut s = session(79, 0, 1, true);
    tap(&mut s, "A");
    s.advance(178.);
    tap(&mut s, "shift");
    s.advance(350.);
    assert!(!s.world().has("whiteTiger"));
    assert!(!s.input("X", true));
    let mut s = tiger_session(1, true);
    s.reset();
    assert!(!s.world().has("whiteTiger"));
    assert!(!s.input("X", true));
}

#[test]
fn s084_requires_running_x_and_one_follow_up_during_recovery() {
    let mut s = session(84, 0, 1, true);
    assert!(!s.input("A", true));
    assert!(s.report().costs.is_empty());
    for (dir, bag, button, x, end) in [
        (1, true, "X", 959., 612.),
        (1, true, "A", 959., 612.),
        (-1, true, "X", 264., 614.),
        (1, false, "A", 962., 650.),
    ] {
        let mut s = session(84, 0, dir, bag);
        let key = if dir == 1 { "right" } else { "left" };
        s.input(key, true);
        s.advance(45.);
        s.input(key, false);
        s.advance(45.);
        s.input(key, true);
        s.advance(115.);
        tap(&mut s, "X");
        s.advance(90.);
        assert!(!s.input("A", true));
        s.input("A", false);
        assert!(s.report().costs.is_empty());
        s.advance(165.);
        tap(&mut s, button);
        s.advance(130.);
        s.input(key, false);
        s.advance(1000.);
        let r = s.report();
        assert_eq!(r.begin.len(), 2);
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.end[0].2, "chain");
        near(r.end[1].0, end);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if dir == 1 && bag { &[252.] } else { &[] },
        );
        assert!((r.actor[0] - x).abs() <= 5., "{:?}", r.actor);
        assert!(!s.world().has("whiteTiger"));
    }
}

#[test]
fn s086_impact_stops_on_contact_while_the_caster_finishes_normally() {
    for (dir, bag, x, end) in [
        (1, true, 763., 768.),
        (-1, true, 463., 714.),
        (1, false, 763., 717.),
    ] {
        let mut s = session(86, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(340.);
        let wave = &s.world().objects()[0].track;
        let hit = dir == 1 && bag;
        assert_eq!(wave.frame, if hit { 0 } else { 1 });
        assert!((wave.pose.x - (x + 55. * f64::from(dir))).abs() <= 2.);
        s.advance(550.);
        let r = s.report();
        near(r.end[0].0, 496.);
        near(r.removals[0].0, end);
        assert_eq!(r.objects[0].1, 109115275);
        assert_eq!(r.actor[0], x);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[261.] } else { &[] },
        );
    }
}

#[test]
fn s090_dragon_bodies_have_separate_windups_sizes_and_pulses() {
    for v in 0..=2 {
        let fast = v == 1;
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(90, v, dir, bag);
            tap(&mut s, "A");
            s.advance(400.);
            let dragon = &s.world().objects()[0].track;
            assert_eq!(dragon.scale, if fast { 1.3 } else { 1. });
            assert_eq!(dragon.pose.x, 613. + 65. * f64::from(dir));
            assert!(dragon.pose.z.abs() <= 6., "{:?}", dragon.pose);
            s.advance(2300.);
            let r = s.report();
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, if fast { 109121727 } else { 109121726 });
            near(r.objects[0].0, if fast { 86. } else { 325. });
            near(r.removals[0].0, if fast { 2206. } else { 2380. });
            near(r.end[0].0, if fast { 366. } else { 605. });
            assert_eq!(r.motions.len(), if fast { 1 } else { 2 });
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(r.effects.len(), 2);
            let times = if !bag {
                &[][..]
            } else if fast {
                &[
                    90., 156., 219., 286., 352., 421., 487., 553., 615., 681., 747.,
                ][..]
            } else {
                &[
                    327., 411., 499., 587., 678., 766., 852., 941., 1027., 1116., 1209.,
                ][..]
            };
            check_times(r.contacts.iter().map(|v| v.0), times);
        }
        let mut s = session(90, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(3100.);
        let r = s.report();
        assert_eq!(r.end[0].2, "chain");
        near(r.end[1].0, if fast { 491. } else { 730. });
        assert_eq!(r.contacts.len(), 12);
        assert_eq!(r.costs.len(), 1);
    }
}

#[test]
fn s100_wide_wave_and_short_cast_are_independent() {
    for v in 0..=2 {
        let start = if v == 2 { 220. } else { 273. };
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(100, v, dir, bag);
            tap(&mut s, "A");
            s.advance(120.);
            assert_eq!(s.world().effects().len(), usize::from(v == 1));
            s.advance(210.);
            let wave = &s.world().objects()[0].track;
            assert!((wave.scale - if v == 1 { 2.76 } else { 2.3 }).abs() < 0.001);
            near(wave.start, start + 5.);
            s.advance(1250.);
            let r = s.report();
            near(r.end[0].0, start + 200.);
            assert_eq!(r.effects.len(), if v == 1 { 4 } else { 3 });
            check_times(
                r.contacts.iter().map(|v| v.0 - start),
                if bag {
                    &[11., 106., 206., 306., 406.]
                } else {
                    &[]
                },
            );
            near(r.removals[0].0, start + 928.);
            assert!(r.missing.is_empty());
        }
        let mut scene = Scenario::new(SkillKey::new(1, 1, 100), v).unwrap();
        scene.inputs.clear();
        // Near edge at 1147 lies beyond 613+483 and within 613+579.6.
        scene.options["targets"] = json!([{"x":1200,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(1300.);
        assert_eq!(s.report().contacts.len(), if v == 1 { 5 } else { 0 });
    }
}

#[test]
fn s109_bead_stops_on_overlap_and_opens_at_range_on_a_miss() {
    for (dir, bag, x, remove) in [
        (1, true, 700., 2141.),
        (-1, true, 378., 2188.),
        (1, false, 846., 2188.),
    ] {
        let mut s = session(109, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(320.);
        let bead = &s.world().objects()[0].track;
        assert!((bead.pose.x - x).abs() <= 5., "{:?}", bead.pose);
        assert!(bead.hidden);
        s.advance(2020.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.effects.len(), 4);
        near(r.end[0].0, 303.);
        near(r.removals[0].0, remove);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if dir == 1 && bag {
                &[
                    132., 272., 408., 545., 682., 820., 957., 1095., 1232., 1370., 1379.,
                ]
            } else {
                &[]
            },
        );
        assert!(s.world().effects().is_empty() && r.missing.is_empty());
    }
    let mut scene = Scenario::new(SkillKey::new(1, 1, 109), 0).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = json!([{"x":865,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    tap(&mut s, "A");
    s.advance(430.);
    let bead = &s.world().objects()[0].track;
    assert!((785. ..805.).contains(&bead.pose.x), "{:?}", bead.pose);
    assert!(s.report().contacts[0].0 > 210.);
}

#[test]
fn s110_palms_follow_the_volley_count_and_only_floor_blasts_strike() {
    for (v, end, dx, count) in [
        (0, 1068., 220., 32),
        (1, 637., 220., 2),
        (2, 1074., 209., 59),
    ] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(110, v, dir, bag);
            tap(&mut s, "A");
            s.advance(2500.);
            let r = s.report();
            near(r.end[0].0, end);
            assert!((r.actor[0] - 613. - f64::from(dir) * dx).abs() <= 1.);
            assert_eq!(r.objects.len(), count, "{v}");
            assert_eq!(r.removals.len(), count);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            let expected: &[f64] = match v {
                0 => &[238., 339., 435., 591., 718., 862.],
                1 => &[422.],
                _ => &[
                    246., 344., 376., 445., 478., 575., 602., 733., 747., 869., 880., 946.,
                ],
            };
            check_times(
                r.contacts.iter().map(|v| v.0),
                if bag { expected } else { &[] },
            );
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn s110_airborne_cast_starts_at_jump_height_without_relaunch() {
    for (v, end, dx, hits) in [
        (0, 1480., 220., 6),
        (1, 1052., 220., 1),
        (2, 1493., 209., 12),
    ] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(110, v, dir, bag);
            tap(&mut s, "jump");
            s.advance(430.);
            let z = s.world().actor().pose.z;
            tap(&mut s, "A");
            s.advance(92.);
            assert_eq!(s.world().actor().pose.z, z);
            if v == 2 {
                let clone = &s.world().objects()[0].track;
                assert_eq!(clone.object, Some(109129314));
                assert_eq!(clone.pose.z, z);
                assert_eq!(clone.pose.dir, -dir);
            }
            s.advance(2850.);
            let r = s.report();
            assert_eq!(r.motions.len(), 4);
            assert!(
                r.motions[1]
                    .1
                    .ends_with("lightdragonthirteennenhit_body.ani")
            );
            assert_eq!(r.contacts.len(), if bag { hits } else { 0 });
            near(r.end.last().unwrap().0, end);
            assert!((r.actor[0] - 613. - f64::from(dir) * dx).abs() <= 1.);
            assert_eq!(r.actor[2], 0.);
            assert!(
                r.missing.is_empty() && s.world().effects().is_empty(),
                "{:?}",
                r.missing
            );
        }
    }
}

#[test]
fn s120_rush_returns_to_the_wind_position_on_hit_or_miss() {
    for (dir, bag, x, ms) in [
        (1, true, 713., 2222.),
        (-1, true, 669., 2234.),
        (1, false, 868., 2209.),
    ] {
        let mut s = session(120, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(208.);
        let wind = s
            .world()
            .effects()
            .iter()
            .find(|o| {
                o.track
                    .motion
                    .clock
                    .path
                    .ends_with("skythunderstepstartwind_00.ani")
            })
            .unwrap();
        assert!(
            (wind.track.pose.x - x).abs() <= 1.,
            "{} vs {}",
            wind.track.pose.x,
            x
        );
        assert!((s.world().actor().pose.x - x).abs() > 150.);
        s.advance(258.);
        assert_eq!(s.world().actor().pose.x, x);
        assert_eq!(s.world().objects()[0].track.pose.x, x);
        s.advance(3000.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if bag { 12 } else { 0 });
        assert_eq!(r.actor[0], x);
        near(r.end[0].0, ms);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s121_awakening_keeps_the_last_object_after_recovery_with_or_without_s026() {
    for (dir, bag, lead) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(if lead { 26 } else { 121 }, 0, dir, bag);
        let start = if lead {
            tap(&mut s, "A");
            s.advance(9210.);
            assert!(s.press_skill(SkillKey::new(1, 1, 121), 0));
            s.input("A", false);
            9210.
        } else {
            tap(&mut s, "A");
            0.
        };
        s.advance(6190.);
        near(s.report().end.last().unwrap().0 - start, 6145.);
        assert_eq!(s.world().objects().len(), 1);
        assert_eq!(s.world().objects()[0].track.object, Some(109069257));
        s.advance(700.);
        let r = s.report();
        let local = |t: f64| (t >= start).then_some(t - start);
        check_times(
            r.contacts.iter().filter_map(|v| local(v.0)),
            if bag {
                &[
                    505., 606., 705., 802., 901., 1060., 1156., 1255., 1355., 1456., 4782., 5439.,
                    6105.,
                ]
            } else {
                &[]
            },
        );
        check_times(
            r.removals.iter().filter_map(|v| local(v.0)),
            &[1006., 1559., 5780., 5939., 6605.],
        );
        assert!(s.world().objects().is_empty());
        // Keep the unresolved second line visible until a sound route exists.
        assert!(
            r.missing
                .iter()
                .all(|(_, kind, key)| kind == "voice" && key == "R_FT_DOUBLE_LIGHTNING_DRAGON_02"),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn s128_dash_probe_does_not_strike_and_only_the_blast_has_damage_geometry() {
    for (dir, bag, end, removed) in [
        (1, true, 372., 1358.),
        (-1, true, 360., 1334.),
        (1, false, 359., 1334.),
    ] {
        let mut s = session(128, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(110.);
        let hit = bag && dir == 1;
        assert_eq!(s.world().active().unwrap().freeze > 0., hit);
        assert!(s.report().contacts.is_empty());
        s.advance(1500.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[181.] } else { &[] },
        );
        near(r.end[0].0, end);
        assert_eq!(r.actor[0], 613. + f64::from(dir) * 149.);
        near(r.removals[0].0, removed);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s129_two_waves_keep_their_own_contact_windows_after_recovery() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(129, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(826.);
        let r = s.report();
        near(r.end[0].0, 800.);
        assert_eq!(s.world().objects().len(), 2);
        assert_eq!(
            r.objects.iter().map(|v| v.1).collect::<Vec<_>>(),
            [109081575, 109081574]
        );
        check_times(r.objects.iter().map(|v| v.0), &[121., 421.]);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if dir == 1 && bag {
                &[126., 205., 285., 426., 514., 606., 693.]
            } else {
                &[]
            },
        );
        s.advance(700.);
        let r = s.report();
        check_times(
            r.removals.iter().map(|v| v.0),
            if dir > 0 && bag {
                &[892., 1139.]
            } else {
                &[878., 1128.]
            },
        );
        assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
        assert!(r.missing.is_empty());
    }
}
