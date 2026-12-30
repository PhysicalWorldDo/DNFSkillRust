//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(2, 3, id), variant).unwrap();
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
fn m027_hs1_deploys_a_pair_that_can_turn_back_and_requires_a_target() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(27, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(430.);
        let r = s.report();
        near(r.end[0].0, 0.);
        assert_eq!(
            r.summons.iter().map(|o| o.1).collect::<Vec<_>>(),
            [60002, 60002]
        );
        check_times(r.summons.iter().map(|o| o.0), &[381., 382.]);
        s.advance(6900.);
        let r = s.report();
        let times: &[f64] = if !bag {
            &[]
        } else if dir > 0 {
            &[844., 1852.]
        } else {
            &[2351., 2804.]
        };
        check_times(r.contacts.iter().map(|c| c.0), times);
        assert_eq!(r.objects.len(), times.len());
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("rx78_ani/boom.ani"))
                .count(),
            times.len()
        );
        if bag {
            check_times(
                r.removals.iter().filter(|o| o.1 == 60002).map(|o| o.0),
                if dir > 0 {
                    &[1246., 2256.]
                } else {
                    &[2754., 3208.]
                },
            );
        }
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn m027_vertical_input_cannot_drag_the_robot_pair_after_deployment() {
    let mut s = session(27, 0, 1, true);
    s.input("down", true);
    s.advance(55.);
    tap(&mut s, "A");
    s.advance(110.);
    s.input("down", false);
    s.advance(2450.);
    let r = s.report();
    check_times(r.summons.iter().map(|o| o.0), &[438., 439.]);
    assert_eq!(r.contacts.len(), 2);
    near(r.contacts[0].0, 898.);
    // The second fuse varies across complete front casts (1791–1852 ms).
    // Check the same elapsed range after the 55 ms movement lead.
    assert!((1791.0..=1852.0).contains(&(r.contacts[1].0 - 55.)));
    assert!(r.actor[1] > 255.);
}

#[test]
fn m028_ez8_waits_for_its_own_fuse_after_the_caster_leaves() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(28, 0, dir, bag);
        tap(&mut s, "A");
        s.input("right", true);
        s.advance(1000.);
        s.input("right", false);
        s.advance(7500.);
        let r = s.report();
        near(r.end[0].0, 0.);
        assert!(r.actor[0] > 750.);
        assert_eq!(r.summons.len(), 1);
        assert_eq!(r.summons[0].1, 60003);
        near(r.summons[0].0, 379.);
        let p = s.world().objects()[0].track.pose;
        assert_eq!([p.x, p.y, p.z], [613. + f64::from(dir) * 100., 265., 0.]);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        s.advance(700.);
        let blast = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(22215))
            .unwrap()
            .track
            .pose;
        assert_eq!([blast.x, blast.y, blast.z], [p.x, p.y, 30.]);
        s.advance(650.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22215);
        near(r.objects[0].0, 9110.);
        // Both placements overlap the bag at 100 px in this scene.
        check_times(
            r.contacts.iter().map(|o| o.0),
            if bag { &[9115.] } else { &[] },
        );
        for id in [22215, 60003] {
            check_times(
                r.removals.iter().filter(|o| o.1 == id).map(|o| o.0),
                &[9516.],
            );
        }
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn m029_viper_fires_from_the_original_muzzle_even_after_the_actor_turns() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(29, 0, dir, bag);
        tap(&mut s, "A");
        s.input("left", true);
        s.advance(590.);
        let r = s.report();
        near(r.end[0].0, 0.);
        assert_eq!(r.summons.len(), 1);
        assert_eq!(r.summons[0].1, 109011597);
        near(r.summons[0].0, 583.);
        let p = s.world().objects()[0].track.pose;
        assert_eq!([p.x, p.y, p.z], [613. + 80. * f64::from(dir), 245., 0.]);
        s.input("left", false);
        s.advance(2060.);
        let r = s.report();
        assert_eq!(r.objects.len(), 11);
        assert!(r.objects.iter().all(|o| o.1 == 22016));
        let front = dir == 1 && bag;
        check_times(
            r.contacts.iter().map(|o| o.0),
            if front {
                &[
                    597., 801., 1000., 1205., 1404., 1606., 1809., 2010., 2210., 2410., 2611.,
                ]
            } else {
                &[]
            },
        );
        s.advance(1920.);
        let r = s.report();
        assert_eq!(r.objects.len(), 20);
        if front {
            assert_eq!(r.contacts.len(), 20);
            near(r.contacts[19].0, 4420.);
        } else {
            assert!(r.contacts.is_empty());
        }
        s.advance(3200.);
        let r = s.report();
        assert_eq!(r.objects.len(), 30);
        assert_eq!(r.contacts.len(), if front { 30 } else { 0 });
        assert!(s.world().objects().is_empty());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn m043_camouflage_activates_on_the_second_command_and_times_out() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(43, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(455.);
        assert!(!s.world().has("camouflage"));
        s.advance(400.);
        let r = s.report();
        let buff = &s.world().buffs()["camouflage"];
        near(buff.start, 476.);
        near(buff.until - buff.start, 30000.);
        check_times(r.motions.iter().map(|m| m.0), &[0., 474.]);
        near(r.end[0].0, 812.);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        s.advance(29700.);
        assert!(!s.world().has("camouflage"));
    }
}
#[test]
fn m043_walk_and_x_fire_one_pistol_round_after_the_melee_hit() {
    let mut s = session(43, 0, 1, true);
    tap(&mut s, "A");
    s.advance(820.);
    s.input("right", true);
    s.advance(500.);
    tap(&mut s, "X");
    s.advance(690.);
    s.input("right", false);
    let r = s.report();
    assert_eq!(r.costs.len(), 1);
    check_times(r.contacts.iter().map(|c| c.0), &[1367.]);
    check_times(r.objects.iter().map(|o| o.0), &[1517.]);
    assert_eq!(r.objects[0].1, 22004);
    near(r.end[1].0, 1759.);
    assert!(r.missing.is_empty(), "{:?}", r.missing);
}

