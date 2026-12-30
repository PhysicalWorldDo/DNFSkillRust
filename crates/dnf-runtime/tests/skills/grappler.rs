//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(1, 4, id), variant).unwrap();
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
fn g005_uppercut_keeps_the_full_slide_but_only_stops_on_contact() {
    for (dir, bag, buff) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(5, 0, dir, bag);
        let base = if buff {
            assert!(s.press_skill(SkillKey::new(1, 4, 50), 0));
            s.input("A", false);
            s.advance(1700.);
            assert!(s.select(SkillKey::new(1, 4, 5), 0));
            1700.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(265.);
        let hit = dir == 1 && bag;
        let p = s.world().actor().pose;
        assert_eq!(p.x == 613., hit);
        s.advance(355.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0 - base),
            if hit { &[142.] } else { &[] },
        );
        near(
            r.end.last().unwrap().0 - base,
            if hit { 521. } else { 409. },
        );
        assert_eq!(s.world().actor().pose.x, 613. + 145. * dir as f64);
    }
}

#[test]
fn g009_a_missed_suplex_never_creates_the_cannon_or_its_direct_hits() {
    for (dir, bag, buff) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(9, 0, dir, bag);
        let base = if buff {
            assert!(s.press_skill(SkillKey::new(1, 4, 50), 0));
            s.input("A", false);
            s.advance(1700.);
            assert!(s.select(SkillKey::new(1, 4, 9), 0));
            1700.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(1520.);
        let r = s.report();
        let hit = dir == 1 && bag;
        let names: Vec<_> = r.objects.iter().map(|p| p.1).collect();
        if hit {
            assert_eq!(names, [109120858, 109064736, 30582, 30582]);
            check_times(r.contacts.iter().map(|p| p.0 - base), &[220., 374.]);
        } else {
            assert!(names.is_empty());
            assert!(r.contacts.is_empty());
            assert_eq!(r.effects.len(), 1);
        }
        near(
            r.end.last().unwrap().0 - base,
            if hit { 786. } else { 303. },
        );
    }
}

#[test]
fn g009_dash_grab_locks_the_two_followups_to_one_target() {
    let mut scene = session(9, 0, 1, true).scene().clone();
    scene.options["targets"] =
        json!([{"x":450,"y":255,"mode":"lock"},{"x":713,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.input("right", true);
    s.advance(45.);
    s.input("right", false);
    s.advance(45.);
    s.input("right", true);
    s.advance(140.);
    tap(&mut s, "A");
    s.advance(340.);
    s.input("right", false);
    s.advance(800.);
    let r = s.report();
    check_times(r.contacts.iter().map(|p| p.0), &[452., 606.]);
    assert!(r.contacts.iter().all(|p| p.1 == "2"));
    near(r.end.last().unwrap().0, 1020.);
}

#[test]
fn g018_rear_or_front_grab_freezes_at_frame_two_and_settles_once() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(18, v, dir, bag);
            tap(&mut s, "A");
            s.advance(350.);
            assert_eq!(s.world().active().unwrap().frame, if bag { 2 } else { 4 });
            let wait = if v == 2 { 474. } else { 719. };
            s.advance(wait + 170. - 350.);
            if bag {
                let cannon = &s.world().objects()[0].track;
                assert_eq!(cannon.pose.x, 613. + 74. * dir as f64);
                assert_eq!(cannon.scale, if v == 1 { 2.25 } else { 1.5 });
            }
            s.advance(1000.);
            let r = s.report();
            if bag {
                check_times(r.contacts.iter().map(|h| h.0), &[wait + 141.]);
                assert_eq!(r.objects.len(), 2);
                near(r.end[0].0, wait + 355.);
            } else {
                assert!(r.contacts.is_empty() && r.objects.is_empty());
                near(r.end[0].0, wait);
            }
        }
    }
}

#[test]
fn g018_only_an_existing_dash_activates_the_slide_and_holding_does_not_charge() {
    for v in 0..3 {
        for dash in [false, true] {
            let mut s = session(18, v, 1, true);
            if dash {
                s.input("right", true);
                s.advance(45.);
                s.input("right", false);
                s.advance(45.);
                s.input("right", true);
                s.advance(100.);
            }
            let x = s.world().actor().pose.x;
            assert!(s.input("A", true));
            s.advance(210.);
            if !dash {
                s.input("right", true);
            }
            s.advance(165.);
            s.input("right", false);
            s.advance(985.);
            s.input("A", false);
            let dx = s.world().actor().pose.x - x;
            let target = if !dash {
                0.
            } else if v == 2 {
                356.
            } else {
                485.
            };
            assert!((dx - target).abs() < 6., "{v} {dash} {x} {dx}");
            let r = s.report();
            assert_eq!(r.contacts.len(), 1);
            near(
                r.end[0].0 - if dash { 190. } else { 0. },
                if v == 2 { 830. } else { 1075. },
            );
        }
    }
}

