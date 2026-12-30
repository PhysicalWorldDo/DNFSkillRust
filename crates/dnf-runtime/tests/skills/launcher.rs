//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(2, 2, id), variant).unwrap();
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
fn l003_windmill_holds_its_lane_through_both_hit_stops() {
    for (dir, bag, key) in [
        (1, true, "right"),
        (-1, true, "left"),
        (1, true, "up"),
        (1, false, "left"),
    ] {
        let mut s = session(3, 0, dir, bag);
        tap(&mut s, "A");
        tap(&mut s, "X");
        s.advance(65.);
        s.input(key, true);
        s.advance(if bag { 360. } else { 160. });
        let p = s.world().actor().pose;
        assert_eq!((p.x, p.y, p.dir), (613., 255., dir));
        s.input(key, false);
        s.advance(130.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag { &[6., 170.] } else { &[] },
        );
        near(r.end[0].0, if bag { 447. } else { 256. });
    }
}
#[test]
fn l003_dash_attack_chains_to_a_stationary_spin_on_contact() {
    let mut s = session(3, 0, 1, true);
    s.input("right", true);
    s.advance(40.);
    s.input("right", false);
    s.advance(44.);
    s.input("right", true);
    s.advance(104.);
    tap(&mut s, "X");
    s.advance(232.);
    tap(&mut s, "A");
    s.advance(244.);
    s.input("right", false);
    s.advance(300.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[342., 427., 593.]);
    near(r.actor[0], 659.);
    near(r.end.last().unwrap().0, 871.);
}

#[test]
fn l006_tread_reach_pauses_only_on_overlap_without_registering_damage() {
    for (dir, bag, key, walk, stop) in [
        (1, true, "right", 0., true),
        (-1, true, "left", 0., false),
        (1, false, "right", 0., false),
        (1, true, "right", 185., true),
        (1, true, "right", 335., true),
        (1, true, "up", 345., false),
    ] {
        let mut s = session(6, 0, dir, bag);
        if walk > 0. {
            s.input(key, true);
            s.advance(walk);
            s.input(key, false);
        }
        tap(&mut s, "A");
        s.advance(85.);
        assert_eq!(s.world().active().unwrap().freeze > 0., stop);
        s.advance(380.);
        let r = s.report();
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        near(r.end[0].0 - walk, if stop { 373. } else { 321. });
    }
}

#[test]
fn l012_satellite_requires_overlap_and_registers_fifteen_delayed_rounds() {
    for (walk, bag, x) in [
        (0., true, 613.),
        (930., true, 452.),
        (1350., true, 376.),
        (1710., true, 310.),
        (1350., false, 376.),
    ] {
        let mut s = session(12, 0, 1, bag);
        let start = if walk > 0. {
            s.input("left", true);
            s.advance(walk);
            s.input("left", false);
            s.advance(14.);
            s.input("down", true);
            s.advance(45.);
            s.input("down", false);
            s.advance(25.);
            s.input("right", true);
            s.advance(58.);
            walk + 142.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(87.);
        s.input("right", false);
        s.advance(1650.);
        let r = s.report();
        assert!((r.actor[0] - x).abs() < 5., "{:?}", r.actor);
        near(r.end[0].0 - start, 430.);
        assert_eq!(r.effects.len(), 30);
        assert_eq!(r.objects[0].1, 109064030);
        let n = if walk > 0. && bag { 15 } else { 0 };
        assert_eq!(r.objects.len(), 1 + n);
        assert_eq!(r.contacts.len(), n);
        assert_eq!(r.removals.len(), 1 + n);
        for (i, c) in r.contacts.iter().enumerate() {
            near(c.0 - start, 403. + 40. * i as f64);
            assert_eq!(r.objects[i + 1].1, 30582);
        }
    }
}
#[test]
fn l012_only_the_hand_cannon_repeats_when_mashing_after_the_launch() {
    let mut s = session(12, 0, 1, true);
    tap(&mut s, "A");
    for _ in 0..10 {
        tap(&mut s, "X");
        s.advance(130.);
    }
    s.advance(800.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[576., 775., 1221., 1418.]);
    check_times(
        r.objects.iter().filter(|o| o.1 == 22010).map(|o| o.0),
        &[771., 1414.],
    );
    assert_eq!(r.costs.len(), 1);
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    let mut s = session(12, 0, 1, true);
    tap(&mut s, "A");
    s.advance(525.);
    tap(&mut s, "jump");
    s.advance(605.);
    assert!(s.world().actor().pose.z > 180.);
    s.advance(1000.);
    let r = s.report();
    near(r.end.last().unwrap().0, 1954.);
    assert_eq!(r.actor[2], 0.);
    assert!(r.contacts.is_empty());
}

#[test]
fn l013_flamethrower_short_and_held_input_leave_one_flame() {
    for (dir, bag, hold) in [
        (1, true, 45.),
        (1, true, 1250.),
        (-1, true, 0.),
        (1, false, 0.),
    ] {
        let mut s = session(13, 0, dir, bag);
        tap(&mut s, "A");
        if hold > 0. {
            s.input("X", true);
            s.advance(hold);
            s.input("X", false);
        }
        s.advance(1200.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if dir == 1 && bag { &[95.] } else { &[] },
        );
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22201);
        near(r.objects[0].0, 192.);
        near(r.removals[0].0, 919.);
        near(r.end[0].0, 195.);
    }
}
#[test]
fn l013_flamethrower_can_cancel_the_cannon_and_release_back_to_basic_fire() {
    let mut s = session(13, 0, 1, true);
    tap(&mut s, "X");
    s.advance(145.);
    tap(&mut s, "A");
    s.advance(1210.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[48., 242.]);
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.objects[0].1, 22201);
    let mut s = session(13, 0, 1, true);
    tap(&mut s, "A");
    for _ in 0..12 {
        tap(&mut s, "X");
        s.advance(100.);
    }
    s.advance(700.);
    let r = s.report();
    check_times(
        r.contacts.iter().map(|c| c.0),
        &[89., 353., 552., 1055., 1251.],
    );
    assert_eq!(r.objects.iter().filter(|o| o.1 == 22010).count(), 2);
    let mut s = session(13, 0, 1, true);
    tap(&mut s, "A");
    s.advance(110.);
    s.input("right", true);
    s.advance(835.);
    s.input("right", false);
    near(s.report().actor[0], 751.);
}