#[test]
fn m046_robotics_applies_once_before_recovery_and_resets_with_room() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(46, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(215.);
        assert!(!s.world().has("robotics"));
        s.advance(35.);
        near(s.world().buffs()["robotics"].start, 230.);
        assert!(s.report().end.is_empty());
        s.advance(3900.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1);
        near(r.end[0].0, 339.);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        assert!(s.world().has("robotics"));
        assert!(s.select(SkillKey::new(2, 3, 27), 0));
        tap(&mut s, "A");
        s.advance(700.);
        assert_eq!(s.report().summons.len(), 2);
        near(s.world().buffs()["robotics"].start, 230.);
        s.reset();
        assert!(!s.world().has("robotics"));
    }
}

#[test]
fn m050_remote_detonation_spends_the_original_fuse_exactly_once() {
    for (id, lead, bag) in [
        (28, 1150., true),
        (28, 1150., false),
        (264, 1240., true),
        (264, 1800., true),
        (27, 1240., true),
    ] {
        let mut s = session(id, 0, 1, bag);
        tap(&mut s, "A");
        s.advance(lead);
        assert!(s.select(SkillKey::new(2, 3, 50), 0));
        tap(&mut s, "A");
        s.advance(345.);
        let r = s.report();
        let expected: &[f64] = match (id, bag) {
            (_, false) => &[],
            (27, _) => &[844., lead + 283.],
            _ => &[lead + 284.],
        };
        check_times(r.contacts.iter().map(|o| o.0), expected);
        let blast = if id == 28 { 22215 } else { 22214 };
        let child = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(blast))
            .unwrap();
        assert_eq!(child.track.skill(), id);
        s.advance(9350.);
        let r = s.report();
        assert_eq!(r.objects.len(), if id == 27 { 2 } else { 1 });
        assert_eq!(r.contacts.len(), expected.len());
        assert!(s.world().objects().is_empty());
        assert_eq!(r.costs.len(), 2);
    }
}
#[test]
fn m050_no_robot_no_damage() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(50, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(2650.);
        let r = s.report();
        check_times(r.motions.iter().map(|m| m.0), &[1., 272.]);
        near(r.end[0].0, 614.);
        assert!(r.objects.is_empty() && r.contacts.is_empty());
    }
}