#[test]
fn g049_a_miss_behind_the_actor_is_not_a_three_second_hold() {
    for (dir, bag) in [(-1, true), (1, false)] {
        let mut s = session(49, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(4100.);
        let r = s.report();
        near(r.end[0].0, 332.);
        assert_eq!(r.motions.len(), 1);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        assert_eq!(r.effects.len(), 1);
    }
}

#[test]
fn g049_throw_releases_on_the_second_press_or_on_timeout() {
    for (release, direction) in [
        (345., "left"),
        (345., "right"),
        (345., "down"),
        (345., "up"),
        (1500., ""),
        (0., ""),
        (0., "up"),
    ] {
        let mut s = session(49, 0, 1, true);
        tap(&mut s, "A");
        s.advance(135.);
        if !direction.is_empty() {
            s.input(direction, true);
        }
        if release > 0. {
            s.advance(release - 135.);
            tap(&mut s, "A");
        }
        if !direction.is_empty() {
            s.input(direction, false);
        }
        s.advance(4100.);
        let r = s.report();
        let fire = if release > 0. { release } else { 3013. };
        near(r.motions[2].0, fire);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109122973, 30582]
        );
        check_times(r.contacts.iter().map(|h| h.0), &[fire + 210.]);
        near(r.end[0].0, fire + 775.);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(s.world().actor().pose.x, 613.);
    }
}

#[test]
fn g050_definite_grab_applies_on_return_and_keeps_the_first_punch_free() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(50, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(300.);
        assert!(!s.world().has("definiteGrab"));
        s.advance(880.);
        assert!(s.world().has("definiteGrab"));
        near(s.report().end[0].0, 331.);
        assert!(s.report().contacts.is_empty());
        tap(&mut s, "X");
        s.advance(530.);
        let r = s.report();
        assert_eq!(r.motions.len(), 2);
        assert!((r.motions[1].2 - 1.521).abs() < 0.001);
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty() && r.refused.is_empty());
        if dir == 1 && bag {
            check_times(r.contacts.iter().map(|e| e.0), &[1251.]);
            near(r.end.last().unwrap().0, 1566.);
        } else {
            assert!(r.contacts.is_empty());
        }
        s.reset();
        assert!(!s.world().has("definiteGrab"));
        tap(&mut s, "A");
        s.advance(130.);
        tap(&mut s, "interrupt");
        s.advance(400.);
        assert!(!s.world().has("definiteGrab"));
    }
}

#[test]
fn g054_tackle_freezes_only_on_hit_and_accepts_first_punch_cancel() {
    for (dir, bag, punch) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(54, 0, dir, bag);
        let start = if punch {
            tap(&mut s, "X");
            s.advance(122.);
            122.
        } else {
            0.
        };
        assert!(s.input("A", true));
        s.advance(1000.);
        let r = s.report();
        let hit = dir == 1 && bag;
        near(
            r.end.last().unwrap().0 - start,
            if hit { 885. } else { 532. },
        );
        check_times(
            r.contacts
                .iter()
                .filter(|c| c.0 >= start)
                .map(|c| c.0 - start),
            if hit { &[75.] } else { &[] },
        );
        assert_eq!(s.world().actor().pose.x, 613. + 219. * dir as f64);
        assert_eq!(r.costs.len(), 1);
    }
}
#[test]
fn g054_air_tackle_dives_from_jump_height_and_can_hit_behind() {
    for (dir, bag, at) in [
        (1, true, 220.),
        (-1, true, 220.),
        (1, false, 220.),
        (1, true, 430.),
    ] {
        let mut s = session(54, 0, dir, bag);
        tap(&mut s, "jump");
        s.advance(at);
        let z = s.world().actor().pose.z;
        tap(&mut s, "A");
        s.advance(150.);
        assert_eq!(s.world().actor().pose.z, z);
        s.advance(750.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(r.motions[1].1.ends_with("tackleready_body.ani"));
        check_times(
            r.contacts.iter().map(|c| c.0 - at),
            if bag { &[202.] } else { &[] },
        );
        near(
            r.end.last().unwrap().0,
            if !bag {
                536.
            } else if at == 430. {
                1224.
            } else {
                888.
            },
        );
        let p = s.world().actor().pose;
        assert_eq!(p.z, 0.);
        near(
            (p.x - 613.) * dir as f64,
            if at == 430. { 354. } else { 178. },
        );
    }
}

#[test]
fn g062_stationary_or_reverse_jump_preserves_the_flight_on_miss() {
    for (at, axis, bag) in [
        (138., 0, true),
        (240., 0, true),
        (355., 0, true),
        (735., 0, true),
        (270., -1, true),
        (270., 1, false),
    ] {
        let mut s = session(62, 0, if axis < 0 { -1 } else { 1 }, bag);
        tap(&mut s, "jump");
        s.advance(85.);
        let key = if axis < 0 { "left" } else { "right" };
        if axis != 0 {
            s.input(key, true);
        }
        s.advance(at - 85.);
        tap(&mut s, "A");
        if axis != 0 {
            s.advance(695. - at);
            s.input(key, false);
        }
        s.advance(1300.);
        let r = s.report();
        assert!(r.objects.is_empty() && r.contacts.is_empty());
        near(r.end.last().unwrap().0, 1090.);
        assert_eq!(s.world().actor().pose.z, 0.);
        near(s.world().actor().pose.x, 613. + 127. * axis as f64);
    }
}

#[test]
fn g062_forward_jump_and_death_cradle_launch_the_cannon_once() {
    for at in [270., 570., 586.8] {
        let mut s = session(62, 0, 1, true);
        if at > 580. {
            assert!(s.press_skill(SkillKey::new(1, 4, 105), 0));
            s.input("A", false);
            s.advance(at);
            assert!(s.press_skill(SkillKey::new(1, 4, 62), 0));
            s.input("A", false);
        } else {
            tap(&mut s, "jump");
            s.advance(85.);
            s.input("right", true);
            s.advance(at - 85.);
            tap(&mut s, "A");
            s.input("right", false);
        }
        s.advance(1600.);
        let r = s.report();
        check_times(
            r.contacts.iter().filter(|c| c.0 >= at).map(|c| c.0 - at),
            &[215.],
        );
        assert_eq!(r.objects.iter().filter(|e| e.1 == 30582).count(), 1);
        near(r.end.last().unwrap().0 - at, 1404.);
        near(
            s.world().actor().pose.x,
            if at == 270. { 693. } else { 709. },
        );
        assert_eq!(s.world().actor().pose.z, 0.);
    }
}

#[test]
fn g062_hell_cradle_finisher_allows_an_air_attempt_but_cannot_guarantee_a_grab() {
    let mut s = session(62, 0, 1, true);
    assert!(s.press_skill(SkillKey::new(1, 4, 89), 1));
    s.input("A", false);
    s.advance(145.);
    assert!(
        s.press_skill(SkillKey::new(1, 4, 62), 0),
        "{:?}",
        s.report().refused
    );
    s.advance(1300.);
    let r = s.report();
    assert!(
        !r.motions
            .iter()
            .any(|e| e.1.ends_with("legsuplexgrabcannon_body.ani"))
    );
    near(r.end.last().unwrap().0, 1153.);
    check_times(r.contacts.iter().map(|e| e.0), &[202.]);
}

#[test]
fn g063_typhoon_needs_a_front_target_and_hits_through_its_objects_only() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(63, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(8500.);
        let r = s.report();
        if dir == 1 && bag {
            check_times(
                r.contacts.iter().map(|c| c.0),
                &[
                    117., 609., 1109., 1608., 2109., 2609., 3109., 3609., 4108., 4609., 5107.,
                    5609., 6108., 7364.,
                ],
            );
            assert_eq!(r.objects.len(), 15);
            near(r.end[0].0, 8006.);
        } else {
            assert!(r.objects.is_empty() && r.contacts.is_empty());
            near(r.end[0].0, 502.);
        }
    }
}