#[test]
fn l036_focused_flamethrower_keeps_the_flame_after_the_caster_can_move() {
    for (dir, bag, hold, walk) in [
        (1, true, 55., false),
        (1, true, 550., false),
        (1, true, 1650., false),
        (1, true, 1500., true),
        (-1, true, 45., false),
        (1, false, 45., false),
    ] {
        let mut s = session(36, 0, dir, bag);
        assert!(s.input("A", true));
        if walk {
            s.advance(170.);
            s.input("right", true);
            s.advance(880.);
            s.input("right", false);
            s.advance(hold - 1050.);
        } else {
            s.advance(hold);
        }
        s.input("A", false);
        s.advance(1300.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag && dir == 1 {
                &[95., 258., 279., 358.]
            } else {
                &[]
            },
        );
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22204);
        near(r.end[0].0, 196.);
        near(r.removals[0].0, 1160.);
        near(r.actor[0], if walk { 771. } else { 613. });
    }
}

#[test]
fn l038_vp2_registers_two_independent_blasts_on_contact_or_at_the_wall() {
    for (dir, blasts, hits) in [
        (1, [82., 427.], &[86., 431.][..]),
        (-1, [409., 834.], &[][..]),
    ] {
        let mut s = session(38, 0, dir, true);
        tap(&mut s, "A");
        s.advance(1400.);
        let r = s.report();
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [22298, 22299, 22298, 22299],
            "{r:?}"
        );
        check_times(
            r.objects.iter().filter(|o| o.1 == 22299).map(|o| o.0),
            &blasts,
        );
        check_times(
            r.removals.iter().filter(|o| o.1 == 22299).map(|o| o.0),
            &blasts.map(|t| t + 402.),
        );
        check_times(r.contacts.iter().map(|c| c.0), hits);
        near(r.actor[0], 613. - 100. * dir as f64);
        near(r.end[0].0, 806.);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn l039_laser_only_extends_the_fire_pose_and_beam_on_contact() {
    for (dir, bag, hold) in [
        (1, true, 55.),
        (1, true, 550.),
        (1, true, 1650.),
        (-1, true, 55.),
        (1, false, 55.),
    ] {
        let mut s = session(39, 0, dir, bag);
        assert!(s.input("A", true));
        s.advance(hold);
        s.input("A", false);
        s.advance(850.);
        let r = s.report();
        let hit = bag && dir == 1;
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[96., 221.] } else { &[] },
        );
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22017);
        near(r.end[0].0, if hit { 539. } else { 485. });
        near(r.removals[0].0, if hit { 706. } else { 650. });
        near(r.actor[0], 613. - 10. * dir as f64);
    }
}