#[test]
fn m059_airdrop_releases_twenty_independent_units_in_staggered_or_simultaneous_formation() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(59, v, dir, bag);
            tap(&mut s, "A");
            s.advance(5250.);
            let r = s.report();
            assert_eq!(r.summons.len(), 20);
            near(r.summons[0].0, 1254.);
            near(r.summons[19].0, if v == 2 { 1255. } else { 2014. });
            let expected: &[f64] = match (v, dir, bag) {
                (_, _, false) => &[],
                (0, 1, _) => &[
                    3472., 3926., 4040., 4136., 4177., 4639., 4785., 4802., 4827.,
                ],
                (0, _, _) => &[4419., 4540., 4976., 5052.],
                (1, 1, _) => &[3471., 4050., 4112., 4626., 4695., 4717., 4769.],
                (1, _, _) => &[4655., 5045., 5109.],
                (2, 1, _) => &[
                    3434., 3434., 3884., 3900., 3909., 3938., 3943., 3943., 4437., 4455., 4467.,
                    4908., 4921., 4925., 4937.,
                ],
                _ => &[4901., 4926., 4950., 4993.],
            };
            check_times(r.contacts.iter().map(|o| o.0), expected);
            assert_eq!(r.objects[0].1, 22223);
            assert_eq!(r.objects.len(), 1 + expected.len());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            if dir == 1 {
                s.advance(12500.);
                assert!(s.world().objects().is_empty());
                assert_eq!(s.report().objects.len(), if bag { 21 } else { 1 });
            }
        }
    }
}

#[test]
fn m063_tempester_bursts_missile_pairs_and_delayed_vp2_crash() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(63, v, dir, bag);
            tap(&mut s, "A");
            s.advance(4400.);
            let r = s.report();
            assert_eq!(r.summons.len(), 1);
            assert_eq!(r.summons[0].1, 60018);
            near(r.summons[0].0, if v == 2 { 440. } else { 681. });
            let expected: &[f64] = match (v, dir, bag) {
                (2, _, _) | (_, _, false) => &[],
                (0, 1, _) => &[
                    1741., 1869., 2057., 2155., 2256., 2356., 2457., 2556., 2656., 3913., 4042.,
                ],
                (0, _, _) => &[
                    1762., 1884., 1939., 2032., 2136., 2237., 2337., 2435., 2532., 3807., 3936.,
                ],
                (1, 1, _) => &[
                    1743., 1868., 1954., 2060., 2155., 2254., 2355., 2455., 2559., 3817., 3946.,
                ],
                _ => &[990., 1091., 1194., 1294., 1394., 1494., 1593., 2870., 2995.],
            };
            check_times(r.contacts.iter().map(|o| o.0), expected);
            if v == 2 || !bag {
                assert!(r.objects.is_empty());
            }
            s.advance(2800.);
            if v == 2 {
                assert!(s.report().contacts.is_empty());
            } else if dir == 1 && bag {
                assert_eq!(s.report().contacts.len(), if v == 0 { 20 } else { 16 });
            }
            s.advance(3600.);
            let r = s.report();
            if v == 2 {
                assert_eq!(r.objects.len(), 1);
                assert_eq!(r.objects[0].1, 22226);
                check_times(
                    r.contacts.iter().map(|o| o.0),
                    if !bag {
                        &[]
                    } else if dir < 0 {
                        &[9154.]
                    } else {
                        &[9050.]
                    },
                );
            } else if !bag {
                assert!(r.objects.is_empty());
            }
            assert!(s.world().objects().is_empty());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn m067_gaebolg_keeps_the_gate_and_loop_until_the_final_eight_hundred_ms() {
    for (dir, bag, end) in [(1, true, 3867.), (-1, true, 3917.), (1, false, 3812.)] {
        let mut s = session(67, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(2650.);
        near(s.report().end[0].0, 891.);
        let frame = |s: &Session, path: &str| {
            s.world()
                .effects()
                .iter()
                .find(|e| e.track.stage.motion.ends_with(path))
                .unwrap()
                .track
                .frame
        };
        assert_eq!(frame(&s, "gaebolgpunchgate.ani"), 7);
        assert!((6..=8).contains(&frame(&s, "gaebolgpunchgatedodge.ani")));
        s.advance(end - 2650. - 140.);
        assert!((8..=10).contains(&frame(&s, "gaebolgpunchgate.ani")));
        s.advance(300.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if !bag {
                &[]
            } else if dir > 0 {
                &[1626.]
            } else {
                &[1509.]
            },
        );
        check_times(
            r.removals.iter().filter(|o| o.1 == 22228).map(|o| o.0),
            &[end],
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn m083_aircraft_crosses_a_fixed_zone_with_four_rows_and_only_vp2_repeats() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(83, v, dir, bag);
            tap(&mut s, "A");
            s.advance(710.);
            let plane = s
                .world()
                .effects()
                .iter()
                .find(|e| e.track.stage.motion.ends_with("/sparrowfactoryvp_00.ani"))
                .unwrap()
                .track
                .pose;
            assert!(((plane.x - 613.) * f64::from(dir) - 731.).abs() < 22.);
            assert!((plane.z - 302.).abs() < 8.);
            s.advance(2320.);
            let r = s.report();
            let times: &[f64] = if dir < 0 || !bag {
                &[]
            } else if v == 2 {
                &[278., 352., 433., 517., 597., 675., 755., 839.]
            } else {
                &[277.]
            };
            check_times(r.contacts.iter().map(|c| c.0), times);
            near(r.end[0].0, 612.);
            check_times(
                r.removals.iter().filter(|o| o.1 == 109127765).map(|o| o.0),
                &[1288.],
            );
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|e| e.1.ends_with("/sparrowfactoryvpexplosion_06.ani"))
                    .count(),
                12
            );
            assert!(s.world().effects().is_empty());
        }
    }
}