#[test]
fn g063_attack_accelerates_the_current_turn_and_recast_preserves_one_pending_pulse() {
    for mash in [true, false] {
        let mut s = session(63, 0, 1, true);
        tap(&mut s, "A");
        if mash {
            s.advance(390.);
            for _ in 0..10 {
                tap(&mut s, "X");
                s.advance(145.);
            }
        } else {
            s.advance(1080.);
            tap(&mut s, "A");
        }
        s.advance(5500.);
        let r = s.report();
        let ticks: &[f64] = if mash {
            &[
                114., 475., 786., 1098., 1410., 1724., 2036., 2346., 2659., 2972., 3282., 3594.,
                3907., 4976.,
            ]
        } else {
            &[116., 608., 1107., 1845.]
        };
        check_times(r.contacts.iter().map(|c| c.0), ticks);
        near(r.end[0].0, if mash { 5617. } else { 2488. });
        assert_eq!(r.costs.len(), 1);
    }
}

#[test]
fn g081_neck_snap_stops_on_frame_one_only_when_it_connects() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(81, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(155.);
        let hit = dir == 1 && bag;
        assert_eq!(s.world().active().unwrap().frame, if hit { 1 } else { 2 });
        s.advance(300.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[56.] } else { &[] },
        );
        assert_eq!(r.effects.len(), hit as usize);
        near(r.end[0].0, if hit { 357. } else { 237. });
    }
}

#[test]
fn g086_earth_break_moves_in_depth_and_freezes_only_the_impact() {
    for (dir, bag, dy) in [
        (1, true, 0),
        (-1, true, 0),
        (1, false, 0),
        (1, true, -1),
        (1, true, 1),
    ] {
        let mut s = session(86, 0, dir, bag);
        let axis = if dy < 0 { "up" } else { "down" };
        let at = if dy != 0 {
            s.input(axis, true);
            s.advance(65.);
            65.
        } else {
            0.
        };
        let start = s.world().actor().pose.y;
        tap(&mut s, "A");
        s.advance(355.);
        s.input(axis, false);
        s.advance(600.);
        let r = s.report();
        let hit = bag && dir == 1;
        check_times(
            r.contacts.iter().map(|c| c.0 - at),
            if hit { &[368.] } else { &[] },
        );
        near(r.end[0].0 - at, 620.);
        near(r.removals[0].0 - at, if hit { 876. } else { 825. });
        assert_eq!(r.actor[0], 613. + 150. * dir as f64);
        assert_eq!(r.actor[1], start + 50. * dy as f64);
    }
}
#[test]
fn g086_earth_break_can_cancel_the_first_punch() {
    for at in [122., 205.] {
        let mut s = session(86, 0, 1, true);
        tap(&mut s, "X");
        s.advance(at);
        tap(&mut s, "A");
        s.advance(1000.);
        check_times(s.report().contacts.iter().map(|c| c.0), &[64., at + 367.]);
    }
}