#[test]
fn l040_steyr_round_travels_past_the_target_after_recoil_and_cannot_turn() {
    for (dir, bag, turn) in [
        (1, true, false),
        (1, false, false),
        (-1, true, false),
        (-1, true, true),
    ] {
        let mut s = session(40, 0, dir, bag);
        tap(&mut s, "A");
        if turn {
            s.advance(82.);
            s.input("right", true);
            s.advance(42.);
            s.input("right", false);
            s.advance(171.);
        } else {
            s.advance(295.);
        }
        let shot = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(22203))
            .unwrap()
            .track;
        // At 295 ms the shot has cleared the bag, with 1 ms stop on contact.
        near(
            shot.pose.x,
            match (dir, bag) {
                (1, true) => 1180.,
                (1, false) => 1195.,
                _ => 36.,
            },
        );
        assert_eq!(shot.pose.z, 65.);
        s.advance(405.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag && dir == 1 { &[20., 56.] } else { &[] },
        );
        near(r.end[0].0, 284.);
        near(r.actor[0], 613. - 16. * dir as f64);
        assert_eq!(r.objects.len(), 1);
        near(r.removals[0].0, 610.);
    }
}

#[test]
fn l045_quantum_bomb_keeps_each_payload_at_its_aim_point_after_walking() {
    for vp in 0..=2 {
        for dir in [1, -1] {
            let mut s = session(45, vp, dir, true);
            if vp == 1 && dir == -1 {
                assert!(!s.input("A", true));
                assert!(s.report().objects.is_empty());
                continue;
            }
            tap(&mut s, "A");
            s.advance(120.);
            s.input("right", true);
            s.advance(650.);
            s.input("right", false);
            s.advance(2600.);
            let r = s.report();
            let expected = match vp {
                0 => vec![580., 1224.],
                1 => (0..10).map(|i| 1376. + 80. * i as f64).collect(),
                _ => vec![1036.],
            };
            check_times(r.contacts.iter().map(|c| c.0), &expected);
            assert_eq!(r.objects[0].1, 48012);
            assert_eq!(r.objects[1].1, [22206, 109049302, 109129286][vp as usize]);
            near(r.end[0].0, if vp == 1 { 369. } else { 161. });
            near(r.actor[0], if vp == 1 { 687. } else { 725. });
            if vp == 1 {
                check_times(
                    r.objects.iter().filter(|o| o.1 == 109049303).map(|o| o.0),
                    &[332., 403., 478., 555., 631., 706., 782., 855., 931.],
                );
                near(r.removals.last().unwrap().0, 3174.);
            }
            assert_eq!(r.objects.len(), r.removals.len());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
        let mut s = session(45, vp, 1, false);
        assert_eq!(s.input("A", true), vp != 1);
        s.advance(3300.);
        assert!(s.report().contacts.is_empty());
        assert_eq!(s.report().objects.is_empty(), vp == 1);
    }
}

#[test]
fn l045_mini_bomb_acquires_the_bag_after_a_vertical_step_and_stays_there() {
    for (key, end_y) in [("up", 204.), ("down", 306.)] {
        let mut s = session(45, 1, 1, true);
        s.input(key, true);
        s.advance(65.);
        tap(&mut s, "A");
        s.advance(650.);
        s.input(key, false);
        let anchor = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109049302))
            .unwrap()
            .track;
        assert_eq!((anchor.pose.x, anchor.pose.y), (713., 255.));
        s.advance(2600.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 10);
        near(r.actor[1], end_y);
        near(r.contacts[0].0, 1445.);
        near(r.contacts[9].0, 2166.);
    }
}

#[test]
fn l054_orbiting_beams_share_the_core_pulses_and_outlive_the_cast() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(54, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1550.);
        let beam = |id| {
            s.world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(id))
                .unwrap()
                .track
                .pose
        };
        let p = beam(26638);
        near(
            p.x,
            if !bag {
                763.
            } else if dir < 0 {
                592.
            } else {
                713.
            },
        );
        let q = beam(26639);
        near((q.x - p.x) * f64::from(dir), 144.);
        near(q.y, 281.);
        s.advance(6300.);
        let r = s.report();
        let mut times = vec![];
        if bag {
            times.extend([815., if dir == 1 { 818. } else { 918. }]);
            times.extend((1..42).map(|i| 811. + 150. * i as f64));
        }
        check_times(r.contacts.iter().map(|c| c.0), &times);
        assert_eq!(r.objects.len(), 11);
        near(r.end[0].0, 458.);
        check_times(
            r.removals.iter().filter(|o| o.1 == 26639).map(|o| o.0),
            &[7214.; 9],
        );
        near(r.removals.last().unwrap().0, 7665.);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn l054_vertical_taps_before_launch_do_not_reset_the_satellite_clock() {
    let mut s = session(54, 0, 1, true);
    for key in ["up", "up", "down", "down"] {
        s.input(key, true);
        s.advance(42.);
        s.input(key, false);
        s.advance(40.);
    }
    tap(&mut s, "A");
    s.advance(7900.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 43);
    near(r.contacts[0].0, 1145.);
    near(r.contacts[42].0, 7292.);
    near(r.removals.last().unwrap().0, 7999.);
}