#[test]
fn m105_counterattack_all_four_devices_register_but_only_enabled_phases_hit() {
    for v in 0..3 {
        for bag in [true, false] {
            let mut s = session(105, v, 1, bag);
            tap(&mut s, "A");
            s.advance(3700.);
            let r = s.report();
            assert_eq!(r.summons.len(), 1);
            assert_eq!(r.summons[0].1, 60060);
            near(r.summons[0].0, 381.);
            assert!(r.contacts.is_empty());
            s.advance(900.);
            let r = s.report();
            assert_eq!(r.summons.len(), 4);
            assert!(r.summons[1..].iter().all(|o| o.1 == 60003));
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.contacts.len(), usize::from(bag && v != 2));
            s.advance(9200.);
            let r = s.report();
            assert_eq!(r.objects.len(), 4);
            assert!(r.objects.iter().all(|o| o.1 == 22215));
            let expected: &[f64] = match (v, bag) {
                (_, false) => &[],
                (0, _) => &[3940., 12670., 12670., 12670.],
                (1, _) => &[3936.],
                _ => &[12808., 12808., 12808.],
            };
            check_times(r.contacts.iter().map(|o| o.0), expected);
            assert!(s.world().objects().is_empty());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}
#[test]
fn m105_detonation_advances_the_split_without_replaying_the_original_timer() {
    let mut s = session(105, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1240.);
    assert!(s.select(SkillKey::new(2, 3, 50), 0));
    tap(&mut s, "A");
    s.advance(500.);
    let r = s.report();
    check_times(r.contacts.iter().map(|o| o.0), &[1524.]);
    assert_eq!(r.summons.len(), 4);
    s.advance(13000.);
    let r = s.report();
    assert_eq!(r.objects.len(), 4);
    assert_eq!(r.contacts.len(), 4);
    assert!(r.contacts[1].0 < 10300.);
}

#[test]
fn m106_zero_viper_only_registers_laser_impacts_in_front_of_the_muzzle() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(106, v, dir, bag);
            tap(&mut s, "A");
            s.advance(6300.);
            let r = s.report();
            assert_eq!(r.summons.len(), 1);
            near(r.summons[0].0, 782.);
            assert_eq!(r.summons[0].1, 60062);
            let count = |id| r.objects.iter().filter(|o| o.1 == id).count();
            let front = dir > 0 && bag;
            match v {
                0 => {
                    assert_eq!(count(22016), 37);
                    assert_eq!(count(20111), 17);
                    assert_eq!(count(30582), if front { 17 } else { 0 });
                    assert_eq!(r.contacts.len(), if front { 54 } else { 0 });
                    if front {
                        near(r.contacts[0].0, 799.);
                        near(r.contacts[53].0, 6265.);
                    }
                }
                1 => {
                    assert_eq!(count(20111), 15);
                    assert_eq!(count(30582), 0);
                    assert!(r.contacts.is_empty());
                }
                _ => {
                    assert_eq!(count(109127764), if bag { 5 } else { 0 });
                    check_times(
                        r.contacts.iter().map(|o| o.0),
                        if bag {
                            &[1059., 2064., 3067., 4069., 5072.]
                        } else {
                            &[]
                        },
                    );
                }
            }
            s.advance(10200.);
            let r = s.report();
            if v == 0 && front {
                assert_eq!(r.contacts.len(), 58);
                near(r.contacts[57].0, 6696.);
            }
            assert!(s.world().objects().is_empty());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn m106_back_up_then_face_right_to_put_the_bag_in_the_vp1_beam() {
    let mut s = session(106, 1, 1, true);
    s.input("left", true);
    s.advance(345.);
    s.input("left", false);
    s.advance(50.);
    s.input("right", true);
    s.advance(55.);
    s.input("right", false);
    s.advance(110.);
    tap(&mut s, "A");
    s.advance(4000.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 15);
    near(r.contacts[0].0, 1365.);
    near(r.contacts[14].0, 2779.);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 30582).count(), 15);
}