#[test]
fn g087_elbow_uses_one_cannon_contact_even_after_a_suplex_or_buff() {
    for (dir, bag, lead) in [
        (1, true, 0),
        (-1, true, 0),
        (1, false, 0),
        (1, true, 9),
        (1, true, 50),
    ] {
        let mut s = session(87, 0, dir, bag);
        let delay = match lead {
            9 => 1150.,
            50 => 1400.,
            _ => 0.,
        };
        if lead != 0 {
            assert!(s.press_skill(SkillKey::new(1, 4, lead), 0));
            s.input("A", false);
            s.advance(delay);
            assert!(s.select(SkillKey::new(1, 4, 87), 0));
            s.drain_events();
        }
        tap(&mut s, "A");
        s.advance(900.);
        let r = s.report();
        let hit = dir == 1 && bag;
        check_times(
            r.contacts.iter().map(|c| c.0 - delay),
            if hit { &[295.] } else { &[] },
        );
        assert_eq!(r.objects.len(), if hit { 2 } else { 0 });
        near(r.end[0].0 - delay, if hit { 634. } else { 263. });
    }
}

#[test]
fn g088_spike_uses_jump_height_down_input_and_the_selected_impact_radius() {
    for v in 0..3 {
        for (dir, bag, down) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(88, v, dir, bag);
            tap(&mut s, "jump");
            s.advance(186.);
            if down {
                s.input("down", true);
            }
            s.advance(54.);
            tap(&mut s, "A");
            s.advance(325.);
            let obj = &s.world().objects()[0].track;
            assert_eq!(obj.object, Some(109122970));
            assert!((obj.scale - if v == 1 { 2.59 } else { 1.73 }).abs() < 0.01);
            s.input("down", false);
            s.advance(1150.);
            let r = s.report();
            let hit = bag && dir == 1;
            near(
                r.actor[0],
                613. + if down { 92. } else { 270. * dir as f64 },
            );
            assert_eq!(r.actor[2], 0.);
            check_times(
                r.contacts.iter().map(|e| e.0),
                if !hit {
                    &[]
                } else if down {
                    &[460.]
                } else {
                    &[500.]
                },
            );
            near(
                r.end.last().unwrap().0,
                if !hit {
                    884.
                } else if down {
                    895.
                } else {
                    936.
                },
            );
        }
    }
}

#[test]
fn g088_vp1_keeps_a_second_cast_without_resetting_the_room() {
    let mut s = session(88, 1, 1, true);
    for _ in 0..2 {
        tap(&mut s, "jump");
        s.advance(240.);
        tap(&mut s, "A");
        s.advance(4460.);
    }
    let r = s.report();
    assert_eq!(r.costs.len(), 2);
    assert_eq!(r.objects.len(), 2);
    assert_eq!(r.contacts.len(), 1);
    assert!(s.world().cooldown(88) > 0.);
}
#[test]
fn g088_can_follow_the_two_cradles_but_cannot_start_on_the_ground() {
    for (lead, ms) in [(89, 145.), (105, 587.)] {
        let mut s = session(88, 0, 1, true);
        assert!(!s.press_skill(SkillKey::new(1, 4, 88), 0));
        assert!(s.press_skill(SkillKey::new(1, 4, lead), u32::from(lead == 89)));
        s.input("A", false);
        s.advance(ms);
        assert!(s.press_skill(SkillKey::new(1, 4, 88), 0));
        s.advance(1500.);
        let r = s.report();
        near(r.actor[0], if lead == 89 { 920. } else { 1195. });
        if lead == 89 {
            near(r.contacts[0].0, 196.);
        }
        assert_eq!(r.objects.iter().filter(|o| o.1 == 109122970).count(), 1);
        assert_eq!(
            r.contacts.iter().filter(|o| o.0 > ms + 180.).count(),
            if lead == 89 { 1 } else { 0 }
        );
    }
}

#[test]
fn g089_only_vp1_skips_the_long_spin_and_scales_the_cannon() {
    for v in 0..3 {
        for (dir, bag, punch) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(89, v, dir, bag);
            let base = if punch {
                tap(&mut s, "X");
                s.advance(122.);
                122.
            } else {
                0.
            };
            tap(&mut s, "A");
            let short = v == 1;
            let hit = dir == 1 && bag;
            if hit {
                s.advance(if short { 305. } else { 1450. });
                let fx = &s.world().objects()[0].track;
                assert_eq!(fx.object, Some(109122976));
                assert!((fx.scale - if short { 1.95 } else { 1.5 }).abs() < 0.01);
            }
            s.advance(1500.);
            let r = s.report();
            if hit {
                near(
                    r.motions.last().unwrap().0 - base,
                    if short { 132. } else { 1256. },
                );
                check_times(
                    r.contacts
                        .iter()
                        .filter(|e| e.0 >= base)
                        .map(|c| c.0 - base),
                    if short { &[260.] } else { &[1385.] },
                );
                near(
                    r.end.last().unwrap().0 - base,
                    if short { 1300. } else { 2423. },
                );
                near(r.actor[0], 463.);
            } else {
                assert!(r.objects.is_empty() && r.contacts.is_empty());
                near(r.end[0].0, 402.);
                assert_eq!(r.actor[0], 613.);
            }
        }
    }
}