#[test]
fn l071_vp2_extruder_detonates_once_after_recovery_even_with_a_long_hold() {
    for (dir, bag, hold) in [
        (1, true, 55.),
        (1, true, 550.),
        (1, true, 1650.),
        (1, true, 3100.),
        (-1, true, 55.),
        (1, false, 55.),
    ] {
        let mut s = session(71, 0, dir, bag);
        assert!(s.input("A", true));
        s.advance(hold);
        s.input("A", false);
        s.advance(3400. - hold);
        let r = s.report();
        let hit = bag && dir == 1;
        near(r.end[0].0, 157.);
        check_times(r.objects.iter().map(|o| o.0), &[10., 214.]);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[2359.] } else { &[] },
        );
        near(
            r.removals.last().unwrap().0,
            if hit { 3222. } else { 3200. },
        );
        assert!(
            r.effects
                .iter()
                .any(|(_, name)| name.ends_with("extrudervpexplosion_01.ani"))
        );
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}
#[test]
fn l071_warning_fixes_the_position_before_the_caster_walks_away() {
    for key in ["up", "down"] {
        let mut s = session(71, 0, 1, true);
        s.input(key, true);
        s.advance(65.);
        tap(&mut s, "A");
        s.advance(1085.);
        s.input(key, false);
        let shot = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109127659))
            .unwrap()
            .track;
        near(shot.pose.x, 763.);
        near(shot.pose.y, if key == "up" { 245. } else { 265. });
        s.advance(2300.);
        check_times(s.report().contacts.iter().map(|c| c.0), &[2426.]);
    }
}

