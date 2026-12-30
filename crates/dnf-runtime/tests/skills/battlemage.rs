//! Stationary target and empty-room regressions for Battle Mage.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, v: u32, dir: i32, x: Option<i32>) -> Session {
    let mut scene = Scenario::new(SkillKey::new(3, 3, id), v).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = match x {
        Some(x) => json!([{"x":x,"y":255,"mode":"lock"}]),
        None => json!([]),
    };
    Session::new(crate::media(), scene).unwrap()
}
fn near(at: f64, expected: f64) {
    assert!((at - expected).abs() < 19.5, "{at} vs {expected}");
}
fn check_times(actual: impl Iterator<Item = f64>, expected: &[f64]) {
    let times: Vec<_> = actual.collect();
    assert_eq!(times.len(), expected.len(), "{times:?} vs {expected:?}");
    for (at, &expected) in times.into_iter().zip(expected) {
        near(at, expected);
    }
}

#[test]
fn bm010_press_fuses_on_the_sixth_frame_and_slams_in_both_directions() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(10, v, dir, bag.then_some(713));
            s.play_to(433.);
            assert_eq!(s.world().active().unwrap().frame, 6);
            s.play_to(740.);
            let floor = &s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(23030))
                .unwrap()
                .track;
            near(floor.start, if v == 1 { 594. } else { 694. });
            assert_eq!(floor.pose.x, 613. + 77. * f64::from(dir));
            assert_eq!(floor.pose.y, 256.);
            assert_eq!(floor.pose.z, 0.);
            assert_eq!(floor.scale, if v == 2 { 1.92 } else { 1.54 });
            s.play_to(4120.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            near(r.end[0].0, if v == 1 { 985. } else { 1084. });
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 109128847).count(),
                usize::from(v == 2)
            );
            let times: &[f64] = match (v, bag) {
                (_, false) => &[],
                (1, _) => &[597.],
                (2, _) => &[
                    698., 1714., 1919., 2122., 2322., 2521., 2724., 2922., 3123., 3328., 3527.,
                ],
                _ => &[698.],
            };
            check_times(r.contacts.iter().map(|o| o.0), times);
            let born = r.objects.iter().filter(|o| o.1 == 25223).count();
            assert_eq!(
                s.world()
                    .objects()
                    .iter()
                    .filter(|o| o.track.object == Some(25223))
                    .count(),
                born,
                "{:?}",
                r.removals
            );
            assert_eq!(
                born,
                if !bag {
                    // The only orb in the empty trial comes from the
                    // room clock, well after the initial slam.
                    check_times(
                        r.objects.iter().filter(|o| o.1 == 25223).map(|o| o.0),
                        &[3125.],
                    );
                    1
                } else if v == 2 {
                    9
                } else if dir < 0 {
                    2
                } else {
                    1
                }
            );
        }
    }
}

#[test]
fn bm010_a_second_press_spends_only_the_selected_number_of_chasers() {
    let key = SkillKey::new(3, 3, 10);
    for v in 0..=2 {
        let mut s = session(10, 2, 1, Some(713));
        s.play_to(4120.);
        let count = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(25223))
                .count()
        };
        assert_eq!(count(&s), 9);
        s.refresh_cooldowns();
        assert!(s.press_skill(key, v));
        s.input("A", false);
        s.advance(150.);
        assert_eq!(count(&s), if v == 2 { 8 } else { 0 });
        s.advance(150.);
        // Natural generation at 4325 ms refills the first free slot.
        assert_eq!(count(&s), if v == 2 { 9 } else { 1 });
        s.advance(1600.);
        assert_eq!(count(&s), if v == 2 { 9 } else { 2 });
    }
}

#[test]
fn bm010_the_observed_expansion_and_storm_are_different_areas() {
    for v in 0..=2 {
        let mut s = session(10, v, 1, Some(1180));
        s.play_to(3650.);
        let r = s.report();
        assert_eq!(
            r.contacts.len(),
            usize::from(v == 2),
            "{v} {:?}",
            r.contacts
        );
    }
}

#[test]
fn bm013_full_swing_keeps_one_contact_per_target_and_only_freezes_on_a_body_hit() {
    for (dir, x, contact) in [
        (1, Some(713), Some(135.)),
        (-1, Some(713), Some(135.)),
        (1, None, None),
        (1, Some(1030), Some(245.)),
        (1, Some(1190), None),
    ] {
        let mut s = session(13, 0, dir, x);
        s.play_to(950.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(
            r.contacts.len(),
            usize::from(contact.is_some()),
            "{dir} {x:?} {:?}",
            r.contacts
        );
        if let Some(t) = contact {
            near(r.contacts[0].0, t);
        }
        near(r.end[0].0, if x == Some(713) { 333. } else { 267. });
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            r.contacts.len()
        );
        near(r.objects.iter().find(|o| o.1 == 109072417).unwrap().0, 134.);
        near(
            r.removals.iter().find(|o| o.1 == 109072417).unwrap().0,
            689.,
        );
        assert!(!s.press_skill(SkillKey::new(3, 3, 13), 0));
    }
}

#[test]
fn bm014_palm_freezes_motion_only_on_contact_and_generates_one_chaser() {
    for (dir, bag, held) in [
        (1, true, false),
        (1, true, true),
        (1, false, false),
        (-1, true, false),
    ] {
        let mut scene = Scenario::new(SkillKey::new(3, 3, 14), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        if held {
            scene.inputs[1].time = 720.;
        }
        let mut s = Session::new(crate::media(), scene).unwrap();
        let hit = dir == 1 && bag;
        s.play_to(113.);
        let dx = (s.world().actor().pose.x - 613.) * f64::from(dir);
        near(dx, if hit { 24. } else { 120. });
        s.play_to(790.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, if hit { 393. } else { 192. });
        assert!(
            (r.actor[0] - 613. - f64::from(dir) * 252.).abs() < 6.,
            "{:?}",
            r.actor
        );
        assert_eq!(r.contacts.len(), usize::from(hit));
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            usize::from(hit)
        );
        if hit {
            near(r.contacts[0].0, 61.);
        }
    }
}

#[test]
fn bm065_fixed_bag_keeps_only_the_poke_and_triggers_the_relay_before_the_chaser() {
    for (dir, x, hit) in [
        (1, Some(713), true),
        (-1, Some(713), false),
        (1, None, false),
        (1, Some(920), false),
    ] {
        let mut s = session(65, 0, dir, x);
        s.play_to(88.);
        if hit {
            assert_eq!(s.world().active().unwrap().frame, 4);
        }
        s.play_to(470.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.actor[0], 613.);
        near(r.end[0].0, if hit { 274. } else { 209. });
        assert_eq!(r.contacts.len(), usize::from(hit));
        if hit {
            near(r.contacts[0].0, 59.);
            assert!(r.contacts[0].0 >= r.objects[0].0);
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [30582, 25223]
            );
            near(r.objects[0].0, 55.);
            near(r.objects[1].0, 62.);
        } else {
            assert!(r.objects.is_empty());
        }
    }
}