#[test]
fn g089_late_leg_suplex_does_not_restart_the_finisher_arc() {
    let mut s = session(62, 0, 1, true);
    assert!(s.press_skill(SkillKey::new(1, 4, 89), 1));
    s.input("A", false);
    s.advance(1090.);
    let z = s.world().actor().pose.z;
    assert!(z > 0.);
    assert!(s.press_skill(SkillKey::new(1, 4, 62), 0));
    s.advance(100.);
    assert!(s.world().actor().pose.z < z);
    s.advance(400.);
    assert!(s.world().active().is_none());
    assert_eq!(s.world().actor().pose.z, 0.);
    assert_eq!(
        s.report()
            .objects
            .iter()
            .filter(|o| o.1 == 109122976)
            .count(),
        1
    );
}

#[test]
fn g094_giant_swing_tornado_survives_recovery_and_assist_needs_contact() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(94, v, dir, bag);
            tap(&mut s, "A");
            s.advance(1000.);
            assert!(s.world().active().is_none());
            if v == 1 {
                assert_eq!(s.world().objects()[0].track.object, Some(109064035));
            }
            s.advance(2500.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert!(s.world().objects().is_empty());
            let times: Vec<_> = if !bag {
                vec![]
            } else {
                match v {
                    0 => vec![117., 410.],
                    1 => (0..15).map(|i| 491. + 100. * i as f64).collect(),
                    _ => vec![117., 410., 443.],
                }
            };
            check_times(r.contacts.iter().map(|e| e.0), &times);
            assert_eq!(r.objects.len(), if v == 2 && bag { 2 } else { 1 });
            near(
                r.end[0].0,
                match (v, bag) {
                    (1, true) => 775.,
                    (1, false) => 725.,
                    (_, true) => 835.,
                    _ => 682.,
                },
            );
            assert_eq!(r.actor[0], 613. + 19. * dir as f64);
        }
    }
}

#[test]
fn g095_ground_torbellino_needs_a_target_and_resolves_only_the_selected_finisher() {
    for v in 0..3 {
        for (dir, bag) in [(1, false), (-1, true)] {
            let mut s = session(95, v, dir, bag);
            assert!(!s.input("A", true));
            assert!(s.report().costs.is_empty());
        }
        let mut s = session(95, v, 1, true);
        tap(&mut s, "A");
        s.advance(960.);
        if v == 2 {
            let p = s.world().objects()[0].track.pose;
            near(p.x, 697.);
            near(p.z, 86.);
            assert_eq!(p.dir, 1);
        }
        s.advance(2340.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let ticks: &[f64] = match v {
            0 => &[1244., 1503., 1718., 1894., 2023., 2115., 2163.],
            1 => &[
                502., 641., 769., 888., 989., 1088., 1170., 1243., 1305., 1358., 1394., 1423.,
                1446.,
            ],
            _ => &[900.],
        };
        check_times(r.contacts.iter().map(|h| h.0), ticks);
        assert_eq!(r.objects.len(), ticks.len());
        near(r.end.last().unwrap().0, if v == 2 { 1333. } else { 1054. });
        near(r.actor[0], if v == 2 { 593. } else { 912. });
    }
}
#[test]
fn g095_air_attempt_accepts_the_reverse_bag_but_cannot_spin_in_an_empty_room() {
    for (v, dir, bag, count, end, x) in [
        (0, 1, true, 7, 1321., 912.),
        (0, -1, true, 7, 1270., 514.),
        (1, 1, true, 13, 1320., 912.),
        (2, 1, true, 1, 1599., 593.),
        (2, -1, true, 1, 1554., 593.),
        (0, 1, false, 0, 954., 946.),
        (2, 1, false, 0, 954., 946.),
    ] {
        let mut s = session(95, v, dir, bag);
        tap(&mut s, "jump");
        s.advance(240.);
        tap(&mut s, "A");
        s.advance(3300.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.contacts.len(), count, "VP{v} {dir} {:?}", r.contacts);
        near(r.end.last().unwrap().0, end);
        near(r.actor[0], x);
        assert_eq!(r.actor[2], 0.);
    }
}

#[test]
fn g096_hurricane_lands_even_after_a_missed_turn_and_skips_ground_takeoff_in_air() {
    for air in [false, true] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(96, 0, dir, bag);
            if air {
                tap(&mut s, "jump");
                s.advance(240.);
            }
            tap(&mut s, "A");
            s.advance(3500.);
            let r = s.report();
            let first = bag && (air || dir == 1);
            let hits: &[f64] = match (air, first, bag) {
                (true, true, _) => &[260., 1118.],
                (false, true, _) => &[121., 977.],
                (false, false, true) => &[1463.],
                _ => &[],
            };
            check_times(r.contacts.iter().map(|c| c.0), hits);
            assert_eq!(
                r.objects.iter().map(|c| c.1).collect::<Vec<_>>(),
                if first {
                    vec![26533, 26534]
                } else {
                    vec![26534]
                }
            );
            assert_eq!(
                r.motions.iter().any(|e| e.1.ends_with("turn00_body.ani")),
                !air
            );
            near(
                r.end.last().unwrap().0,
                match (air, first) {
                    (true, true) => 1582.,
                    (true, false) => 2055.,
                    (false, true) => 1441.,
                    _ => 1923.,
                },
            );
            assert_eq!(r.actor[0], if air { 613. } else { 613. + 57. * dir as f64 });
            assert_eq!(r.actor[2], 0.);
        }
    }
}