#[test]
fn l073_cannonball_separates_the_weapon_stop_from_full_charge_flight() {
    for (dir, bag, hold, down) in [
        (1, true, 55., false),
        (1, true, 1250., false),
        (1, true, 3550., false),
        (1, true, 55., true),
        (-1, true, 55., false),
        (1, false, 55., false),
    ] {
        let mut s = session(73, 0, dir, bag);
        if down {
            s.input("down", true);
        }
        assert!(s.input("A", true));
        s.advance(hold);
        s.input("A", false);
        s.input("down", false);
        s.advance(1000.);
        let r = s.report();
        let hit = bag && dir == 1;
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[32., 284.] } else { &[] },
        );
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [22238, 22239]
        );
        check_times(
            r.objects.iter().map(|o| o.0),
            if hit { &[271., 280.] } else { &[203., 406.] },
        );
        near(r.removals.last().unwrap().0, if hit { 686. } else { 810. });
        near(r.end[0].0, if hit { 692. } else { 622. });
        assert_eq!(r.motions[3].1.ends_with("attack2shootdown.ani"), down);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn l075_stinger_spread_shares_five_pulses_and_vp1_requires_a_forward_target() {
    for vp in 0..=2 {
        for (dir, bag, hold) in [
            (1, true, 55.),
            (1, true, 550.),
            (1, true, 1650.),
            (-1, true, 55.),
            (1, false, 55.),
            (-1, false, 55.),
        ] {
            let mut s = session(75, vp, dir, bag);
            assert!(s.input("A", true));
            s.advance(hold);
            s.input("A", false);
            s.advance(2450.);
            let r = s.report();
            let locked = vp == 1 && dir == 1 && bag;
            let fast = vp == 2;
            let mut times = vec![];
            if bag {
                times.push(if fast { 63. } else { 95. });
            }
            if bag && dir == 1 {
                if locked {
                    times.push(1232.);
                } else {
                    let first = if fast { 1058. } else { 1184. };
                    times.extend((0..5).map(|i| first + 75. * i as f64));
                }
            }
            check_times(r.contacts.iter().map(|c| c.0), &times);
            near(r.end[0].0, if fast { 466. } else { 566. });
            let objects: Vec<_> = r.objects.iter().map(|o| o.1).collect();
            if locked {
                assert_eq!(objects, [109083757, 109083758]);
            } else {
                assert_eq!(objects[0], 22240);
                assert_eq!(
                    objects.iter().filter(|&&o| o == 22241).count(),
                    if fast { 8 } else { 6 }
                );
                assert_eq!(objects.last(), Some(&38953));
                near(
                    r.objects.last().unwrap().0,
                    if fast { 1055. } else { 1179. },
                );
            }
            assert_eq!(r.objects.len(), r.removals.len());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn l107_plasma_beam_shortens_in_vp1_and_vp2_checks_range_each_time() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(107, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(4300.);
            let r = s.report();
            let mut hits = vec![];
            if vp == 2 {
                if bag {
                    hits.extend([784., 788., 792., 796., 800.]);
                    let count = if dir == 1 { 15 } else { 2 };
                    hits.extend((0..count).map(|i| 934. + 176. * i as f64));
                }
                near(r.end[0].0, 255.);
                near(
                    r.removals.last().unwrap().0,
                    if !bag {
                        3159.
                    } else if dir == 1 {
                        3993.
                    } else {
                        3337.
                    },
                );
                assert_eq!(r.objects.len(), 2);
            } else {
                if dir == 1 && bag {
                    hits.extend([95., 171.]);
                }
                near(r.end[0].0, 197.);
                near(r.removals[0].0, if vp == 0 { 415. } else { 291. });
                assert_eq!(r.objects[0].1, 26636);
            }
            check_times(r.contacts.iter().map(|c| c.0), &hits);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn l107_moving_after_the_trigger_does_not_drag_the_beam_or_the_field() {
    for vp in 0..=2 {
        for (key, sign) in [("right", 1.), ("left", -1.)] {
            let mut s = session(107, vp, 1, true);
            assert!(s.input("A", true));
            s.advance(120.);
            s.input(key, true);
            s.advance(530.);
            s.input("A", false);
            s.advance(120.);
            s.input(key, false);
            s.advance(3400.);
            let r = s.report();
            near(r.actor[0], 613. + sign * if vp == 2 { 94. } else { 105. });
            assert_eq!(r.contacts.len(), if vp == 2 { 20 } else { 2 });
        }
    }
}

#[test]
fn l108_stinger_sw_launches_four_or_six_rounds_or_one_returning_booster() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(108, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(3250.);
            let r = s.report();
            let mut times = vec![];
            if bag {
                times.push(95.);
                match vp {
                    0 if dir == 1 => times.extend([1570., 1640., 1735., 1863.]),
                    1 if dir == 1 => times.extend([1330., 1365., 1399., 1434., 1470., 1505.]),
                    2 => times.push(1128.),
                    _ => {}
                }
            }
            check_times(r.contacts.iter().map(|c| c.0), &times);
            near(r.end[0].0, 686.);
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 109115277).count(),
                [4, 6, 0][vp as usize]
            );
            assert_eq!(
                r.objects.iter().any(|o| o.1 == 109115276),
                vp == 1 && bag && dir == 1
            );
            assert_eq!(r.objects.len(), r.removals.len());
            if vp == 2 {
                near(r.removals[0].0, if bag { 2597. } else { 2570. });
            }
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn l123_device_keeps_its_own_hit_stops_and_all_six_independent_waves() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(123, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(5000.);
            let r = s.report();
            let hits: &[f64] = match (vp, dir, bag) {
                (_, _, false) => &[],
                (0, 1, _) => &[
                    401., 522., 1372., 1910., 2130., 2358., 2581., 2807., 3031., 3734.,
                ],
                (0, _, _) => &[1761., 1979., 2204., 2430., 2656., 2879., 3585.],
                (1, _, _) => &[1774., 2169.],
                _ => &[1010., 1206., 1403., 1598., 1794., 1988.],
            };
            check_times(r.contacts.iter().map(|c| c.0), hits);
            near(r.end[0].0, 245.);
            assert_eq!(r.objects.len(), if vp == 1 { 2 } else { 8 });
            assert_eq!(r.removals.len(), r.objects.len());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn l125_burster_beam_excludes_the_preliminary_laser_from_ten_pulses() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(125, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(9600.);
        let r = s.report();
        let times: &[f64] = if bag && dir == 1 {
            &[
                1463., 1555., 1705., 1855., 2005., 2155., 2305., 2455., 2605., 2755.,
            ]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|c| c.0), times);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [26078, 26079, 26075, 26077]
        );
        near(r.end[0].0, 3309.);
        assert_eq!(r.removals.len(), 4);
    }
}
#[test]
fn l125_burster_beam_still_fires_after_the_third_awakening() {
    let mut s = session(335, 0, 1, true);
    tap(&mut s, "A");
    s.advance(13700.);
    assert!(
        s.press_skill(SkillKey::new(2, 2, 125), 0),
        "{:?}",
        s.report().refused
    );
    s.input("A", false);
    s.advance(4500.);
    let r = s.report();
    let times: Vec<_> = r
        .contacts
        .iter()
        .filter(|c| c.0 >= 13700.)
        .map(|c| c.0 - 13700.)
        .collect();
    assert_eq!(times.len(), 10, "{times:?}");
    near(times[0], 1462.);
    near(times[9], 2755.);
}

#[test]
fn l275_neutron_bomb_recoils_only_on_horizontal_fire_and_vp2_delays_the_blast() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(275, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(2460.);
            let r = s.report();
            let times: &[f64] = match (vp, dir, bag) {
                (0, 1, true) => &[76., 293., 402.],
                (1, 1, true) => &[76., 627.],
                (2, 1, true) => &[76., 294., 661.],
                _ => &[],
            };
            check_times(r.contacts.iter().map(|c| c.0), times);
            assert_eq!(
                r.actor[0],
                if vp == 1 {
                    613.
                } else {
                    613. - 25. * dir as f64
                }
            );
            near(r.end[0].0, if vp == 1 { 639. } else { 839. });
            assert_eq!(r.objects.iter().any(|o| o.1 == 30582), vp == 2 && bag);
            let life = match (vp, dir, bag) {
                (1, _, _) => 1826.,
                (0, 1, true) => 1605.,
                (0, -1, _) => 1778.,
                (0, _, _) => 1813.,
                (2, 1, true) => 2042.,
                (2, -1, _) => 2220.,
                _ => 2254.,
            };
            near(r.removals.last().unwrap().0, life);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn l334_mldrs_push_does_not_add_damage_and_second_blast_is_not_cut_short() {
    for (dir, bag, step) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(334, 0, dir, bag);
        if step {
            for key in ["up", "down", "right", "right"] {
                s.input(key, true);
                s.advance(42.);
                s.input(key, false);
                s.advance(40.);
            }
        }
        tap(&mut s, "A");
        s.advance(3350.);
        let r = s.report();
        let times: &[f64] = if step {
            &[453., 1753.]
        } else if dir == 1 && bag {
            &[118., 1420.]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|c| c.0), times);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109049495, 109064029, 109064028]
        );
        near(
            r.actor[0],
            if step { 607. } else { 613. - 30. * dir as f64 },
        );
        near(r.end[0].0, if step { 1574. } else { 1242. });
        near(
            r.removals.last().unwrap().0,
            if step { 3551. } else { 3218. },
        );
    }
}