#[test]
fn bm066_pokes_sweeps_and_chasers_follow_each_option_and_the_rear_edge() {
    for v in 0..=2 {
        for (dir, x) in [(1, Some(713)), (-1, Some(713)), (-1, Some(720)), (1, None)] {
            let mut s = session(66, v, dir, x);
            s.play_to(3000.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{v} {:?}", r.missing);
            let poke = x.is_some() && (dir == 1 || v == 1 || (v == 2 && x == Some(713)));
            let mut times = Vec::new();
            if poke {
                if v == 1 {
                    times.extend([192., 334.]);
                } else {
                    times.extend((0..20).map(|i| 154. + f64::from(i) * 112.));
                }
            }
            if v != 2 && x.is_some() {
                times.push(if v == 0 { 2570. } else { 622. });
            }
            check_times(r.contacts.iter().map(|e| e.0), &times);
            let expected = (times.len() + if v == 2 { 9 } else { 0 }).min(19);
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 25223).count(),
                expected,
                "{v} {x:?} {dir}"
            );
            assert_eq!(
                s.world()
                    .objects()
                    .iter()
                    .filter(|o| o.track.object == Some(25223))
                    .count(),
                expected
            );
            near(
                r.end[0].0,
                match v {
                    2 => 2392.,
                    1 => {
                        if x.is_some() {
                            822.
                        } else {
                            802.
                        }
                    }
                    _ => {
                        if x.is_some() {
                            2760.
                        } else {
                            2740.
                        }
                    }
                },
            );
            assert_eq!(r.actor[0], 613.);
        }
    }
}

#[test]
fn bm066_jump_and_second_press_only_interrupt_the_observed_loops() {
    for (v, key, at, count, end) in [
        (0, "jump", 275., 2, 276.),
        (1, "jump", 275., 3, 820.),
        (2, "jump", 275., 2, 279.),
        (0, "A", 425., 4, 809.),
        (1, "A", 425., 3, 820.),
        (2, "A", 425., 20, 2392.),
    ] {
        let mut s = session(66, v, 1, Some(713));
        s.play_to(at);
        s.input(key, true);
        s.advance(50.);
        s.input(key, false);
        s.advance(2500.);
        let r = s.report();
        assert_eq!(r.contacts.len(), count, "{v} {key} {:?}", r.contacts);
        near(r.end[0].0, end);
        if key == "A" && v == 0 {
            near(r.contacts[3].0, 610.);
        }
    }
}

#[test]
fn bm066_stock_recharges_one_at_a_time_without_replacing_a_full_row() {
    let mut s = session(66, 2, 1, Some(713));
    s.play_to(3612.);
    let key = SkillKey::new(3, 3, 66);
    assert!(!s.press_skill(key, 0));
    assert!(s.press_skill(key, 2));
    s.input("A", false);
    s.advance(2800.);
    assert_eq!(s.report().contacts.len(), 40);
    assert_eq!(
        s.report().objects.iter().filter(|o| o.1 == 25223).count(),
        19
    );
    assert!(!s.press_skill(key, 2));
    s.advance(3700.);
    assert!(s.press_skill(key, 2));
}

#[test]
fn bm066_interrupts_the_first_swing_after_hit_stop_but_still_pays_once() {
    for v in 0..=2 {
        let mut s = session(66, v, 1, Some(713));
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(122.);
        assert_eq!(s.world().active().unwrap().stage.name, "battleMageBasic");
        assert!(
            s.press_skill(SkillKey::new(3, 3, 66), v),
            "{v} {:?} {:?}",
            s.report().refused,
            s.report().contacts
        );
        s.input("A", false);
        s.advance(3000.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.contacts.len(), [22, 4, 21][v as usize]);
        near(r.contacts[0].0, 50.);
        near(r.contacts[1].0, if v == 1 { 314. } else { 280. });
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            if v == 1 { 4 } else { 19 }
        );
    }
}

#[test]
fn bm066_cannot_skip_the_first_swing_before_contact_or_during_hit_stop() {
    for (at, x) in [(25., Some(713)), (74., Some(713)), (122., None)] {
        let mut s = session(66, 0, 1, x);
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(at);
        assert!(!s.press_skill(SkillKey::new(3, 3, 66), 0));
        assert_eq!(s.world().active().unwrap().stage.name, "battleMageBasic");
        assert!(s.report().costs.is_empty());
    }
}

#[test]
fn bm068_returns_from_the_wall_to_the_actual_start_and_never_damages_a_prop() {
    for v in [0, 2] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(68, v, dir, bag.then_some(713));
            s.play_to(67.);
            let explosions = s
                .world()
                .effects()
                .iter()
                .filter(|f| {
                    f.track
                        .stage
                        .motion
                        .contains("/strengthhandstrike/explosion")
                })
                .collect::<Vec<_>>();
            assert_eq!(explosions.len(), if bag && v == 2 { 3 } else { 0 });
            for fx in explosions {
                near(fx.track.pose.x, if dir < 0 { 677. } else { 713. });
                assert_eq!(fx.track.pose.z, 60.);
            }
            let back = match (v, bag, dir) {
                (0, true, 1) => 322.,
                (0, true, _) => 393.,
                (0, false, _) => 209.,
                (2, true, _) => 313.,
                _ => 263.,
            };
            s.play_to(back - 10.);
            let p = s.world().actor().pose;
            let edge = if dir < 0 {
                196.
            } else if v == 2 {
                1371.
            } else {
                1207.
            };
            assert!((p.x - edge).abs() < 56., "{v} {dir} {bag} {p:?}");
            s.play_to(back + 70.);
            let p = s.world().actor().pose;
            assert!(s.world().active().unwrap().stage.invincible);
            assert!((p.z - 35.).abs() < 4., "{v} {dir} {bag} {p:?}");
            assert!((p.x - (edge + 613.) / 2.).abs() < 70., "{p:?}");
            s.play_to(990.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            near(r.end[0].0, back + 142.);
            assert_eq!(&r.actor[..3], &[613., 255., 0.]);
            assert_eq!(r.contacts.len(), usize::from(bag));
            if bag {
                near(r.contacts[0].0, 33.);
            }
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 25223).count(),
                1 + usize::from(bag),
                "{v} {dir} {bag} {:?}",
                r.objects
            );
        }
    }
}
#[test]
fn bm068_projectile_outlives_the_caster_and_only_holds_real_targets() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(68, 1, dir, bag.then_some(713));
        s.play_to(451.);
        let bolt = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109049803))
            .unwrap()
            .track;
        near((bolt.pose.x - 613.) * f64::from(dir), 826.);
        assert_eq!(bolt.pose.z, 61.);
        assert_eq!(s.world().actor().pose.x, 613.);
        if bag {
            near(s.world().targets()[0].statuses["overpower"], 2535.);
        }
        s.play_to(2650.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 310.);
        assert_eq!(r.contacts.len(), usize::from(bag));
        if bag {
            near(r.contacts[0].0, 35.);
            assert!(!s.world().targets()[0].statuses.contains_key("overpower"));
        }
        near(
            r.removals.iter().find(|o| o.1 == 109049803).unwrap().0,
            834.,
        );
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            1 + usize::from(bag)
        );
    }
}
#[test]
fn bm068_only_vp2_spends_the_previous_two_chasers_from_the_basic_combo() {
    for v in 1..=2 {
        let mut s = session(68, v, 1, Some(713));
        for delay in [150., 150., 280.] {
            s.input("X", true);
            s.input("X", false);
            s.advance(delay);
        }
        check_times(s.report().contacts.iter().map(|h| h.0), &[50., 375.]);
        let ids = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(25223))
                .map(|o| o.track.origin.entity)
                .collect::<Vec<_>>()
        };
        let old = ids(&s);
        assert_eq!(old.len(), 2);
        assert!(
            s.press_skill(SkillKey::new(3, 3, 68), v),
            "{:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 3);
        near(r.contacts[2].0, 614.);
        let live = ids(&s);
        assert_eq!(live.len(), if v == 1 { 4 } else { 2 });
        for i in old {
            assert_eq!(live.contains(&i), v == 1);
        }
        let times = r.objects.iter().filter(|o| o.1 == 25223).map(|o| o.0);
        check_times(times, &[54., 378., 617., if v == 1 { 896. } else { 749. }]);
        assert_eq!(r.actor[0], 613.);
    }
}