#[test]
fn grappler_demos_include_the_long_finish_and_post_recovery_objects() {
    for id in [89, 94, 95] {
        for v in 0..3 {
            let scene = Scenario::new(SkillKey::new(1, 4, id), v).unwrap();
            let mut s = Session::new(crate::media(), scene).unwrap();
            s.replay();
            let r = s.report();
            assert!(
                r.refused.is_empty() && r.end.len() == 1,
                "{id}/{v}: {:?} {:?}",
                r.refused,
                r.end
            );
            assert!(s.world().objects().is_empty(), "{id}/{v}");
        }
    }
}

#[test]
fn g101_splash_skips_takeoff_in_air_and_only_the_wave_stops() {
    for v in 0..3 {
        for (dir, bag, air) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
            (-1, true, true),
            (1, false, true),
        ] {
            let mut s = session(101, v, dir, bag);
            if air {
                tap(&mut s, "jump");
                s.advance(220.);
            }
            tap(&mut s, "A");
            s.advance(740.);
            let wave = &s.world().objects()[0].track;
            assert!((wave.scale - if v == 1 { 1.3 } else { 1. }).abs() < 0.01);
            near(wave.pose.z, 0.);
            s.advance(2400.);
            let r = s.report();
            assert_eq!(
                r.motions
                    .iter()
                    .any(|e| e.1.ends_with("splashjumpbody_body.ani")),
                !air
            );
            let offset = if air { 95. } else { 0. };
            check_times(
                r.contacts.iter().map(|c| c.0 - offset),
                if bag { &[560.] } else { &[] },
            );
            near(r.removals[0].0 - offset, if bag { 2410. } else { 2360. });
            near(r.end.last().unwrap().0 - offset, 1108.);
            assert_eq!(r.actor[0], 613. + 10. * dir as f64);
            assert_eq!(r.actor[2], 0.);
        }
    }
}