#[test]
fn l335_orbital_disaster_uses_three_staggered_objects_in_either_direction() {
    for (dir, bag, step) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(335, 0, dir, bag);
        if step {
            for key in ["left", "up", "right", "down"] {
                s.input(key, true);
                s.advance(42.);
                s.input(key, false);
                s.advance(40.);
            }
        }
        let delay = if step { 328. } else { 0. };
        tap(&mut s, "A");
        s.advance(6800.);
        let r = s.report();
        let hits: &[f64] = if bag {
            &[
                2476., 2572., 2672., 2772., 2871., 4758., 5515., 5589., 5668., 5750., 5829., 5908.,
                5989., 6072., 6151., 6231.,
            ]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|c| c.0 - delay), hits);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109064031, 109064032, 109064033]
        );
        check_times(
            r.removals.iter().map(|o| o.0 - delay),
            &[3340., 5264., 6313.],
        );
        near(r.end[0].0 - delay, 6447.);
    }
}

#[test]
fn l335_orbital_disaster_follows_burster_beam_after_the_observed_delay() {
    let mut s = session(125, 0, 1, true);
    tap(&mut s, "A");
    s.advance(14500.);
    assert!(
        s.press_skill(SkillKey::new(2, 2, 335), 0),
        "{:?}",
        s.report().refused
    );
    s.input("A", false);
    s.advance(6600.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 26);
    near(r.contacts[10].0 - 14500., 2481.);
    near(r.contacts[25].0 - 14500., 6234.);
}