#[test]
fn bm112_the_ground_wave_has_its_own_scale_centre_and_hit_stop() {
    for v in 0..=2 {
        for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1360))] {
            let mut s = session(112, v, dir, x);
            s.play_to(320.);
            let p = s.world().actor().pose;
            assert!((p.z - if v == 2 { 0. } else { 97. }).abs() < 5., "{p:?}");
            s.play_to(470.);
            let wave = &s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(109118954))
                .unwrap()
                .track;
            assert_eq!(wave.scale, if v == 1 { 1.56 } else { 1.2 });
            near(
                wave.pose.x,
                613. + f64::from(dir) * if v == 2 { 260. } else { 178. },
            );
            assert_eq!(wave.pose.y, 256.);
            let hit = x == Some(713) || x == Some(1360) && v == 1;
            s.play_to(2500.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{v} {:?}", r.missing);
            assert_eq!(r.contacts.len(), usize::from(hit), "{v} {dir} {x:?}");
            if hit {
                near(r.contacts[0].0, if v == 2 { 332. } else { 382. });
            }
            let prop = dir < 0;
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 25223).count(),
                usize::from(hit) + usize::from(prop)
            );
            near(r.end[0].0, if v == 2 { 568. } else { 619. });
            near(
                r.removals.iter().find(|o| o.1 == 109118954).unwrap().0,
                if v == 2 { 2250. } else { 2298. } + if hit || prop { 50. } else { 0. },
            );
        }
    }
}

#[test]
fn bm112_forward_and_diagonal_are_sampled_on_takeoff() {
    for (v, key, x, y) in [
        (0, "right", 808., 255.),
        (1, "right", 1005., 255.),
        (0, "up", 631., 255.),
        (1, "up", 631., 190.),
        (1, "down", 631., 320.),
        (2, "right", 613., 255.),
        (2, "up", 613., 255.),
    ] {
        let mut s = session(112, v, 1, Some(713));
        s.input(key, true);
        assert!(s.input("A", true));
        s.advance(45.);
        s.input("A", false);
        s.input(key, false);
        s.advance(800.);
        let r = s.report();
        assert!(
            (r.actor[0] - x).abs() < 4. && (r.actor[1] - y).abs() < 4.,
            "{v} {key} {:?}",
            r.actor
        );
        assert_eq!(r.contacts.len(), 1);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            if x > 700. { 2 } else { 1 }
        );
    }
}

#[test]
fn bm112_two_charges_and_a_single_paid_cancel_from_basic() {
    let key = SkillKey::new(3, 3, 112);
    for v in 0..=2 {
        let mut s = session(112, v, 1, Some(713));
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(122.);
        assert!(s.press_skill(key, v));
        s.input("A", false);
        s.advance(2614.);
        assert_eq!(s.report().costs.len(), 1);
        check_times(
            s.report().contacts.iter().map(|o| o.0),
            &[50., if v == 2 { 459. } else { 506. }],
        );
        assert_eq!(s.press_skill(key, v), v == 1);
        s.input("A", false);
        s.advance(2600.);
        assert!(!s.press_skill(key, v));
    }
}

#[test]
fn bm112_left_step_clips_the_prop_but_just_misses_the_bag() {
    for (x, hit) in [(594, false), (601, true)] {
        let mut scene = session(112, 0, -1, Some(713)).scene().clone();
        scene.options["x"] = x.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.input("left", true);
        s.input("A", true);
        s.advance(45.);
        s.input("A", false);
        s.input("left", false);
        s.advance(800.);
        let r = s.report();
        assert_eq!(r.actor[0], f64::from(x) - 195.);
        assert_eq!(r.contacts.len(), usize::from(hit));
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            1 + usize::from(hit)
        );
    }
}

#[test]
fn bm117_push_does_not_hit_and_only_the_enlarged_swing_reaches_the_edge() {
    for v in 0..2 {
        for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1010))] {
            let mut s = session(117, v, dir, x);
            s.play_to(130.);
            assert!(s.report().contacts.is_empty());
            s.play_to(760.);
            let hit = x == Some(713) || v == 1 && x == Some(1010);
            let r = s.report();
            check_twinkle_voice(&r.missing);
            assert_eq!(
                r.contacts.len(),
                usize::from(hit),
                "{v} {dir} {x:?} {:?}",
                r.contacts
            );
            if hit {
                near(r.contacts[0].0, 162.);
            }
            near(r.end[0].0, if hit { 524. } else { 425. });
            let fx = &s
                .world()
                .effects()
                .iter()
                .find(|fx| fx.track.stage.motion.ends_with("smashaftereffect_07.ani"))
                .unwrap()
                .track;
            assert_eq!(fx.scale, if v == 1 { 1.51 } else { 1.32 });
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 25223).count(),
                usize::from(hit)
            );
        }
    }
}

#[test]
fn bm117_quasar_spends_super_chaser_even_when_empty_and_never_relays_a_room_prop() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(117, 2, dir, bag.then_some(713));
        if dir < 0 {
            let mut scene = s.scene().clone();
            scene.inputs[1].time = 3160.;
            s = Session::new(crate::media(), scene).unwrap();
        }
        s.play_to(251.);
        let orb = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(25223))
            .unwrap()
            .track;
        near((orb.pose.x - 613.) * f64::from(dir), 175.);
        near(orb.pose.z, 8.);
        s.play_to(480.);
        let ball = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109128983))
            .unwrap()
            .track;
        assert_eq!(ball.scale, 1.32);
        assert_eq!(ball.pose.x, 613. + 140. * f64::from(dir));
        assert_eq!(ball.pose.y, 256.);
        near(s.world().cooldown(123), 7925.);
        s.play_to(2080.);
        let r = s.report();
        check_twinkle_voice(&r.missing);
        assert_eq!(r.costs[0].3, Some(60000.));
        near(r.end[0].0, 897.);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 30582).count(),
            usize::from(bag)
        );
        if bag {
            check_times(r.contacts.iter().map(|h| h.0), &[703., 710.]);
        } else {
            assert!(r.contacts.is_empty());
        }
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            1 + 2 * usize::from(bag) + usize::from(dir < 0)
        );
        near(
            r.removals.iter().find(|o| o.1 == 109128983).unwrap().0,
            if bag { 1903. } else { 1853. },
        );
    }
}