#[test]
fn g101_first_punch_and_both_cradle_finishers_can_cancel_into_splash() {
    for (lead, at, impact) in [(0, 122., 684.), (89, 145., 575.), (105, 590., 1022.)] {
        let mut s = session(101, 1, 1, true);
        if lead == 0 {
            tap(&mut s, "X");
        } else {
            assert!(s.press_skill(SkillKey::new(1, 4, lead), u32::from(lead == 89)));
            s.input("A", false);
        }
        s.advance(at);
        assert!(
            s.press_skill(SkillKey::new(1, 4, 101), 1),
            "{:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(1800.);
        near(s.report().contacts.last().unwrap().0, impact);
        if lead == 89 {
            near(s.report().contacts[0].0, 206.);
        }
        assert_eq!(s.world().actor().pose.z, 0.);
    }
}
#[test]
fn g101_splash_and_spike_reserve_the_second_charge_for_vp1() {
    for id in [88, 101] {
        let mut s = session(id, 1, 1, true);
        for (i, variant) in [1, 0, 1, 1].into_iter().enumerate() {
            assert!(s.select(SkillKey::new(1, 4, id), variant));
            tap(&mut s, "jump");
            s.advance(240.);
            assert_eq!(s.input("A", true), matches!(i, 0 | 2), "{id} {i}");
            s.input("A", false);
            s.advance(2960.);
        }
        assert_eq!(s.report().costs.len(), 2);
    }
}

#[test]
fn g105_death_cradle_replaces_the_grab_probe_with_one_wave() {
    for (v, dir, bag, at, end, x) in [
        (0, 1, true, 538., 1351., 708.),
        (0, -1, true, 601., 1214., 450.),
        (0, 1, false, 0., 1208., 775.),
        (1, 1, true, 901., 1871., 466.),
        (1, -1, true, 956., 1924., 760.),
        (1, 1, false, 0., 1872., 466.),
        (2, 1, true, 582., 1436., 643.),
        (2, -1, true, 596., 1205., 454.),
        (2, 1, false, 0., 1201., 771.),
    ] {
        let mut s = session(105, v, dir, bag);
        tap(&mut s, "A");
        s.advance(2600.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, if v == 1 { 20126 } else { 26682 });
        let times = if bag { vec![at] } else { vec![] };
        check_times(r.contacts.iter().map(|e| e.0), &times);
        near(r.end.last().unwrap().0, end);
        near(r.actor[0], x);
        assert_eq!(r.actor[2], 0.);
    }
}
#[test]
fn g105_air_start_and_first_punch_select_their_own_launch() {
    for (v, dir, bag, at, end, x) in [
        (0, 1, true, 604., 1445., 642.),
        (0, -1, true, 605., 1447., 584.),
        (0, 1, false, 0., 1285., 718.),
        (2, 1, true, 655., 1514., 643.),
        (2, -1, true, 603., 1441., 584.),
        (2, 1, false, 0., 1285., 718.),
    ] {
        let mut s = session(105, v, dir, bag);
        tap(&mut s, "jump");
        s.advance(240.);
        tap(&mut s, "A");
        s.advance(2450.);
        let r = s.report();
        assert!(
            r.motions
                .iter()
                .any(|e| e.1.ends_with("suplexcycloneexnewreadyjump_body.ani"))
        );
        if bag {
            check_times(r.contacts.iter().map(|e| e.0), &[at]);
        } else {
            assert!(r.contacts.is_empty());
        }
        near(r.end.last().unwrap().0, end);
        near(r.actor[0], x);
    }
    for v in 0..3 {
        let mut s = session(105, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(2400.);
        assert_eq!(s.report().contacts.len(), 2);
    }
}

#[test]
fn g105_rebound_steers_and_keeps_the_last_horizontal_facing() {
    let mut s = session(105, 2, 1, true);
    tap(&mut s, "A");
    s.advance(790.);
    for (key, dir, x, y) in [
        ("right", 1, 643., 255.),
        ("left", -1, 635., 255.),
        ("up", -1, 635., 252.),
        ("right", 1, 643., 252.),
    ] {
        s.input(key, true);
        s.advance(42.);
        s.input(key, false);
        s.advance(40.);
        let p = s.world().actor().pose;
        assert_eq!(p.dir, dir);
        assert!((p.x - x).abs() < 3. && (p.y - y).abs() < 2., "{key} {p:?}");
    }
}

#[test]
fn g115_joint_smash_checks_the_first_hit_before_spending_and_stops_on_each_contact() {
    for (v, hit, finish, x) in [(0, 349., 1051., 645.), (1, 396., 1097., 653.)] {
        for (dir, bag) in [(-1, true), (1, false)] {
            let mut s = session(115, v, dir, bag);
            assert!(!s.input("A", true));
            let r = s.report();
            assert!(r.costs.is_empty() && r.begin.is_empty() && r.objects.is_empty());
        }
        let mut s = session(115, v, 1, true);
        tap(&mut s, "A");
        s.advance(75.);
        let first = s.world().active().unwrap().elapsed;
        s.advance(50.);
        assert_eq!(s.world().active().unwrap().elapsed, first);
        s.advance(hit - 90.);
        let second = s.world().active().unwrap().elapsed;
        assert_eq!(s.world().actor().pose.z, 50.);
        s.advance(90.);
        assert_eq!(s.world().active().unwrap().elapsed, second);
        s.advance(1400.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            &[if v == 0 { 40. } else { 44. }, hit],
        );
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109044578, 109044583]
        );
        check_times(r.objects.iter().map(|o| o.0), &[46., hit + 5.]);
        near(r.end.last().unwrap().0, finish);
        assert!((r.actor[0] - x).abs() < 3.);
        assert_eq!(r.actor[2], 0.);
    }
}
#[test]
fn g115_joint_smash_cancels_the_first_punch_in_both_forms() {
    for (v, end) in [(0, 1175.), (1, 1222.)] {
        let mut s = session(115, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(1450.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            &[65., 167., if v == 0 { 475. } else { 523. }],
        );
        near(r.end.last().unwrap().0, end);
    }
}

#[test]
fn g116_wing_driver_whiffs_quickly_or_keeps_the_last_cannon_after_recovery() {
    for (dir, bag) in [(1, false), (-1, true), (1, true)] {
        let mut s = session(116, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1180.);
        let r = s.report();
        if dir < 0 || !bag {
            assert!(r.contacts.is_empty() && r.objects.is_empty());
            near(r.end[0].0, 302.);
            continue;
        }
        check_times(r.contacts.iter().map(|e| e.0), &[436., 812.]);
        near(r.end[0].0, 1136.);
        s.input("left", true);
        s.advance(315.);
        s.input("left", false);
        s.advance(1250.);
        let r = s.report();
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [
                109054653, 109064741, 30582, 109054655, 109054654, 109064740, 30582
            ]
        );
        check_times(r.contacts.iter().map(|e| e.0), &[436., 812., 1376.]);
        near(r.removals.last().unwrap().0, 2551.);
        assert!(
            r.missing.iter().all(|m| m.1 == "voice"
                && matches!(m.2.as_str(), "FT_BACK" | "R_FT_SHINING_WINGS_FLAP_03")),
            "{:?}",
            r.missing
        );
        assert!(s.world().objects().is_empty());
    }
}
#[test]
fn g116_air_driver_can_catch_behind_and_resumes_the_jump_if_empty() {
    let mut demo = Session::new(
        crate::media(),
        Scenario::new(SkillKey::new(1, 4, 116), 0).unwrap(),
    )
    .unwrap();
    demo.replay();
    assert!(demo.world().objects().is_empty());
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(116, 0, dir, bag);
        tap(&mut s, "jump");
        s.advance(220.);
        tap(&mut s, "A");
        s.advance(195.);
        assert!((s.world().actor().pose.z - 151.).abs() < 10.);
        s.advance(140.);
        if !bag {
            s.input("up", true);
        }
        s.advance(560.);
        if !bag {
            s.input("up", false);
        }
        let r = s.report();
        assert!(
            r.motions
                .iter()
                .any(|e| e.1.ends_with("shiningwingsflaptryair.ani"))
        );
        if !bag {
            near(r.end.last().unwrap().0, 1092.);
            assert!(r.objects.is_empty() && r.contacts.is_empty());
            assert!((r.actor[1] - 220.).abs() < 7.);
        } else {
            s.advance(1750.);
            let r = s.report();
            assert!(
                r.motions
                    .iter()
                    .any(|e| e.1.ends_with("shiningwingsflapattackstart03end_body.ani"))
            );
            assert_eq!(r.objects[1].1, 109054652);
            check_times(r.contacts.iter().map(|e| e.0), &[523., 902., 1465.]);
            near(r.end.last().unwrap().0, 1418.);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert!(s.world().objects().is_empty());
        }
        assert_eq!(s.world().actor().pose.z, 0.);
    }
}
#[test]
fn g116_air_driver_chains_after_both_cradles_without_losing_their_objects() {
    for (lead, at, times) in [
        (89, 145., [201., 446., 822., 1383.]),
        (105, 590., [533., 888., 1263., 1826.]),
    ] {
        let mut s = session(116, 0, 1, true);
        assert!(s.press_skill(SkillKey::new(1, 4, lead), u32::from(lead == 89)));
        s.input("A", false);
        s.advance(at);
        assert!(
            s.press_skill(SkillKey::new(1, 4, 116), 0),
            "{:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(2500.);
        let r = s.report();
        check_times(r.contacts.iter().map(|e| e.0), &times);
        near(r.end.last().unwrap().0, at + 1192.);
        assert_eq!(r.actor[2], 0.);
    }
}

#[test]
fn g117_queenly_finale_uses_the_opening_victim_and_preserves_facing() {
    for air in [false, true] {
        for (dir, bag) in [(1, true), (-1, true), (1, false), (-1, false)] {
            let mut s = session(117, 0, dir, bag);
            if air {
                tap(&mut s, "jump");
                s.advance(220.);
            }
            tap(&mut s, "A");
            s.advance(99.);
            assert_eq!(s.world().actor().pose.z, 0.);
            if bag {
                s.advance(95.);
                let frame = s.world().active().unwrap().elapsed;
                s.advance(10.);
                assert_eq!(s.world().active().unwrap().elapsed, frame);
            }
            s.advance(845.);
            let p = s.world().actor().pose;
            assert_eq!(
                (p.x, p.y, p.dir),
                (if bag { 713. } else { 613. }, 255., dir)
            );
            s.advance(5660.);
            let r = s.report();
            assert_eq!(
                r.motions
                    .iter()
                    .any(|m| m.1.ends_with("finaleofthequeenstartair_neograppler.ani")),
                air
            );
            assert!(s.world().objects().is_empty());
            assert_eq!(r.actor[0], p.x);
            assert_eq!(r.actor[2], 0.);
            if bag {
                let base = if air { 220. } else { 0. };
                check_times(
                    r.contacts.iter().map(|e| e.0 - base),
                    &[
                        if air { 184. } else { 122. },
                        1362.,
                        4898.,
                        5359.,
                        5361.,
                        5477.,
                        5599.,
                        5719.,
                        5837.,
                        5957.,
                    ],
                );
                near(r.end.last().unwrap().0 - base, 6322.);
                assert_eq!(
                    r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                    [109064733, 109067759]
                );
            } else {
                assert!(r.contacts.is_empty());
            }
        }
    }
}
#[test]
fn g117_queenly_finale_can_follow_the_first_punch_or_hurricane() {
    for punch in [false, true] {
        let mut scene = session(117, 0, 1, true).scene().clone();
        scene.options["mp"] = 50000.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        let at = if punch {
            tap(&mut s, "X");
            122.
        } else {
            assert!(s.press_skill(SkillKey::new(1, 4, 96), 0));
            s.input("A", false);
            13000.
        };
        s.advance(at);
        assert!(
            s.press_skill(SkillKey::new(1, 4, 117), 0),
            "{:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(6800.);
        let r = s.report();
        assert_eq!(r.actor[0], 713.);
        assert_eq!(r.contacts.iter().filter(|e| e.0 > at).count(), 10);
        near(r.end.last().unwrap().0 - at, 6322.);
    }
}