#[test]
fn m120_five_deployments_have_distinct_front_rear_and_support_fuses() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(120, v, dir, bag);
            tap(&mut s, "A");
            s.advance(4400.);
            let r = s.report();
            near(r.end[0].0, 0.);
            assert!(r.summons.iter().map(|o| o.1).eq(60117..=60121));
            let times: &[f64] = match (v, dir, bag) {
                (_, _, false) => &[],
                (0, 1, _) => &[605., 1602., 1631., 2105., 2123.],
                (0, _, _) => &[1591., 1684., 2158., 2625., 2718.],
                (1, 1, _) => &[1587., 1645., 1655., 2101.],
                (1, _, _) => &[1687., 2149., 2550., 2624.],
                _ => &[307.; 5],
            };
            check_times(r.contacts.iter().map(|o| o.0), times);
            assert_eq!(r.objects.len(), times.len());
            s.advance(11500.);
            let r = s.report();
            assert_eq!(r.objects.len(), if v == 1 { 4 } else { 5 });
            if v == 1 {
                check_times(
                    r.removals.iter().filter(|o| o.1 == 60121).map(|o| o.0),
                    &[15323.],
                );
            }
            if !bag && v == 2 {
                check_times(r.objects.iter().map(|o| o.0), &[8153.; 5]);
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn m120_air_release_uses_the_ground_plane_and_does_not_cancel_the_jump() {
    for v in 0..3 {
        let mut s = session(120, v, 1, true);
        tap(&mut s, "jump");
        s.advance(220.);
        assert!(s.world().actor().pose.z > 50.);
        tap(&mut s, "A");
        s.advance(185.);
        assert!(s.world().actor().pose.z > 100.);
        assert!(s.world().objects().iter().all(|o| o.track.pose.z == 0.));
        s.advance(495.);
        near(s.world().actor().pose.z, 160.);
        s.advance(300.);
        assert!(s.world().actor().pose.z > 10.);
        s.advance(50.);
        assert_eq!(s.world().actor().pose.z, 0.);
        s.advance(4150.);
        let r = s.report();
        assert_eq!(r.actor[2], 0.);
        let times: &[f64] = match v {
            0 => &[834., 834., 1879., 2262., 3257.],
            1 => &[1835., 2309., 2325., 3307.],
            _ => &[531.; 5],
        };
        check_times(r.contacts.iter().map(|c| c.0), times);
        assert_eq!(r.costs.len(), 1);
    }
}

#[test]
fn m120_only_teleport_centers_the_first_explosion_on_the_bag() {
    for (v, ms, xyz) in [
        (0, 635., [663., 245., 20.]),
        (1, 1600., [774., 242., 20.]),
        (2, 330., [713., 255., 30.]),
    ] {
        let mut s = session(120, v, 1, true);
        tap(&mut s, "A");
        s.advance(ms);
        let p = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.stage.name != "mechanicTX")
            .unwrap()
            .track
            .pose;
        assert_eq!([p.x, p.y, p.z], xyz);
    }
}