#[test]
fn bm117_only_the_vp1_hit_resets_full_swing() {
    for (v, bag) in [(0, true), (1, true), (1, false), (2, true)] {
        let mut s = session(13, 0, 1, bag.then_some(713));
        s.play_to(1203.);
        assert!(s.press_skill(SkillKey::new(3, 3, 117), v));
        s.input("A", false);
        s.advance(1710.);
        assert_eq!(s.press_skill(SkillKey::new(3, 3, 13), 0), v == 1 && bag);
    }
}

#[test]
fn bm117_two_punches_provide_the_third_chaser_and_only_expand_quasar() {
    for v in 1..=2 {
        let mut s = session(117, v, 1, Some(713));
        for delay in [150., 150., 280.] {
            s.input("X", true);
            s.input("X", false);
            s.advance(delay);
        }
        assert!(s.press_skill(SkillKey::new(3, 3, 117), v));
        s.input("A", false);
        s.advance(480.);
        if v == 2 {
            let b = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(109128983))
                .unwrap();
            assert!((b.track.scale - 1.386).abs() < 1e-5);
        }
        s.advance(1000.);
        let r = s.report();
        let times: &[f64] = if v == 1 {
            &[50., 375., 746.]
        } else {
            &[50., 375., 1284., 1292.]
        };
        check_times(r.contacts.iter().map(|o| o.0), times);
        assert_eq!(
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(25223))
                .count(),
            if v == 1 { 3 } else { 2 }
        );
    }
}

fn check_twinkle_voice(missing: &[(f64, String, String)]) {
    assert!(
        matches!(missing,[(t,k,name)] if *t==0. && k=="voice" && matches!(name.as_str(),"R_WZ_CIRCLED_01"|"R_WZ_CIRCLED_02")),
        "{missing:?}"
    );
}

#[test]
fn bm125_two_slams_and_the_ground_wave_have_independent_clocks() {
    for (dir, x, times, end, spawn, retire) in [
        (1, Some(713), &[63., 358., 457.][..], 607., 453., 912.),
        (-1, Some(713), &[342.][..], 489., 339., 792.),
        (1, None, &[][..], 485., 335., 738.),
        (1, Some(820), &[303., 404.][..], 550., 400., 853.),
    ] {
        let mut s = session(125, 0, dir, x);
        s.play_to(1100.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        check_times(r.contacts.iter().map(|h| h.0), times);
        near(r.end[0].0, end);
        near(r.objects.iter().find(|o| o.1 == 20135).unwrap().0, spawn);
        near(r.removals.iter().find(|o| o.1 == 20135).unwrap().0, retire);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            times.len()
        );
        assert_eq!(r.actor[0], 613.);
    }
}

#[test]
fn bm127_bomb_needs_a_victim_and_outlives_the_palm() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(127, 0, dir, bag.then_some(713));
        s.play_to(4180.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, if bag { 336. } else { 271. });
        let hits: &[f64] = if bag {
            &[63., 643., 1214., 1784., 2360., 2924., 3495., 4067., 4071.]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|c| c.0), hits);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 30582).count(),
            hits.len().saturating_sub(1)
        );
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            hits.len() + usize::from(!bag)
        );
        if !bag {
            check_times(
                r.objects.iter().filter(|o| o.1 == 25223).map(|o| o.0),
                &[3125.],
            );
        }
        check_times(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("timerbombfront_02.ani"))
                .map(|e| e.0),
            &[183.],
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("timerbomb/explosion_00.ani"))
                .count(),
            usize::from(bag)
        );
        assert!(
            s.world()
                .targets()
                .iter()
                .all(|v| !v.marks.contains_key("mageTimeBomb"))
        );
    }
}

#[test]
fn bm127_four_follow_up_attacks_advance_the_fuse() {
    let mut s = session(127, 0, 1, Some(713));
    s.play_to(740.);
    for _ in 0..9 {
        s.input("X", true);
        s.input("X", false);
        s.advance(150.);
    }
    s.advance(1300.);
    let r = s.report();
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    check_times(
        r.contacts.iter().map(|c| c.0),
        &[
            60., 641., 792., 912., 1113., 1185., 1463., 1471., 1993., 2001., 2297., 2867., 2871.,
        ],
    );
    assert_eq!(r.objects.iter().filter(|o| o.1 == 25223).count(), 13);
}
#[test]
fn bm127_a_hit_on_one_victim_does_not_accelerate_the_other() {
    let mut scene = Scenario::new(SkillKey::new(3, 3, 127), 0).unwrap();
    scene.options["targets"] =
        json!([{"id":"1","x":713,"y":255,"mode":"lock"},{"id":"2","x":900,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(740.);
    s.input("X", true);
    s.input("X", false);
    s.advance(630.);
    let r = s.report();
    check_times(
        r.contacts.iter().filter(|c| c.1 == "1").map(|c| c.0),
        &[63., 643., 792., 912.],
    );
    check_times(
        r.contacts.iter().filter(|c| c.1 == "2").map(|c| c.0),
        &[63., 643., 1214.],
    );
    s.advance(2850.);
    let r = s.report();
    let last = |target: &str| r.contacts.iter().rev().find(|c| c.1 == target).unwrap().0;
    near(last("2") - last("1"), 300.);
    assert_eq!(
        r.effects
            .iter()
            .filter(|e| e.1.ends_with("timerbomb/explosion_00.ani"))
            .count(),
        2
    );
    assert!(
        s.world()
            .targets()
            .iter()
            .all(|v| !v.marks.contains_key("mageTimeBomb"))
    );
}

#[test]
fn bm304_spear_primitive_chasers_and_spin_keep_distinct_endings() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(304, v, dir, bag.then_some(713));
            if v == 0 && bag {
                s.play_to(if dir > 0 { 1345. } else { 1445. });
                assert_eq!(s.world().actor().pose.z, 140.);
            }
            s.play_to(1500.);
            let height = if v == 0 && bag {
                140.
            } else if v == 2 {
                110.
            } else {
                0.
            };
            assert_eq!(s.world().actor().pose.z, height);
            s.play_to(3050.);
            let r = s.report();
            assert!(r.refused.is_empty());
            let missing: Vec<_> = r
                .missing
                .iter()
                .map(|e| (e.1.as_str(), e.2.as_str()))
                .collect();
            if v == 2 {
                assert_eq!(
                    missing,
                    [("voice", "R_WZ_VO_SWING_02"), ("voice", "R_WZ_JUMP")]
                );
            } else {
                assert!(missing.is_empty(), "{missing:?}");
            }
            let dx = [130., 20., 0.][v as usize];
            assert_eq!(s.world().actor().pose.x, 613. + dx * f64::from(dir));
            assert_eq!(s.world().actor().pose.z, 0.);
            let (hits, end, chasers): (&[f64], _, _) = match (v, dir, bag) {
                (0, 1, true) => (&[315., 565., 857., 1258., 1637.], 2196., 5),
                (0, -1, true) => (&[318., 567., 959.], 2300., 7),
                (0, _, false) => (&[], 1690., 0),
                (1, 1, true) => (&[318., 572., 1130.], 1355., 13),
                (1, -1, true) => (&[317., 568., 1122.], 1350., 16),
                (1, _, false) => (&[], 1042., 0),
                (2, _, true) => (
                    &[30., 198., 407., 587., 697., 919., 1107., 1291., 1571.],
                    2023.,
                    if dir > 0 { 9 } else { 16 },
                ),
                (2, _, false) => (&[], 2029., 0),
                _ => unreachable!(),
            };
            check_times(r.contacts.iter().take(hits.len()).map(|o| o.0), hits);
            near(r.end[0].0, end);
            let linked = v == 1 && bag;
            assert_eq!(r.contacts.len(), hits.len() + if linked { 20 } else { 0 });
            if linked {
                near(r.contacts[3].0, if dir > 0 { 1378. } else { 1266. });
                near(r.contacts[22].0, if dir > 0 { 1482. } else { 1346. });
            }
            let count = |id| r.objects.iter().filter(|o| o.1 == id).count();
            assert_eq!(count(25223), chasers);
            assert_eq!(count(109070310), if v == 1 { 10 } else { 0 });
            assert_eq!(count(109070311), count(109070310));
            assert_eq!(count(109070315), usize::from(v == 1 && !bag));
            assert_eq!(count(30582), if linked { 10 } else { 0 });
            assert!(
                s.world()
                    .objects()
                    .iter()
                    .all(|o| o.track.object == Some(25223))
            );
        }
    }
}

#[test]
fn bm304_the_stab_selects_only_one_victim_for_all_ten_shots() {
    let mut scene = Scenario::new(SkillKey::new(3, 3, 304), 1).unwrap();
    scene.options["targets"] =
        json!([{"id":"1","x":713,"y":255,"mode":"lock"},{"id":"2","x":748,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(2100.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 26);
    assert_eq!(r.contacts.iter().filter(|o| o.1 == "2").count(), 3);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 30582).count(), 10);
}

#[test]
fn bm304_only_the_volley_spends_the_chasers_from_the_two_punches() {
    for v in 1..=2 {
        let mut s = session(304, v, 1, Some(713));
        for delay in [150., 150., 280.] {
            s.input("X", true);
            s.input("X", false);
            s.advance(delay);
        }
        assert!(s.press_skill(SkillKey::new(3, 3, 304), v));
        s.input("A", false);
        s.advance(2300.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if v == 1 { 25 } else { 11 });
        assert_eq!(
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(25223))
                .count(),
            if v == 1 { 13 } else { 11 }
        );
    }
}

#[test]
fn bm304_a_wide_sweep_hit_cannot_substitute_for_the_stab() {
    // Behind the caster, inside both enlarged sweeps but outside the thrust.
    for v in 0..=1 {
        let mut s = session(304, v, 1, Some(333));
        s.play_to(2600.);
        let r = s.report();
        if v == 0 {
            assert!(r.contacts.is_empty());
        } else {
            check_times(r.contacts.iter().map(|e| e.0), &[318., 572.]);
            assert_eq!(r.objects.iter().filter(|o| o.1 == 109070311).count(), 10);
            assert_eq!(r.objects.iter().filter(|o| o.1 == 109070315).count(), 1);
            assert!(r.objects.iter().all(|o| o.1 != 30582));
        }
    }
}

#[test]
fn bm305_quasar_freezes_its_own_sphere_and_counts_the_prop_separately() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(305, 0, dir, bag.then_some(713));
        s.play_to(1540.);
        let sphere = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(26349))
            .unwrap()
            .track;
        near(sphere.start, 362.);
        assert_eq!(
            [sphere.pose.x, sphere.pose.y, sphere.pose.z],
            [613., 256., 416.]
        );
        assert_eq!(sphere.frame, 19);
        assert!(
            sphere.freeze > 40. && sphere.freeze < 90.,
            "{}",
            sphere.freeze
        );
        assert_eq!(s.world().active().unwrap().freeze, 0.);
        s.play_to(3350.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 2467.);
        near(r.removals.iter().find(|o| o.1 == 26349).unwrap().0, 3225.);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag { &[1505.] } else { &[] },
        );
        let orbs = r
            .objects
            .iter()
            .filter(|o| o.1 == 25223 && o.0 < 2500.)
            .map(|o| o.0);
        if bag {
            check_times(orbs, &[1505., 1505.]);
        } else {
            check_times(orbs, &[1505.]);
        }
    }
}

#[test]
fn bm305_without_target_or_prop_there_is_no_contact_freeze() {
    let mut scene = Scenario::new(SkillKey::new(3, 3, 305), 0).unwrap();
    scene.options["targets"] = json!([]);
    scene.options["x"] = 790.into();
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(3300.);
    let r = s.report();
    assert!(r.contacts.is_empty());
    assert!(r.objects.iter().all(|o| o.1 != 25223 || o.0 >= 2500.));
    near(r.removals.iter().find(|o| o.1 == 26349).unwrap().0, 3125.);
    near(r.end[0].0, 2467.);
}

#[test]
fn bm306_war_goddess_applies_on_completion_refreshes_and_resets() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(306, 0, dir, bag.then_some(713));
        s.play_to(670.);
        assert_eq!(s.world().active().unwrap().frame, 13);
        assert!(!s.world().has("warGoddess"));
        s.play_to(750.);
        let r = s.report();
        near(r.end[0].0, 693.);
        assert_eq!(r.end[0].0, s.world().buffs()["warGoddess"].start);
        assert!(r.contacts.is_empty() && r.objects.is_empty() && r.missing.is_empty());
        let key = SkillKey::new(3, 3, 306);
        assert!(!s.press_skill(key, 0));
        s.input("A", false);
        s.advance(4350.);
        assert!(s.world().has("warGoddess"));
        let again = s.world().now();
        assert!(s.press_skill(key, 0));
        s.input("A", false);
        s.advance(750.);
        near(s.world().buffs()["warGoddess"].start, again + 693.);
        s.reset();
        assert!(!s.world().has("warGoddess"));
    }
}

#[test]
fn bm320_only_a_recent_hit_allows_a_paid_non_interrupting_launch() {
    let k = SkillKey::new(3, 3, 320);
    for bag in [false, true] {
        let mut s = session(320, 0, 1, bag.then_some(713));
        let mp = s.world().actor().mp;
        assert!(!s.press_skill(k, 0));
        s.input("A", false);
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(198.);
        let frame = s.world().active().unwrap().frame;
        assert_eq!(s.press_skill(k, 0), bag, "{:?}", s.report().refused);
        s.input("A", false);
        assert_eq!(s.world().active().unwrap().frame, frame);
        assert_eq!(s.world().active().unwrap().skill(), 0);
        assert_eq!(s.world().actor().mp, mp - if bag { 12 } else { 0 });
        if bag {
            assert!(!s.press_skill(k, 0));
            s.input("A", false);
            s.advance(200.);
            let ball = s.world().timer("residentChaserFlight").unwrap();
            assert!((590.0..610.).contains(&ball.pose.x), "{:?}", ball.pose);
        }
        s.advance(1650.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag { &[49., 603.] } else { &[] },
        );
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25223).count(),
            usize::from(bag)
        );
        assert!(r.objects.iter().all(|o| o.1 != 30582));
        assert!(s.world().timer("residentChaserFlight").is_none());
        if bag {
            for (name, at) in [
                ("chasertargetstart_00.ani", 198.),
                ("evolutionchaserspinsawstart_03.ani", 198.),
                ("evolutionchaserexplosion_00.ani", 604.),
            ] {
                check_times(
                    r.effects
                        .iter()
                        .filter(|e| e.1.ends_with(name))
                        .map(|e| e.0),
                    &[at],
                );
            }
        }
        assert!(!s.press_skill(k, 0));
    }
}