#[test]
fn m121_zone_salvos_and_shots_have_separate_settlement_and_finish() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(121, v, dir, bag);
            tap(&mut s, "A");
            s.advance(4400.);
            let r = s.report();
            near(r.end[0].0, 505.);
            assert_eq!(
                r.contacts.len(),
                if !bag {
                    0
                } else if v == 2 {
                    4
                } else if dir < 0 {
                    1
                } else if v == 0 {
                    18
                } else {
                    10
                },
                "{v} {dir} {bag} {:?} {:?} {:?}",
                r.contacts,
                r.objects,
                r.missing
            );
            s.advance(13700.);
            let r = s.report();
            let times: &[f64] = match (v, bag, dir) {
                (_, false, _) => &[],
                (0, _, 1) => &[
                    2463., 2533., 2605., 2675., 2747., 2814., 2885., 2956., 3027., 3096., 3167.,
                    3235., 3306., 3377., 3445., 3515., 3585., 3657., 4470.,
                ],
                (0, _, _) => &[4166.],
                (1, _, 1) => &[
                    2320., 2336., 2382., 2395., 2507., 2607., 2618., 2656., 2693., 3163.,
                ],
                (1, _, _) => &[2881.],
                _ => &[
                    2907., 3344., 3781., 4219., 4657., 5093., 5530., 5969., 7614.,
                ],
            };
            check_times(r.contacts.iter().map(|c| c.0), times);
            for (id, n) in [
                (26798, 1),
                (26801, usize::from(v == 0)),
                (26799, [21, 9, 0][v as usize]),
                (25717, if v == 2 && bag { 8 } else { 0 }),
                (26800, 1),
            ] {
                assert_eq!(r.objects.iter().filter(|o| o.1 == id).count(), n, "{id}");
            }
            if v == 2 && !bag {
                near(r.objects.last().unwrap().0, 16812.);
            }
            assert_eq!(r.missing.len(), usize::from(v == 2), "{:?}", r.missing);
            if v == 2 {
                assert_eq!(r.missing[0].1, "voice");
                assert_eq!(r.missing[0].2, "DIMENSION_RUNNER_TX_80_LIGHT");
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn m121_cursor_moves_with_direction_and_vp2_can_retarget_either_side() {
    for v in 0..3 {
        for key in ["left", "right"] {
            let mut s = session(121, v, 1, true);
            s.input(key, true);
            s.advance(65.);
            tap(&mut s, "A");
            s.advance(755.);
            s.input(key, false);
            let p = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(26798))
                .unwrap()
                .track
                .pose;
            near(p.x, if key == "left" { 381. } else { 848. });
            s.advance(8600.);
            let r = s.report();
            assert_eq!(
                r.contacts.len(),
                if v == 2 {
                    9
                } else {
                    usize::from(key == "right")
                },
                "{v} {key} {:?}",
                r.contacts
            );
        }
    }
}

#[test]
fn m122_two_armies_cross_four_contact_fields_before_nine_explosion_hits() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(122, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1690.);
        let first = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109064719))
            .unwrap();
        assert!(first.track.strike().unwrap().contact_only);
        s.advance(1470.);
        let r = s.report();
        near(r.end[0].0, 818.);
        assert_eq!(r.actor[..3], [613., 255., 0.]);
        let pos = |id| {
            s.world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(id))
                .unwrap()
                .track
                .pose
        };
        assert_eq!(pos(26716).x, 613. + 294. * f64::from(dir));
        assert_eq!(pos(26715).x, 613. + 556. * f64::from(dir));
        assert_eq!(r.objects.iter().filter(|o| o.1 == 25681).count(), 12);
        if bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[
                    1614., 1630., 1649., 1984., 2002., 2021., 2355., 2372., 2393., 2723., 2740.,
                    2760.,
                ],
            );
        }
        s.advance(1600.);
        let end = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109064717))
            .unwrap();
        assert!(!end.track.strike().unwrap().contact_only);
        assert_eq!(end.track.count, if bag { 9 } else { 0 });
        s.advance(1750.);
        let r = s.report();
        if bag {
            check_times(
                r.contacts.iter().skip(12).map(|o| o.0),
                &[
                    4234., 4290., 4347., 4406., 4468., 4526., 4589., 4648., 4710.,
                ],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        assert_eq!(r.objects.len(), 20);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn m262_command_blocks_existing_and_subsequent_firing_without_removing_the_unit() {
    for (id, lead) in [(29, 1918.), (63, 1918.), (121, 1918.)] {
        let mut s = session(id, if id == 121 { 2 } else { 0 }, 1, true);
        tap(&mut s, "A");
        s.advance(lead);
        assert!(s.select(SkillKey::new(2, 3, 262), 0));
        tap(&mut s, "A");
        s.advance(350.);
        assert!(s.world().flag("mechanicHoldFire"));
        let r = s.report();
        near(r.end.last().unwrap().0, lead + 342.);
        let before = r.objects.len();
        if id != 121 {
            assert!(s.world().objects().iter().any(|o| o.track.stage.summon));
        }
        s.advance(5400.);
        let r = s.report();
        if id == 121 {
            assert_eq!(r.objects.iter().filter(|o| o.1 == 25717).count(), 8);
            assert_eq!(r.contacts.len(), 9);
        } else {
            assert_eq!(r.objects.len(), before);
        }
    }
    let mut s = session(262, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1515.);
    assert!(s.select(SkillKey::new(2, 3, 29), 0));
    tap(&mut s, "A");
    s.advance(6000.);
    assert_eq!(s.report().summons.len(), 1);
    assert!(s.report().objects.is_empty());
    s.advance(800.);
    assert!(s.world().objects().is_empty());
}

#[test]
fn m262_second_command_restarts_the_viper_without_bursting_or_extending_its_lifetime() {
    let mut s = session(29, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1708.);
    assert!(s.select(SkillKey::new(2, 3, 262), 0));
    tap(&mut s, "A");
    s.advance(1872.);
    assert!(s.world().flag("mechanicHoldFire"));
    let before = s.report().objects.len();
    tap(&mut s, "A");
    s.advance(4750.);
    let r = s.report();
    assert!(!s.world().flag("mechanicHoldFire"));
    check_times(
        r.objects.iter().skip(before).map(|o| o.0 - 3580.),
        &[
            249., 453., 653., 854., 1053., 1257., 1462., 1666., 1868., 2067., 2266., 2470., 2671.,
            2875.,
        ],
    );
    assert!(s.world().objects().is_empty());
}

#[test]
fn m264_both_hs1_slots_place_independent_ground_traps_that_outlive_the_assistant() {
    for (dir, seed, x, y, bag) in [
        (1, 20261220, 773., 245., true),
        (1, 20261221, 793., 265., true),
        (-1, 20261220, 433., 265., true),
        (1, 20261220, 773., 245., false),
    ] {
        let mut scene = Scenario::new(SkillKey::new(2, 3, 264), 0).unwrap();
        scene.inputs.clear();
        scene.options["seed"] = json!(seed);
        scene.options["dir"] = json!(dir);
        scene.options["stepMs"] = json!(4.166667);
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(2650.);
        let r = s.report();
        near(r.summons[0].0, 283.);
        assert_eq!(r.summons[0].1, 60122);
        assert!(s.world().var("liveHS1End") < s.world().time());
        let p = s.world().objects()[0].track.pose;
        assert_eq!([p.x, p.y, p.z], [x, y, 0.]);
        assert!(r.objects.is_empty());
        s.advance(4680.);
        let p = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(22214))
            .unwrap()
            .track
            .pose;
        assert_eq!([p.x, p.y, p.z], [x, y, 30.]);
        s.advance(600.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        near(r.objects[0].0, 7285.);
        assert_eq!(r.contacts.len(), usize::from(bag && dir > 0));
        assert!(s.world().objects().is_empty());
    }
}

fn cast_mechanic(s: &mut Session, id: u32) {
    assert!(
        s.press_skill(SkillKey::new(2, 3, id), 0),
        "{id} {:?}",
        s.report().refused
    );
    s.input("A", false);
}

#[test]
fn m290_empty_release_does_not_require_a_robot_or_double_charge() {
    let mut s = session(290, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1825.);
    let r = s.report();
    near(r.end[0].0, 576.);
    assert!(r.objects.is_empty() && r.contacts.is_empty());
    let mp = s.world().actor().mp;
    tap(&mut s, "A");
    s.advance(5800.);
    let r = s.report();
    near(r.end[1].0, 1825. + 610.);
    assert!(r.objects.is_empty() && r.contacts.is_empty());
    assert_eq!(s.world().actor().mp, mp);
    assert!(!s.input("A", true));
    assert!(s.world().cooldown(290) > 0.);
}

#[test]
fn m290_stored_skills_count_once_while_robots_keep_separate_visuals_and_fuses() {
    for (ids, bag) in [
        (&[28][..], true),
        (&[28, 27], true),
        (&[105], true),
        (&[105], false),
        (&[28], false),
    ] {
        let mut s = session(290, 0, 1, bag);
        tap(&mut s, "A");
        s.advance(1710.);
        for &id in ids {
            cast_mechanic(&mut s, id);
            s.advance(1570.);
        }
        let r = s.report();
        assert!(r.objects.is_empty() && r.summons.is_empty() && r.contacts.is_empty());
        let start = s.world().time();
        cast_mechanic(&mut s, 290);
        s.advance(14600.);
        let r = s.report();
        let ex = ids.contains(&105);
        near(r.end.last().unwrap().0 - start, 612.);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 109064711).count(),
            if ids.contains(&27) { 3 } else { 1 }
        );
        assert_eq!(r.objects.iter().filter(|o| o.1 == 109064255).count(), 1);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 109064709).count(),
            ids.len()
        );
        assert_eq!(r.summons.len(), if ex { 3 } else { 0 });
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 22215).count(),
            if ex { 3 } else { 0 }
        );
        let expected: &[f64] = if !bag {
            &[]
        } else if ex {
            &[455., 476., 8954., 8954., 8954.]
        } else if ids.len() == 2 {
            &[457., 478., 478.]
        } else {
            &[452., 472.]
        };
        check_times(r.contacts.iter().map(|c| c.0 - start), expected);
        assert!(s.world().objects().is_empty());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn m290_tempester_is_independent_of_the_stored_explosion() {
    let mut s = session(290, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1825.);
    cast_mechanic(&mut s, 63);
    s.advance(1825.);
    cast_mechanic(&mut s, 290);
    s.advance(6500.);
    let r = s.report();
    assert_eq!(r.summons[0].1, 60018);
    assert!(r.objects.iter().any(|o| o.1 == 28000));
    assert!(r.objects.iter().all(|o| matches!(o.1, 28000 | 22225)));
}