#[test]
fn bm320_full_swing_follow_up_then_another_hit_reuses_the_oldest_stored_orb() {
    let k = SkillKey::new(3, 3, 320);
    let mut s = session(13, 0, 1, Some(713));
    s.play_to(977.);
    assert!(s.press_skill(k, 0), "{:?}", s.report().refused);
    s.input("A", false);
    s.advance(650.);
    let id = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(25223))
        .unwrap()
        .track
        .origin
        .entity;
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(198.);
    assert!(s.press_skill(k, 0));
    s.input("A", false);
    s.advance(200.);
    let orb = &s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.origin.entity == id)
        .unwrap()
        .track;
    assert!(orb.stage.motion.ends_with("evolutionchaserattack_02.ani"));
    s.advance(1400.);
    let r = s.report();
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    check_times(r.contacts.iter().map(|c| c.0), &[134., 1380., 1676., 2228.]);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 25223).count(), 2);
    assert_eq!(
        s.world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(25223))
            .count(),
        1
    );
}
#[test]
fn bm320_demo_still_belongs_to_the_unmodified_punto_wave() {
    let mut s = session(320, 0, 1, Some(713));
    s.replay();
    let r = s.report();
    assert!(r.refused.is_empty(), "{:?}", r.refused);
    assert_eq!(r.begin.len(), 1);
    assert_eq!(r.begin[0].1, 66);
    assert_eq!(r.contacts.len(), 21);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 25223).count(), 19);
}

#[test]
fn bm320_natural_generation_uses_the_room_clock_and_stops_at_capacity() {
    for (target, first) in [(Some(713), 4325.), (None, 3125.)] {
        let mut s = session(320, 0, 1, target);
        s.input("X", true);
        s.input("X", false);
        s.advance(12300.);
        let r = s.report();
        let times = r
            .objects
            .iter()
            .filter(|o| o.1 == 25223 && o.0 > 500.)
            .map(|o| o.0);
        check_times(times, &[first, first + 7500.]);
        assert_eq!(r.contacts.len(), usize::from(target.is_some()));
        s.reset();
        s.advance(first - 40.);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn bm320_repeated_launch_does_not_finish_punto_wave() {
    let k = SkillKey::new(3, 3, 320);
    let mut s = session(66, 0, 1, Some(713));
    s.play_to(400.);
    assert!(s.press_skill(k, 0));
    s.input("A", false);
    assert_eq!(s.world().selection().key.id, 66);
    s.advance(42.);
    assert!(!s.press_skill(k, 0));
    s.input("A", false);
    s.advance(410.);
    assert!(s.world().active().unwrap().index < 4);
    assert!(s.press_skill(SkillKey::new(3, 3, 66), 0));
    s.input("A", false);
    s.advance(100.);
    assert_eq!(s.world().active().unwrap().index, 4);
}

#[test]
fn bm320_super_chaser_does_not_permanently_lock_normal_launches() {
    let mut s = session(123, 0, 1, Some(713));
    s.play_to(2410.);
    let k = SkillKey::new(3, 3, 320);
    assert!(s.select(k, 0));
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(198.);
    assert!(s.press_skill(k, 0), "{:?}", s.report().refused);
    s.input("A", false);
    s.advance(1900.);
    assert!(!s.world().flag("liveChaser"));
    assert_eq!(s.report().contacts.len(), 3);
    assert!(
        s.report()
            .objects
            .iter()
            .any(|o| o.1 == 25223 && o.0 >= 4325.)
    );
}

#[test]
fn bm320_press_consumes_storage_without_stealing_a_flying_chaser() {
    let k = SkillKey::new(3, 3, 320);
    let mut s = session(320, 0, 1, Some(713));
    for _ in 0..2 {
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(198.);
        assert!(s.press_skill(k, 0));
        s.input("A", false);
        s.advance(315.);
    }
    let id = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.value("launched") > 0.)
        .unwrap()
        .track
        .origin
        .entity;
    assert!(s.press_skill(SkillKey::new(3, 3, 10), 1));
    s.input("A", false);
    s.advance(240.);
    let orb = &s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.origin.entity == id)
        .unwrap()
        .track;
    assert!(
        orb.stage
            .motion
            .ends_with("evolutionchaserexplosion_00.ani")
    );
    assert_eq!(s.report().contacts.len(), 4);
    assert_eq!(
        s.world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(25223))
            .count(),
        1
    );
}

#[test]
fn bm321_dormant_clusters_and_immediate_scatter_have_different_hit_windows() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(321, v, dir, bag.then_some(713));
            s.play_to(460.);
            let core = if v == 1 { 109069535 } else { 26788 };
            let t = &s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(core))
                .unwrap()
                .track;
            near(t.start, if v == 2 { 185. } else { 337. });
            let dx = if v == 1 { 210. } else { 300. };
            assert_eq!(
                t.pose.x,
                if v == 2 && bag {
                    713.
                } else {
                    613. + dx * f64::from(dir)
                }
            );
            assert_eq!(t.pose.y, 255.);
            if v != 2 && bag && dir == 1 {
                assert!(s.world().active().unwrap().strike().unwrap().contact_only);
                assert!(!s.world().flag("chaserTarget"));
            }
            s.play_to(12800.);
            let r = s.report();
            assert!(
                r.refused.is_empty() && r.missing.is_empty(),
                "{:?} {:?}",
                r.refused,
                r.missing
            );
            let swing = v != 2 && bag && dir == 1;
            near(
                r.end[0].0,
                if v == 2 {
                    418.
                } else if swing {
                    623.
                } else {
                    558.
                },
            );
            let hits: &[f64] = match (v, dir, bag) {
                (_, _, false) | (0, -1, _) => &[],
                (0, _, _) => &[10601., 10679., 10759., 10838., 10917., 11000., 11080.],
                (1, _, _) => &[10406.],
                _ => &[
                    682., 719., 758., 800., 841., 880., 919., 961., 1001., 1040., 1079., 1120.,
                    1159., 1201.,
                ],
            };
            if swing {
                near(r.contacts[0].0, 337.);
            }
            check_times(
                r.contacts.iter().skip(usize::from(swing)).map(|c| c.0),
                hits,
            );
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 26789).count(),
                [8, 0, 15][v as usize]
            );
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 25223).count(),
                hits.len() + 2
            );
            near(
                r.removals.iter().find(|o| o.1 == core).unwrap().0,
                [11158., 12088., 1240.][v as usize],
            );
            assert!(
                s.world()
                    .objects()
                    .iter()
                    .all(|o| o.track.object == Some(25223))
            );
        }
    }
}
#[test]
fn bm321_second_press_releases_only_the_normal_cluster_once() {
    for v in 0..=2 {
        let mut s = session(321, v, 1, Some(713));
        s.play_to(2158.);
        let ok = s.press_skill(SkillKey::new(3, 3, 321), v);
        s.input("A", false);
        s.advance(2600.);
        let r = s.report();
        assert_eq!(ok, v == 0);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(r.end.len(), if ok { 2 } else { 1 });
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        if ok {
            near(r.end[1].0, 2158. + 658.);
            check_times(
                r.contacts.iter().skip(1).map(|c| c.0 - 2158.),
                &[916., 996., 1074., 1154., 1232., 1316., 1398.],
            );
            assert_eq!(r.objects.iter().filter(|o| o.1 == 26788).count(), 1);
            near(
                r.removals.iter().find(|o| o.1 == 26788).unwrap().0,
                2158. + 1475.,
            );
            assert!(!s.press_skill(SkillKey::new(3, 3, 321), v));
        } else {
            assert_eq!(r.refused[0].1, "cooldown");
            assert_eq!(r.contacts.len(), if v == 1 { 1 } else { 14 });
        }
    }
}

#[test]
fn bm321_detonation_and_giant_placement_do_not_interrupt_a_basic() {
    for v in 0..=1 {
        let mut s = session(321, v, 1, Some(713));
        if v == 0 {
            s.play_to(1260.);
        }
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(300.);
        let now = s.world().now();
        let key = SkillKey::new(3, 3, 321);
        assert!(s.press_skill(key, v));
        s.input("A", false);
        assert_eq!(s.world().active().unwrap().skill(), 0);
        assert!(!s.press_skill(key, v));
        s.input("A", false);
        s.advance(1800.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        if v == 0 {
            assert_eq!(r.contacts.len(), 9);
            near(r.contacts[2].0, now + 916.);
        } else {
            assert_eq!(r.contacts.len(), 1);
            near(r.objects.iter().find(|o| o.1 == 109069535).unwrap().0, now);
        }
    }
}

#[test]
fn bm396_only_the_thrust_triggers_one_chaser_per_target_or_prop() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(396, 0, dir, bag.then_some(713));
        s.play_to(600.);
        assert!(s.world().flag("spentResident"));
        assert!(s.world().objects().is_empty());
        assert_eq!(s.report().contacts.len(), usize::from(bag));
        s.play_to(1850.);
        let r = s.report();
        assert!(
            r.refused.is_empty() && r.missing.is_empty(),
            "{:?} {:?}",
            r.refused,
            r.missing
        );
        near(r.end[0].0, 1656.);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag { &[201., 1202., 1211.] } else { &[] },
        );
        for id in [30582, 25223] {
            check_times(
                r.objects.iter().filter(|o| o.1 == id).map(|o| o.0),
                if bag { &[1207., 1207.] } else { &[1207.] },
            );
        }
        assert_eq!(s.world().objects().len(), 1 + usize::from(bag));
    }
}

#[test]
fn bm396_cancels_a_connected_basic_and_absorbs_its_new_chaser() {
    let mut s = session(396, 0, 1, Some(713));
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(125.);
    assert_eq!(s.world().objects().len(), 1);
    assert!(s.press_skill(SkillKey::new(3, 3, 396), 0));
    s.input("A", false);
    assert!(s.world().objects().is_empty());
    s.advance(1800.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[51., 326., 1327., 1335.]);
    assert_eq!(s.world().objects().len(), 2);
}

#[test]
fn bm397_converts_the_row_before_the_buff_and_keeps_the_regeneration_clock() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(397, 0, dir, bag.then_some(713));
        s.play_to(180.);
        assert!(s.world().flag("spentResident"));
        assert_eq!(s.world().objects()[0].track.object, Some(109072274));
        assert!(!s.world().has("presencia"));
        let hp = s.world().actor().hp;
        s.input("damage", true);
        s.input("damage", false);
        assert_eq!(s.world().actor().hp, hp);
        s.play_to(810.);
        assert!(s.world().active().is_some());
        assert!(s.world().has("presencia") && s.world().has("superArmor"));
        near(s.world().buffs()["presencia"].start, 610.);
        s.play_to(12400.);
        let r = s.report();
        near(r.end[0].0, 1271.);
        assert!(
            r.contacts.is_empty() && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
        let first = if bag { 4325. } else { 3110. };
        check_times(r.objects.iter().map(|o| o.0), &[6., first, first + 7500.]);
        assert!(r.objects.iter().all(|o| o.1 == 109072274));
        assert_eq!(s.world().objects().len(), 3);
    }
}

#[test]
fn bm397_expires_without_discarding_stored_chasers() {
    let mut s = session(397, 0, 1, Some(713));
    s.play_to(12500.);
    s.advance(68000.);
    let count = s.world().objects().len();
    assert!(s.world().has("presencia") && count > 3);
    s.advance(300.);
    assert!(!s.world().has("presencia") && !s.world().has("superArmor"));
    assert_eq!(s.world().objects().len(), count);
    assert!(
        s.world()
            .objects()
            .iter()
            .all(|o| o.track.object == Some(25223))
    );
}

#[test]
fn bm397_changes_only_the_observed_follow_ups_without_retransforming() {
    for (i, v, hits, end, orbs) in [
        (
            304,
            2,
            &[24., 165., 342., 486., 575., 758., 916., 1071., 1306.][..],
            1679.,
            11,
        ),
        (305, 0, &[1505.][..], 2463., 4),
        (396, 0, &[189., 1108., 1115.][..], 1535., 3),
    ] {
        let mut s = session(397, 0, 1, Some(713));
        s.play_to(4305.);
        let start = s.world().now();
        assert!(s.press_skill(SkillKey::new(3, 3, i), v));
        s.input("A", false);
        if i == 396 {
            assert!(s.world().objects().is_empty());
        }
        s.advance(3400.);
        let r = s.report();
        assert!(
            r.refused.is_empty() && r.missing.iter().all(|e| e.1 == "voice"),
            "{:?} {:?}",
            r.refused,
            r.missing
        );
        check_times(r.contacts.iter().map(|c| c.0 - start), hits);
        near(r.end[1].0 - start, end);
        assert!(s.world().has("presencia"));
        assert!(
            !r.effects.iter().any(|(t, fx)| *t >= start
                && (fx.contains("precenciatransform")
                    || fx.contains("precenciarelease")
                    || fx.contains("bodyaend"))),
            "{:?}",
            r.effects
        );
        if i == 305 {
            assert!(
                r.motions
                    .iter()
                    .any(|m| m.1.ends_with("quasarexplosionnewbodyb_body.ani"))
            );
        }
        assert_eq!(s.world().objects().len(), orbs, "{i} {:?}", r.objects);
        assert!(
            s.world()
                .objects()
                .iter()
                .all(|o| o.track.object == Some(109072274))
        );
    }
}

#[test]
fn bm397_primitive_chasers_follow_attack_and_burst_without_duplication() {
    let mut s = session(320, 0, 1, Some(713));
    assert!(s.press_skill(SkillKey::new(3, 3, 397), 0));
    s.input("A", false);
    s.advance(1500.);
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(198.);
    assert!(s.press_skill(SkillKey::new(3, 3, 320), 0));
    s.input("A", false);
    s.advance(1750.);
    let r = s.report();
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    check_times(r.contacts.iter().map(|e| e.0), &[1550., 2100.]);
    assert_eq!(s.world().objects().len(), 1);
    assert_eq!(s.world().objects()[0].track.object, Some(109072274));
    assert_eq!(r.objects.iter().filter(|o| o.1 == 109072274).count(), 2);
    assert!(r.objects.iter().all(|o| o.1 != 25223));
}