#[test]
fn m291_waldstein_uses_four_objects_and_keeps_the_last_fourteen_impacts_after_turning() {
    for (dir, bag) in [(1, true), (-1, true), (1, false), (-1, false)] {
        let mut s = session(291, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(6100.);
        let r = s.report();
        check_times(r.motions.iter().map(|o| o.0), &[3., 720., 842., 4962.]);
        near(r.end[0].0, 5540.);
        assert!(
            r.objects
                .iter()
                .map(|o| o.1)
                .eq([109064110, 109064111, 109064112, 109064145])
        );
        if bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[
                    876., 1525., 1693., 1862., 2034., 2204., 2372., 2541., 3047., 3367., 3434.,
                    3505., 3575., 3643., 3714., 3784., 3854., 3923., 3992., 4063., 4134., 4205.,
                    4273.,
                ],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        assert_eq!(r.actor[..3], [613., 255., 0.]);
        assert!(r.missing.is_empty());
        // EndB remains visible after the actor has recovered and EndA has
        // gone. Its release is at 6208 ms in the first full sample.
        let tail = s.world().effects();
        assert_eq!(tail.len(), 1);
        assert!(
            tail[0]
                .track
                .stage
                .motion
                .ends_with("robogw16waldsteinendb_02.ani")
        );
        s.advance(145.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
#[test]
fn m291_preset_blocks_gaebolg_in_both_orders_but_accepts_hell_march_or_virtual_rush() {
    for (first, second, delay, accepted) in [
        (67, 291, 14500., false),
        (291, 67, 15200., false),
        (122, 291, 14500., true),
        (291, 122, 15200., true),
        (290, 291, 1790., true),
    ] {
        let mut s = session(first, 0, 1, true);
        tap(&mut s, "A");
        s.advance(delay);
        let before = s.report().contacts.len();
        let mp = s.world().actor().mp;
        let key = SkillKey::new(2, 3, second);
        assert_eq!(
            s.press_skill(key, 0),
            accepted,
            "{first} -> {second} {:?}",
            s.report().refused
        );
        s.input("A", false);
        if !accepted {
            assert_eq!(s.world().actor().mp, mp);
            assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
            s.refresh_cooldowns();
            assert!(s.press_skill(key, 0));
            s.input("A", false);
        }
        s.advance(6700.);
        let r = s.report();
        assert_eq!(
            r.contacts.len() - before,
            match second {
                291 => 23,
                122 => 21,
                _ => 1,
            }
        );
        assert_eq!(r.end.last().unwrap().1, second);
    }
}