#[test]
fn bm398_five_objects_resolve_after_recovery_and_fill_only_available_slots() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(398, 0, dir, bag.then_some(713));
        s.play_to(1120.);
        assert_eq!(s.world().objects().len(), if bag { 15 } else { 10 });
        s.play_to(7200.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 6601.);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag {
                &[
                    666., 746., 825., 905., 984., 1508., 2888., 3849., 5525., 5623., 5722., 5825.,
                    5923., 6023., 6125., 6222., 6322., 6422., 6522., 6626., 6722., 6825., 6922.,
                ]
            } else {
                &[]
            },
        );
        check_times(
            r.objects.iter().filter(|o| o.1 != 25223).map(|o| o.0),
            &[662., 1504., 2884., 3842., 5522.],
        );
        let orbs: Vec<_> = r.objects.iter().filter(|o| o.1 == 25223).collect();
        assert_eq!(orbs.len(), 19);
        near(orbs[18].0, if bag { 2892. } else { 5527. });
        assert!(!s.world().has("presencia"));
        assert_eq!(s.world().objects().len(), 19);
    }
}

#[test]
fn bm398_can_cancel_a_basic_but_does_not_spend_its_orb() {
    let mut s = session(398, 0, 1, Some(713));
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(123.);
    assert!(s.press_skill(SkillKey::new(3, 3, 398), 0));
    s.input("A", false);
    s.advance(7400.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 24);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 25223).count(), 19);
    assert!(!s.world().flag("spentResident"));
}

#[test]
fn bm398_shares_quasar_cooldown_and_never_resets_presencia() {
    let ultimate = SkillKey::new(3, 3, 398);
    for first in [305, 397, 406] {
        let mut s = session(first, 0, 1, Some(713));
        s.play_to(4305.);
        if first != 397 {
            s.advance(10400.);
        }
        let buff = s.world().buffs().get("presencia").map(|b| b.until);
        let mp = s.world().actor().mp;
        assert_eq!(
            s.press_skill(ultimate, 0),
            first != 305,
            "{first} {:?}",
            s.report().refused
        );
        s.input("A", false);
        if first == 305 {
            assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
            assert_eq!(mp, s.world().actor().mp);
            assert_eq!(s.world().cooldown(398), 0.);
            continue;
        }
        near(s.world().cooldown(305), 135000.);
        near(s.world().cooldown(398), 270000.);
        s.advance(7200.);
        assert_eq!(s.world().buffs().get("presencia").map(|b| b.until), buff);
        if first == 397 {
            assert!(buff.is_some());
            assert_eq!(s.world().objects().len(), 20);
            assert!(
                s.world()
                    .objects()
                    .iter()
                    .all(|o| o.track.object == Some(109072274))
            );
        }
        assert!(!s.press_skill(SkillKey::new(3, 3, 305), 0));
    }
}

#[test]
fn bm406_one_weapon_stop_for_both_props_and_the_bag() {
    for (dir, bag) in [(1, true), (-1, true), (1, false), (-1, false)] {
        let mut s = session(406, 0, dir, bag.then_some(713));
        s.play_to(1660.);
        let body = s.world().active().unwrap();
        assert_eq!(body.frame, 14);
        assert!((48.0..75.).contains(&body.freeze), "{}", body.freeze);
        s.play_to(3310.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 3170.);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag { &[1621.] } else { &[] },
        );
        check_times(
            r.objects.iter().filter(|o| o.0 < 2000.).map(|o| o.0),
            if bag { &[1626.; 3] } else { &[1626.; 2] },
        );
        assert!(r.objects.iter().all(|o| o.1 == 25223));
        check_times(
            r.effects
                .iter()
                .filter(|fx| fx.1.contains("precenciatransform"))
                .map(|fx| fx.0),
            &[25., 3045.],
        );
        near(
            r.effects
                .iter()
                .find(|fx| fx.1.ends_with("effectbottom_00.ani"))
                .unwrap()
                .0,
            1621.,
        );
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(!s.world().has("presencia"));
    }
}

#[test]
fn bm406_keeps_presencia_and_omits_both_transformation_layers() {
    let mut s = session(397, 0, 1, Some(713));
    s.play_to(4280.);
    let start = s.world().now();
    let until = s.world().buffs()["presencia"].until;
    assert!(s.press_skill(SkillKey::new(3, 3, 406), 0));
    s.input("A", false);
    s.advance(3400.);
    let r = s.report();
    near(r.end[1].0 - start, 3167.);
    assert_eq!(s.world().buffs()["presencia"].until, until);
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    check_times(r.contacts.iter().map(|c| c.0 - start), &[1622.]);
    assert!(r.objects.iter().all(|o| o.1 == 109072274));
    assert_eq!(s.world().objects().len(), 5);
    assert!(
        !r.effects
            .iter()
            .any(|fx| fx.0 >= start && fx.1.contains("precenciatransform"))
    );
    near(
        r.effects
            .iter()
            .find(|fx| fx.1.ends_with("effectfront_00.ani"))
            .unwrap()
            .0
            - start,
        5.,
    );
}

#[test]
fn bm416_moves_only_at_reappearance_and_leaves_no_decoy() {
    for (axis, dir, x, y) in [
        ("", 1, 913., 255.),
        ("", -1, 313., 255.),
        ("left", 1, 313., 255.),
        ("right", -1, 913., 255.),
        ("up", 1, 613., 155.),
        ("down", 1, 613., 335.),
    ] {
        let mut s = session(416, 0, dir, None);
        if !axis.is_empty() {
            s.input(axis, true);
        }
        assert!(s.press_skill(SkillKey::new(3, 3, 416), 0));
        s.input("A", false);
        s.advance(52.);
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(!s.world().has("practicalShift"));
        s.advance(22.);
        assert!(s.world().has("practicalShift"));
        let p = s.world().actor().pose;
        assert_eq!([p.x, p.y], [x, y], "{axis}");
        if !axis.is_empty() {
            s.input(axis, false);
        }
        s.advance(170.);
        let q = s.world().actor().pose;
        assert_eq!([q.x, q.y], [x, y]);
        let r = s.report();
        assert!(
            r.objects.is_empty() && r.contacts.is_empty() && r.missing.is_empty(),
            "{r:?}"
        );
        near(r.end[0].0, 139.);
        near(s.world().var("shiftRecovery"), 139.);
        near(s.world().buffs()["practicalShift"].start, 62.);
        assert_eq!(s.world().actor().pose_since, s.world().var("shiftRecovery"));
        assert!(s.input("X", true));
        s.input("X", false);
        near(s.world().active().unwrap().rate * 1000., 2076.);
        s.advance(5000.);
        assert!(!s.world().has("practicalShift"));
        assert!(s.input("X", true));
        near(s.world().active().unwrap().rate * 1000., 1980.);
    }
}

#[test]
fn bm416_can_interrupt_a_basic_after_hit_stop_and_jump_during_recovery() {
    let mut s = session(416, 0, 1, Some(713));
    assert!(s.input("X", true));
    s.input("X", false);
    s.advance(125.);
    assert!(s.press_skill(SkillKey::new(3, 3, 416), 0));
    s.input("A", false);
    s.advance(275.);
    assert_eq!(s.world().actor().pose.x, 913.);
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(495.);
    assert!((s.world().actor().pose.z - 120.).abs() < 1.);
    s.advance(620.);
    let r = s.report();
    assert_eq!(s.world().actor().pose.z, 0.);
    assert!(s.world().active().is_none());
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    check_times(r.contacts.iter().map(|o| o.0), &[51.]);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 25223).count(), 1);
}
