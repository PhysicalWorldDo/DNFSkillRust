//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(1, 2, id), variant).unwrap();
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
    assert!((at - expected).abs() < 14., "{at} vs {expected}");
}
fn check_times(actual: impl Iterator<Item = f64>, expected: &[f64]) {
    let times: Vec<_> = actual.collect();
    assert_eq!(times.len(), expected.len(), "{times:?} vs {expected:?}");
    for (at, &reference) in times.into_iter().zip(expected) {
        near(at, reference);
    }
}
#[test]
fn s001_shoulder_stops_once_on_contact_and_keeps_its_short_slide() {
    for (dir, bag, end) in [(1, true, 460.), (-1, true, 357.), (1, false, 357.)] {
        let mut s = session(1, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(570.);
        let r = s.report();
        assert_eq!(r.actor[0], 613. + 12. * dir as f64);
        near(r.end[0].0, end);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if bag && dir > 0 { &[61.] } else { &[] },
        );
        assert_eq!(r.hits.len(), r.contacts.len());
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s001_held_direction_switches_to_the_long_slide_on_entry_only() {
    for forward in [true, false] {
        let mut s = session(1, 0, 1, true);
        if forward {
            s.input("right", true);
        }
        tap(&mut s, "A");
        s.advance(60.);
        s.input("right", !forward);
        s.advance(369.);
        let x = s.world().actor().pose.x;
        let dx = x - 613.;
        // The forward sample starts while walking. Isolate the slide from
        // the approach by measuring from the exact input position.
        assert_eq!(dx, if forward { 215. } else { 12. });
        s.advance(100.);
        let r = s.report();
        near(r.end[0].0, 460.);
        check_times(r.contacts.iter().map(|v| v.0), &[64.]);
    }
}

#[test]
fn s002_crouch_retains_entry_momentum_and_can_be_cancelled_or_counter() {
    for (key, end) in [("X", 901.), ("jump", 463.)] {
        let mut s = session(2, 0, 1, true);
        s.input("right", true);
        tap(&mut s, "A");
        s.advance(45.);
        s.input("right", false);
        s.advance(415.);
        tap(&mut s, key);
        s.advance(1650.);
        let r = s.report();
        assert_eq!(r.actor[0], 633.);
        assert_eq!(r.motions.len(), if key == "X" { 2 } else { 1 });
        near(r.end[0].0, end);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if key == "X" { &[526.] } else { &[] },
        );
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
    for (running, dx) in [(false, 0.), (true, 82.)] {
        let mut s = session(2, 0, 1, false);
        if running {
            tap(&mut s, "right");
            s.input("right", true);
        }
        tap(&mut s, "A");
        s.input("right", false);
        s.advance(2200.);
        let r = s.report();
        near(r.end[0].0, 2001.);
        assert_eq!(r.actor[0], 613. + dx);
        assert!(r.contacts.is_empty());
    }
}

#[test]
fn s004_shatter_registers_the_sub_hit_only_on_contact_and_excludes_the_first_bag() {
    for (dir, bag) in [(1, true), (1, false), (-1, true)] {
        let mut s = session(4, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1200.);
        let r = s.report();
        let hit = dir > 0 && bag;
        assert!(r.motions[0].1.ends_with("/crashlowkick_body_95.ani"));
        near(r.end[0].0, if hit { 408. } else { 209. });
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[111.] } else { &[] },
        );
        assert_eq!(r.hits.len(), usize::from(hit));
        assert_eq!(r.objects.len(), usize::from(hit));
        if hit {
            assert_eq!(r.objects[0].1, 26803);
            near(r.objects[0].0, 111.);
            near(r.removals[0].0, 913.);
        }
        assert!(s.world().objects().is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s005_uppercut_slides_before_the_fourth_frame_without_advancing_during_hit_stop() {
    for (dir, bag) in [(1, true), (1, false), (-1, true)] {
        let mut s = session(5, 0, dir, bag);
        tap(&mut s, "A");
        let hit = dir > 0 && bag;
        s.advance(234.);
        let dx = (s.world().actor().pose.x - 613.) * dir as f64;
        if hit {
            assert_eq!(dx, 0.);
        } else {
            assert!((43. ..=55.).contains(&dx), "{dx}");
        }
        s.advance(350.);
        let r = s.report();
        near(r.end[0].0, if hit { 482. } else { 371. });
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[125.] } else { &[] },
        );
        assert_eq!(r.actor[0], 613. + 156. * dir as f64);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s006_low_kick_always_raises_dust_but_only_hits_create_floor_smoke() {
    for (dir, bag) in [(1, true), (1, false), (-1, true)] {
        let mut s = session(6, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1400.);
        let r = s.report();
        let hit = dir > 0 && bag;
        near(r.end[0].0, if hit { 281. } else { 197. });
        assert_eq!(r.effects.len(), if hit { 2 } else { 1 });
        assert!(r.effects[0].1.ends_with("_dust.ani"));
        near(r.effects[0].0, 79.);
        assert_eq!(r.objects.len(), usize::from(hit));
        assert_eq!(r.hits.len(), usize::from(hit));
        if hit {
            assert!(r.effects[1].1.ends_with("_floorsmoke_00.ani"));
            assert_eq!(r.objects[0].1, 26802);
            near(r.objects[0].0, 79.);
            near(r.removals[0].0, 521.);
            check_times(r.releases.iter().map(|v| v.0), &[855., 1199.]);
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s008_decoy_ring_uses_cast_speed_including_when_selected_from_the_bar() {
    for (base, dir, bag) in [(8, 1, true), (1, -1, true), (1, 1, false)] {
        let mut s = session(base, 0, dir, bag);
        if base != 8 {
            assert!(s.select(SkillKey::new(1, 2, 8), 0));
        }
        tap(&mut s, "A");
        s.advance(155.);
        let r = s.report();
        assert_eq!(r.summons.len(), 10);
        for &(time, id) in &r.summons {
            assert_eq!(id, 914);
            near(time, 134.);
        }
        assert!((r.motions[0].2 - 1.508).abs() < 0.001);
        let poses: Vec<_> = s
            .world()
            .objects()
            .iter()
            .map(|o| {
                let p = o.track.pose;
                ((p.x - 613.) as i32 * dir, p.y as i32, p.dir)
            })
            .collect();
        let ring = [
            (120, 255),
            (97, 275),
            (37, 288),
            (-37, 288),
            (-97, 275),
            (-120, 255),
            (-97, 235),
            (-37, 222),
            (37, 222),
            (97, 235),
        ];
        assert_eq!(poses, ring.map(|(dx, y)| (dx, y, dir)));
        s.advance(600.);
        near(s.report().end[0].0, 467.);
        assert!(s.report().hits.is_empty());
    }
}

#[test]
fn s009_suplex_checks_the_fixed_target_without_throwing_or_paying_damage() {
    for (dir, bag) in [(1, true), (1, false), (-1, true)] {
        let mut s = session(9, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(550.);
        let r = s.report();
        let touched = dir > 0 && bag;
        check_times(
            r.contacts.iter().map(|v| v.0),
            if touched { &[6.] } else { &[] },
        );
        check_times(r.releases.iter().map(|v| v.0), &[141.]);
        near(r.end[0].0, if touched { 384. } else { 300. });
        assert_eq!(r.motions.len(), 1);
        assert!(r.effects[0].1.ends_with("/grabtry_00.ani"));
        assert!(r.hits.is_empty() && r.objects.is_empty() && r.missing.is_empty());
        assert!(
            s.world()
                .targets()
                .iter()
                .all(|t| !t.statuses.contains_key("grab"))
        );
    }
}

#[test]
fn s012_orb_flies_through_the_last_fifth_of_its_range_and_exits_at_the_left_wall() {
    for (dir, bag, removed) in [(1, true, 452.), (-1, true, 1042.), (1, false, 1492.)] {
        let mut s = session(12, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(200.);
        let p = s.world().objects()[0].track.pose;
        if dir == 1 && bag {
            assert_eq!((p.x, p.z), (713., 62.));
        } else {
            assert_eq!(p.z, 63.);
        }
        s.advance(1200.);
        if !bag {
            let t = &s.world().objects()[0].track;
            assert!(!t.hidden);
            assert!((t.pose.x - 1195.).abs() <= 7., "{}", t.pose.x);
        }
        s.advance(300.);
        let r = s.report();
        near(r.end[0].0, 667.);
        assert_eq!(r.objects.len(), 1);
        near(r.objects[0].0, 172.);
        assert_eq!(r.objects[0].1, 21002);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if dir == 1 && bag { &[176.] } else { &[] },
        );
        check_times(r.removals.iter().map(|v| v.0), &[removed]);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s013_sand_hit_stop_extends_only_the_sand() {
    for (dir, bag) in [(1, true), (1, false), (-1, true)] {
        let mut s = session(13, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(310.);
        assert!(s.world().active().is_none());
        let p = s.world().objects()[0].track.pose;
        assert_eq!((p.x, p.z), (613. + 65. * dir as f64, 50.));
        s.advance(400.);
        let r = s.report();
        let hit = dir > 0 && bag;
        near(r.end[0].0, 270.);
        check_times(r.motions.iter().map(|v| v.0), &[0., 91.]);
        assert_eq!(r.objects[0].1, 21004);
        check_times(r.objects.iter().map(|v| v.0), &[133.]);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[138.] } else { &[] },
        );
        check_times(
            r.removals.iter().map(|v| v.0),
            if hit { &[521.] } else { &[501.] },
        );
        assert_eq!(r.hits.len(), usize::from(hit));
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s017_stomp_keeps_the_jump_arc_and_requires_a_new_press_for_the_second_kick() {
    let mut grounded = session(17, 0, 1, true);
    assert!(!grounded.input("A", true));
    assert!(grounded.report().costs.is_empty());
    for (dir, bag, at, repeat, hits, end) in [
        (1, true, 220., 0., &[283.][..], 1253.),
        (1, true, 430., 0., &[492.][..], 1523.),
        (-1, true, 220., 0., &[][..], 1103.),
        (1, false, 220., 0., &[][..], 1103.),
        (1, true, 220., 520., &[281., 841.][..], 1889.),
        (1, false, 220., 700., &[][..], 1098.),
    ] {
        let mut s = session(17, 0, dir, bag);
        tap(&mut s, "jump");
        s.advance(at);
        let before = s.world().actor().pose.z;
        assert!(
            (before - if at == 220. { 78. } else { 153. }).abs() <= 7.,
            "{before}"
        );
        assert!(s.input("A", true));
        if repeat > 0. {
            s.input("A", false);
            s.advance(repeat - at);
            tap(&mut s, "A");
        }
        s.advance(2300.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1);
        assert!(
            r.refused.is_empty() && r.missing.is_empty(),
            "{:?}",
            r.refused
        );
        assert_eq!(r.end.len(), 2);
        check_times(r.contacts.iter().map(|v| v.0), hits);
        assert_eq!(r.hits.len(), hits.len());
        assert!((r.end[1].0 - end).abs() < 20., "{:?} vs {end}", r.end);
        assert_eq!(r.actor[2], 0.);
        assert!(s.world().cooldown(17) > 0.);
    }
}
#[test]
fn s017_demo_jumps_before_stomping_and_lands_after_two_hits() {
    let mut s = Session::new(
        crate::media(),
        Scenario::new(SkillKey::new(1, 2, 17), 0).unwrap(),
    )
    .unwrap();
    s.replay();
    let r = s.report();
    assert!(r.refused.is_empty(), "{:?}", r.refused);
    assert_eq!(r.begin.iter().map(|v| v.1).collect::<Vec<_>>(), [0, 17]);
    assert_eq!(r.hits.len(), 2);
    assert_eq!(r.actor[2], 0.);
    assert!(s.world().active().is_none());
}

#[test]
fn s017_tapping_from_rising_fist_does_not_queue_an_extra_rebound() {
    let mut s = session(17, 0, 1, true);
    tap(&mut s, "linked");
    s.advance(78.);
    tap(&mut s, "A");
    s.advance(1800.);
    let r = s.report();
    assert_eq!(r.begin.len(), 2);
    near(r.begin[1].0, 235.);
    check_times(r.contacts.iter().map(|v| v.0), &[234., 291.]);
    assert_eq!(r.hits.len(), 2);
    near(r.end[1].0, 1250.);
    assert_eq!(r.actor[2], 0.);
}

#[test]
fn s019_inch_punch_wave_size_and_timing_depend_on_vp_and_contact() {
    for variant in [0, 1] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(19, variant, dir, bag);
            tap(&mut s, "A");
            s.advance(160.);
            let hit = dir > 0 && bag;
            if hit {
                let t = &s.world().objects()[0].track;
                let p = t.pose;
                assert_eq!(
                    (p.x, p.y, p.z),
                    if variant == 1 {
                        (717., 254., 53.)
                    } else {
                        (702., 254., 46.)
                    }
                );
            }
            s.advance(1400.);
            let r = s.report();
            assert_eq!(r.actor[0], 613. + dir as f64);
            near(r.end[0].0, if hit { 736. } else { 236. });
            assert_eq!(r.hits.len(), usize::from(hit));
            assert_eq!(r.objects.len(), usize::from(hit));
            if hit {
                near(r.contacts[0].0, 35.);
                assert_eq!(r.objects[0].1, 21009);
                near(r.removals[0].0, if variant == 1 { 936. } else { 1293. });
            } else if variant == 1 {
                assert!(s.world().cooldown(19) <= 500.);
            }
            assert!(r.missing.is_empty());
        }
    }
}
#[test]
fn s019_focus_has_no_punch_damage_and_cast_layers_precede_the_stun_check() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(19, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(40.);
        assert!(!s.world().has("concentration"));
        assert_eq!(s.world().effects().len(), 2);
        s.advance(850.);
        let r = s.report();
        check_times(r.effects.iter().map(|v| v.0), &[1., 1.]);
        check_times(r.releases.iter().map(|v| v.0), &[768., 768.]);
        check_times(
            r.contacts.iter().map(|v| v.0),
            if bag { &[56.] } else { &[] },
        );
        near(r.end[0].0, if bag { 372. } else { 362. });
        assert_eq!(r.actor[0], 613.);
        assert!(r.objects.is_empty() && r.hits.is_empty() && r.missing.is_empty());
        assert_eq!(s.world().var("focus"), 1.);
        assert!(s.world().has("concentration"));
    }
}

#[test]
fn s020_armor_applies_after_frame_seven_and_never_on_interrupt() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(20, 0, dir, bag);
        s.input("A", true);
        s.advance(430.);
        assert!(!s.world().has("superArmor"));
        assert_eq!(s.world().active().unwrap().frame, 7);
        check_times(s.report().effects.iter().map(|v| v.0), &[5., 291.]);
        s.advance(320.);
        s.input("A", false);
        let r = s.report();
        assert_eq!(r.begin.len(), 1);
        near(r.end[0].0, 466.);
        assert!(s.world().has("superArmor"));
        assert!(s.world().effects().is_empty() && r.hits.is_empty() && r.missing.is_empty());
        s.reset();
        tap(&mut s, "A");
        s.advance(210.);
        tap(&mut s, "interrupt");
        s.advance(500.);
        assert!(!s.world().has("superArmor"));
        assert!(s.world().effects().is_empty());
    }
}

#[test]
fn s028_shadow_kick_resolves_only_the_wave_after_the_last_contact() {
    for (v, dir, bag, x, end, hits) in [
        (0, 1, true, 784., 992., &[28., 147., 217., 436.][..]),
        (0, -1, true, 422., 692., &[31., 155.][..]),
        (0, 1, false, 804., 667., &[][..]),
        (1, 1, true, 658., 703., &[137.][..]),
        (2, 1, true, 679., 991., &[29., 150., 218., 435.][..]),
        (2, -1, true, 547., 945., &[33., 153., 472.][..]),
        (2, 1, false, 684., 667., &[][..]),
    ] {
        let mut s = session(28, v, dir, bag);
        tap(&mut s, "A");
        s.advance(1500.);
        let r = s.report();
        let wave = bag && (dir > 0 || v == 2);
        assert_eq!(r.hits.len(), hits.len(), "{v}/{dir} {:?}", r.hits);
        check_times(r.hits.iter().map(|v| v.0), hits);
        assert_eq!(r.objects.len(), usize::from(wave));
        if wave {
            let start = if v == 1 {
                129.
            } else if dir < 0 {
                384.
            } else {
                429.
            };
            assert_eq!(r.objects[0].1, 26572);
            near(r.objects[0].0, start);
            near(r.removals[0].0, start + 568.);
        }
        near(r.end[0].0, end);
        assert!((r.actor[0] - x).abs() <= 3., "{v} {dir} {:?}", r.actor);
        assert_eq!(r.actor[2], 0.);
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
    for (dir, bag) in [(-1, true), (1, false)] {
        let mut s = session(28, 1, dir, bag);
        assert!(!s.input("A", true));
        assert!(s.report().costs.is_empty());
    }
}

#[test]
fn s028_steering_is_sampled_at_takeoff_but_does_not_cancel_vp1_landing() {
    for (v, button, expected) in [
        (0, "left", 613.),
        (0, "right", 901.),
        (2, "left", 613.),
        (2, "right", 848.),
        (1, "left", 652.),
        (1, "right", 665.),
    ] {
        let mut s = session(28, v, 1, true);
        tap(&mut s, "A");
        s.advance(80.);
        s.input(button, true);
        s.advance(650.);
        s.input(button, false);
        s.advance(650.);
        let r = s.report();
        assert!(
            (r.actor[0] - expected).abs() < 5.,
            "{v} {button} {:?}",
            r.actor
        );
        assert_eq!(r.hits.len(), if v == 1 { 1 } else { 4 });
    }
}

#[test]
fn s037_power_fist_cast_speed_does_not_carry_over_to_the_first_basic_attack() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(37, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(290.);
        assert!(!s.world().has("powerFist"));
        s.advance(870.);
        let r = s.report();
        near(r.end[0].0, 334.);
        assert!(r.contacts.is_empty() && s.world().has("powerFist"));
        assert!((r.motions[0].2 - 1.93).abs() < 0.001);
        if dir == 1 && bag {
            tap(&mut s, "X");
            s.advance(650.);
            let r = s.report();
            assert!((r.motions[1].2 - 1.678).abs() < 0.001);
            check_times(r.contacts.iter().map(|v| v.0), &[1223.]);
            near(r.end[1].0, 1478.);
            assert_eq!(r.hits.len(), 1);
        }
        s.reset();
        assert!(!s.world().has("powerFist"));
    }
}

#[test]
fn s046_front_kick_only_uses_the_long_slide_if_moving_on_entry() {
    for (dir, bag, forward) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(46, 0, dir, bag);
        if forward {
            s.input("right", true);
        }
        s.input("A", true);
        s.advance(60.);
        s.input("right", false);
        s.advance(680.);
        let r = s.report();
        let hit = dir > 0 && bag;
        assert_eq!(r.begin.len(), 1);
        near(r.end[0].0, if hit { 392. } else { 312. });
        check_times(
            r.contacts.iter().map(|v| v.0),
            if hit { &[41.] } else { &[] },
        );
        assert_eq!(
            r.actor[0],
            613. + dir as f64 * if forward { 121. } else { 30. }
        );
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s047_tiger_strike_reserves_the_last_two_hits_for_kick_and_blast() {
    for (v, dir, bag, count, x, blast, end) in [
        (0, 1, true, 17, 677., 1017., 1534.),
        (0, -1, true, 0, 550., 892., 1264.),
        (0, 1, false, 0, 676., 896., 1262.),
        (1, 1, true, 22, 688., 1210., 1728.),
        (1, -1, true, 0, 538., 1120., 1491.),
        (1, 1, false, 0, 688., 1124., 1491.),
        (2, 1, true, 12, 665., 832., 1352.),
        (2, -1, true, 0, 561., 664., 1033.),
        (2, 1, false, 0, 665., 670., 1037.),
    ] {
        let mut s = session(47, v, dir, bag);
        tap(&mut s, "A");
        s.advance(2600.);
        let r = s.report();
        assert_eq!(r.hits.len(), count, "{v} {:?}", r.hits);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 25643);
        if count > 0 {
            near(r.hits[0].0, 94.);
            near(r.hits[count - 2].0, r.objects[0].0);
            assert!(r.hits[count - 1].0 > r.objects[0].0);
        }
        assert!((r.objects[0].0 - blast).abs() < 20., "{v} {:?}", r.objects);
        assert!((r.end[0].0 - end).abs() < 20., "{v} {:?}", r.end);
        assert!((r.actor[0] - x).abs() <= 3., "{v} {:?}", r.actor);
        near(
            r.removals[0].0 - r.objects[0].0,
            if count == 0 { 866. } else { 916. },
        );
        assert!(s.world().objects().is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s047_talisman_can_accelerate_the_finish_or_skip_punches_with_jump() {
    for (key, presses, hits, spawn, end) in [
        ("X", &[165., 290., 415., 540., 665.][..], 22, 1022., 1374.),
        ("X", &[220., 445.][..], 22, 1041., 1391.),
        ("jump", &[275.][..], 6, 393., 917.),
        ("jump", &[525.][..], 11, 642., 1167.),
    ] {
        let mut s = session(47, 1, 1, true);
        tap(&mut s, "A");
        let mut previous = 0.;
        for &at in presses {
            s.advance(at - previous);
            tap(&mut s, key);
            previous = at;
        }
        s.advance(2200.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.hits.len(), hits, "{key} {presses:?} {:?}", r.hits);
        assert!(
            (r.objects[0].0 - spawn).abs() < 20.,
            "{presses:?} {:?} {:?}",
            r.objects,
            r.hits
        );
        assert!(
            (r.end[0].0 - end).abs() < 20.,
            "{key} {presses:?} {:?}",
            r.end
        );
    }
}

#[test]
fn s047_only_tracking_punches_allow_vertical_steering() {
    for v in 0..3 {
        let mut s = session(47, v, 1, true);
        s.input("up", true);
        tap(&mut s, "A");
        s.advance(255.);
        s.input("up", false);
        s.advance(2100.);
        let r = s.report();
        assert!(
            (r.actor[1] - if v == 1 { 240. } else { 255. }).abs() <= 2.,
            "{v} {:?}",
            r.actor
        );
        assert_eq!(r.hits.len(), [17, 22, 12][v as usize]);
    }
}

#[test]
fn s048_final_heaven_only_the_confirmed_blast_freezes_and_hits() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(48, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(2210.);
        assert_eq!(s.world().objects().len(), usize::from(bag));
        s.advance(700.);
        let r = s.report();
        assert_eq!(
            r.objects.iter().map(|v| v.1).collect::<Vec<_>>(),
            [26573, if bag { 26574 } else { 26576 }]
        );
        check_times(
            r.objects.iter().map(|v| v.0),
            if bag { &[133., 1600.] } else { &[133., 1468.] },
        );
        check_times(
            r.removals.iter().map(|v| v.0),
            if bag {
                &[1792., 2560.]
            } else {
                &[1791., 1833.]
            },
        );
        check_times(r.hits.iter().map(|v| v.0), if bag { &[1609.] } else { &[] });
        near(r.end[0].0, if bag { 2588. } else { 2458. });
        assert!(
            s.world()
                .targets()
                .iter()
                .all(|t| !t.statuses.contains_key("overpower"))
        );
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
}

#[test]
fn s058_whirlwind_keeps_both_winds_during_spin_and_can_cancel_during_hit_stop() {
    for (dir, bag, jump, cancel, x, end, hits) in [
        (1, true, false, 0., 933., 1355., &[9., 278., 549.][..]),
        (-1, true, false, 0., 294., 1191., &[8.][..]),
        (1, false, false, 0., 931., 1109., &[][..]),
        (1, true, false, 275., 696., 627., &[8., 277.][..]),
        (1, true, true, 0., 931., 1694., &[230., 499., 771.][..]),
        (1, true, true, 640., 720., 1105., &[230., 502.][..]),
        (1, false, true, 0., 931., 1445., &[][..]),
    ] {
        let mut s = session(58, 0, dir, bag);
        let at = if jump { 220. } else { 0. };
        if jump {
            tap(&mut s, "jump");
            s.advance(at);
        }
        tap(&mut s, "A");
        if cancel > 0. {
            s.advance(cancel - at);
            let at_cancel = s.world().now();
            tap(&mut s, "jump");
            assert!(s.world().effects().is_empty());
            assert!(
                s.report()
                    .releases
                    .iter()
                    .all(|(time, _)| *time == at_cancel)
            );
        } else {
            s.advance(650.);
            assert_eq!(s.world().effects().len(), 2);
        }
        s.advance(1800.);
        let r = s.report();
        assert_eq!(r.releases.len(), 2);
        // Manual input is dispatched at the previous world update.
        assert_eq!(r.hits.len(), hits.len());
        for (hit, &expected) in r.hits.iter().zip(hits) {
            assert!((hit.0 - expected).abs() < 19.5, "{:?} vs {hits:?}", r.hits);
        }
        let finish = r.end.last().unwrap().0;
        assert!(
            (finish - end).abs() < 23.,
            "{dir}/{bag}/{jump}/{cancel} {finish} vs {end}"
        );
        assert!(
            (r.actor[0] - x).abs() <= 5.,
            "{dir}/{bag}/{jump}/{cancel} {:?}",
            r.actor
        );
        assert_eq!(r.actor[2], 0.);
        assert!(s.world().effects().is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s058_vertical_steering_pauses_during_each_contact() {
    // Dispatch the 510 ms release and 520 ms cancel on separate updates.
    let mut scene = session(58, 0, 1, true).scene().clone();
    scene.options["stepMs"] = 4.166667.into();
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.input("down", true);
    tap(&mut s, "A");
    s.advance(510.);
    s.input("down", false);
    s.advance(10.);
    tap(&mut s, "jump");
    s.advance(720.);
    let r = s.report();
    assert!((r.actor[1] - 285.).abs() <= 2., "{:?}", r.actor);
    // The two observed final X positions were 764 and 766.
    assert!((760. ..=770.).contains(&r.actor[0]), "{:?}", r.actor);
    near(r.end[0].0, 870.);
    assert_eq!(r.hits.len(), 2);
}

#[test]
fn s068_dance_recoils_between_targets_except_for_alternating_vp2_kicks() {
    for (v, hits, end, fx) in [
        (
            0,
            &[42., 313., 466., 617., 776., 927., 1079.][..],
            1199.,
            37,
        ),
        (
            1,
            &[41., 305., 467., 620., 778., 938., 1095., 1245., 1407.][..],
            1535.,
            49,
        ),
        (
            2,
            &[42., 179., 261., 340., 422., 509., 593., 672., 744.][..],
            815.,
            17,
        ),
    ] {
        let mut s = session(68, v, 1, true);
        tap(&mut s, "A");
        if v == 2 {
            s.advance(220.);
            assert_eq!(s.world().actor().pose.x, 823.);
            assert_eq!(s.world().actor().pose.dir, -1);
            s.advance(80.);
            assert_eq!(s.world().actor().pose.x, 603.);
            assert_eq!(s.world().actor().pose.dir, 1);
        }
        s.advance(2400.);
        let r = s.report();
        assert_eq!(r.hits.len(), hits.len());
        for (actual, expected) in r.hits.iter().zip(hits) {
            assert!((actual.0 - expected).abs() < 20., "{v} {:?}", r.hits);
        }
        assert!((r.end[0].0 - end).abs() < 20., "{v} {:?}", r.end);
        assert_eq!(r.actor[0], if v == 2 { 603. } else { 649. });
        assert_eq!(r.effects.len(), fx);
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.contains("speedline"))
                .count(),
            [12, 16, 0][v as usize]
        );
        assert!(s.world().effects().is_empty() && r.missing.is_empty());
        for (dir, bag) in [(-1, true), (1, false)] {
            let mut s = session(68, v, dir, bag);
            tap(&mut s, "A");
            s.advance(600.);
            let r = s.report();
            assert!(r.hits.is_empty() && r.effects.is_empty());
            near(r.end[0].0, 317.);
            assert_eq!(r.actor[0], 613.);
        }
    }
}

#[test]
fn s071_shock_wave_and_held_cast_leave_the_release_timer_intact() {
    for (dir, bag, end, count) in [
        (1, true, 10527., 54),
        (-1, true, 10476., 52),
        (1, false, 10476., 52),
    ] {
        let mut s = session(71, 0, dir, bag);
        assert!(s.input("A", true));
        s.advance(720.);
        s.input("A", false);
        s.advance(10600.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 21022);
        if bag {
            near(r.contacts[0].0, 158.);
            near(r.removals[0].0, 411.);
        }
        near(r.motions[2].0, 9559.);
        near(r.end[0].0, end);
        assert_eq!(r.effects.len(), count);
        assert_eq!(r.hits.len(), usize::from(dir > 0 && bag));
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s071_rapid_x_speeds_up_wind_only_and_recast_releases_the_kick() {
    for (rapid, release, hit, end, count) in [
        (false, 628., 825., 1596., 11),
        (false, 1478., 1678., 2447., 15),
        (true, 1478., 1676., 2450., 23),
        (true, 0., 9750., 10525., 149),
    ] {
        let mut scene = session(71, 0, 1, true).scene().clone();
        scene.options["stepMs"] = 4.166667.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        let mut now = 0.;
        if rapid {
            for at in [480., 630., 780., 930.] {
                s.advance(at - now);
                now = at;
                let rate = s.world().active().unwrap().rate;
                assert!((rate - if at < 900. { 1.558 } else { 3.895 }).abs() < 0.001);
                tap(&mut s, "X");
            }
        }
        if release > 0. {
            s.advance(release - now);
            tap(&mut s, "A");
        }
        s.advance(10800.);
        let r = s.report();
        check_times(r.hits.iter().map(|h| h.0), &[hit]);
        near(r.end[0].0, end);
        if rapid {
            let first_wind = r.effects[5].0;
            let accelerated = r.effects[8].0;
            assert!((500. ..=509.).contains(&(accelerated - first_wind)));
            check_times(
                r.effects[5..12].iter().map(|e| e.0),
                &[362., 567., 772., 866., 902., 962., 1026.],
            );
        }
        assert_eq!(
            r.effects.len(),
            count,
            "{rapid} {release} {:?}",
            r.effects.iter().map(|e| e.0).take(20).collect::<Vec<_>>()
        );
        assert!((r.motions[2].2 - 1.558).abs() < 0.001);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s080_crushing_fist_only_creates_the_wave_on_the_first_contact() {
    for (dir, bag, end) in [(1, true, 411.), (-1, true, 329.), (1, false, 329.)] {
        let mut s = session(80, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(80.);
        if dir > 0 && bag {
            s.input("left", true);
        }
        s.advance(300.);
        s.input("left", false);
        s.advance(200.);
        let r = s.report();
        near(r.end[0].0, end);
        assert_eq!(r.actor[0], 613. + dir as f64 * 8.);
        assert_eq!(r.effects.len(), 3);
        let hit = dir > 0 && bag;
        assert_eq!(r.hits.len(), usize::from(hit));
        assert_eq!(r.objects.len(), usize::from(hit));
        if hit {
            assert_eq!(r.objects[0].1, 109122683);
            near(r.objects[0].0, 50.);
            near(r.removals[0].0, 340.);
        }
        assert!(r.missing.is_empty());
    }
}
#[test]
fn s080_crushing_fist_samples_the_lane_and_forward_slide_before_the_stop() {
    for (key, dx, dy) in [("right", 483., 0.), ("up", 8., -43.), ("down", 8., 43.)] {
        let mut s = session(80, 0, 1, true);
        s.input(key, true);
        tap(&mut s, "A");
        s.advance(255.);
        s.input(key, false);
        s.advance(340.);
        let r = s.report();
        assert_eq!(r.hits.len(), 1);
        near(r.end[0].0, 411.);
        assert_eq!(&r.actor[..2], &[613. + dx, 255. + dy], "{key}");
    }
}

#[test]
fn s082_beat_drive_recovers_after_eight_kicks_or_finishes_after_two_loops() {
    for (v, hits, end, miss, fx, wave) in [
        (
            0,
            &[
                234., 282., 334., 388., 443., 494., 551., 603., 655., 709., 764., 818., 868., 922.,
                977., 1030., 1264.,
            ][..],
            1618.,
            1420.,
            0,
            1259.,
        ),
        (
            1,
            &[233., 264., 296., 327., 359., 389., 422., 456.][..],
            714.,
            614.,
            0,
            0.,
        ),
        (
            2,
            &[
                231., 285., 343., 399., 456., 511., 576., 629., 682., 740., 800., 857., 912., 969.,
                1028., 1083., 1356.,
            ][..],
            1710.,
            1517.,
            47,
            1352.,
        ),
    ] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(82, v, dir, bag);
            tap(&mut s, "A");
            s.advance(3000.);
            let r = s.report();
            let front = dir == 1 && bag;
            near(r.motions[1].0, 226.);
            near(r.end[0].0, if front { end } else { miss });
            if front {
                assert_eq!(r.hits.len(), hits.len());
                for (h, expected) in r.hits.iter().zip(hits) {
                    assert!((h.0 - expected).abs() < 19.5, "{v} {:?}", r.hits);
                }
            } else {
                assert_eq!(r.hits.len(), usize::from(bag && v != 1));
            }
            if v == 1 {
                assert!((r.motions[1].2 - 3.356).abs() < 0.001);
                assert!(r.motions[2].1.ends_with("randomkick_talisman_end.ani"));
                assert!(r.objects.is_empty());
            } else {
                assert_eq!(r.objects.len(), 1);
                assert_eq!(r.objects[0].1, 109121918);
                if front {
                    near(r.objects[0].0, wave);
                }
                assert!((r.removals[0].0 - r.objects[0].0 - 853.).abs() < 20.);
            }
            assert_eq!(r.effects.len(), if !front && v == 2 { 31 } else { fx });
            assert!(r.missing.is_empty());
        }
    }
}
#[test]
fn s082_beat_drive_steering_and_forward_finish_are_independent() {
    for (v, x, y) in [(0, 813., 262.), (1, 613., 260.), (2, 760., 259.)] {
        let mut s = session(82, v, 1, true);
        tap(&mut s, "A");
        s.advance(155.);
        s.input("down", true);
        s.advance(350.);
        s.input("down", false);
        s.advance(130.);
        s.input("right", true);
        s.advance(if v == 1 { 45. } else { 880. });
        s.input("right", false);
        s.advance(900.);
        let r = s.report();
        assert!(
            (r.actor[0] - x).abs() < 7. && (r.actor[1] - y).abs() < 2.,
            "{v} {:?}",
            r.actor
        );
        assert_eq!(r.hits.len(), if v == 1 { 8 } else { 17 });
    }
}

#[test]
fn s082_vp1_recast_only_skips_ready_while_kicking() {
    for (at, ok) in [(350., true), (586., false)] {
        let mut s = session(82, 1, 1, true);
        tap(&mut s, "A");
        s.advance(at);
        assert_eq!(s.input("A", true), ok);
        s.input("A", false);
        s.advance(1400.);
        let r = s.report();
        assert_eq!(
            r.motions
                .iter()
                .filter(|m| m.1.ends_with("randomkickready.ani"))
                .count(),
            1
        );
        assert_eq!(
            r.motions
                .iter()
                .filter(|m| m.1.ends_with("randomkickloop.ani"))
                .count(),
            if ok { 2 } else { 1 }
        );
        assert!(
            r.motions
                .last()
                .unwrap()
                .1
                .ends_with("randomkick_talisman_end.ani")
        );
    }
}

#[test]
fn s083_high_rise_doubles_the_apex_without_speeding_up_the_four_punches() {
    for v in [0, 1] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(83, v, dir, bag);
            tap(&mut s, "A");
            s.advance(if bag { 760. } else { 430. });
            assert_eq!(s.world().actor().pose.z, if v == 0 { 100. } else { 200. });
            s.advance(1100.);
            let r = s.report();
            near(r.motions[1].0, 224.);
            assert!((r.motions[1].2 - 2.365).abs() < 0.001);
            assert_eq!(r.objects[0].1, 26807);
            near(r.objects[0].0, if bag { 777. } else { 450. });
            near(r.end[0].0, if bag { 976. } else { 649. });
            near(r.removals[0].0, if bag { 1264. } else { 941. });
            check_times(
                r.hits.iter().map(|v| v.0),
                if bag {
                    &[230., 340., 457., 572., 785.]
                } else {
                    &[]
                },
            );
            assert_eq!(r.effects.len(), 5);
            assert_eq!(r.actor[2], 0.);
            assert!(r.missing.is_empty());
        }
    }
}
#[test]
fn s083_ground_blast_freezes_only_on_fist_contact_and_only_the_storm_deals_damage() {
    for (dir, bag, end) in [(1, true, 577.), (-1, true, 496.), (1, false, 500.)] {
        let mut s = session(83, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(310.);
        assert_eq!(s.world().actor().pose.z, 0.);
        s.advance(760.);
        let r = s.report();
        assert_eq!(r.objects[0].1, 109128460);
        near(r.objects[0].0, 153.);
        near(r.removals[0].0, 820.);
        near(r.end[0].0, end);
        assert_eq!(
            r.contacts.len(),
            if !bag {
                0
            } else if dir > 0 {
                5
            } else {
                4
            }
        );
        check_times(
            r.hits.iter().map(|v| v.0),
            if bag { &[157., 254., 353., 452.] } else { &[] },
        );
        assert_eq!(r.effects.len(), 1);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s084_dash_crosses_the_bag_and_accepts_an_early_or_late_follow_up() {
    for (dir, bag, second, hold, at, x) in [
        (1, true, 460., false, 530., 876.),
        (1, true, 335., false, 530., 875.),
        (1, true, 460., true, 530., 875.),
        (-1, true, 460., false, 465., 350.),
        (1, false, 460., false, 463., 875.),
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
        s.advance(second - 205.);
        assert!(s.input("X", true));
        if !hold {
            s.input("X", false);
        }
        s.advance(590. - second);
        s.input(key, false);
        s.advance(800.);
        let r = s.report();
        assert_eq!(r.begin.len(), 2);
        near(r.begin[1].0, at);
        near(r.end[1].0, at + 238.);
        assert_eq!(r.hits.len(), usize::from(dir > 0 && bag));
        assert!((r.actor[0] - x).abs() < 6., "{:?}", r.actor);
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s084_demo_runs_before_x_while_a_standing_cast_is_refused() {
    let mut idle = session(84, 0, 1, true);
    assert!(!idle.input("A", true));
    assert!(idle.report().costs.is_empty());
    let mut demo = Session::new(
        crate::media(),
        Scenario::new(SkillKey::new(1, 2, 84), 0).unwrap(),
    )
    .unwrap();
    demo.play_to(1500.);
    let r = demo.report();
    assert_eq!(r.begin.iter().map(|b| b.1).collect::<Vec<_>>(), [174, 84]);
    assert!(r.refused.is_empty() && r.missing.is_empty());
}

#[test]
fn s086_earth_break_stops_its_wave_without_delaying_the_landing() {
    for (dir, bag, lane) in [
        (1, true, 0),
        (-1, true, 0),
        (1, false, 0),
        (1, true, -1),
        (1, true, 1),
    ] {
        let mut s = session(86, 0, dir, bag);
        if lane != 0 {
            s.input(if lane == 1 { "down" } else { "up" }, true);
        }
        tap(&mut s, "A");
        s.advance(185.);
        assert!((s.world().actor().pose.z - 100.).abs() < 4.);
        s.input("up", false);
        s.input("down", false);
        s.advance(880.);
        let r = s.report();
        let hit = dir > 0 && bag;
        assert_eq!(r.hits.len(), usize::from(hit));
        near(r.motions[1].0, 321.);
        near(r.end[0].0, 583.);
        near(r.objects[0].0, 328.);
        if hit {
            near(r.hits[0].0, 334.);
        }
        near(r.removals[0].0, if hit { 838. } else { 788. });
        assert_eq!(r.effects.len(), 3);
        assert_eq!(
            &r.actor[..3],
            &[613. + 150. * dir as f64, 255. + 50. * lane as f64, 0.]
        );
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s102_heavy_punch_and_its_wave_never_pay_the_same_target_twice() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(102, v, dir, bag);
            tap(&mut s, "A");
            s.advance(1450.);
            let r = s.report();
            let direct = dir == 1 && bag;
            let wave = direct || v == 1;
            let impact = if v == 2 { 66. } else { 259. };
            let dx = if v == 1 {
                40.
            } else if direct {
                42.
            } else {
                47.
            };
            assert!((r.actor[0] - 613. - dir as f64 * dx).abs() <= 2.);
            near(
                r.end[0].0,
                if v == 2 { 300. } else { 494. } + if direct { 500. } else { 0. },
            );
            assert_eq!(r.hits.len(), usize::from(bag && wave));
            if let Some(hit) = r.hits.first() {
                near(hit.0, impact);
                assert_eq!(hit.2, if direct { "attack1" } else { "attack1_sub" });
            }
            assert_eq!(r.objects.len(), usize::from(wave));
            if wave {
                assert_eq!(r.objects[0].1, 26806);
                near(r.objects[0].0, impact);
                near(
                    r.removals[0].0,
                    impact + 965. + if !direct && bag { 50. } else { 0. },
                );
            }
            assert_eq!(r.effects.len(), if wave { 1 } else { 2 });
            assert!(
                r.missing
                    .iter()
                    .all(|(_, kind, key)| kind == "voice" && key == "DASH_PUNCH_EX_WOOSH"),
                "{:?}",
                r.missing
            );
        }
    }
}

#[test]
fn s102_upward_slide_and_vp2_early_link_use_different_punch_speeds() {
    for v in 0..=2 {
        let mut s = session(102, v, 1, true);
        s.input("up", true);
        tap(&mut s, "A");
        s.advance(255.);
        s.input("up", false);
        s.advance(900.);
        let r = s.report();
        assert_eq!(r.hits.len(), 1);
        assert!((r.actor[1] - 225.).abs() <= 2., "{v} {:?}", r.actor);
    }
    let mut scene = session(102, 2, 1, true).scene().clone();
    scene.options["stepMs"] = 4.166667.into();
    let mut s = Session::new(crate::media(), scene).unwrap();
    tap(&mut s, "A");
    s.advance(26.);
    tap(&mut s, "linked");
    s.advance(1100.);
    let r = s.report();
    assert_eq!(r.begin[1].1, 80);
    assert_eq!(r.hits.len(), 1);
    near(r.hits[0].0, 71.);
    near(r.end[1].0, 439.);
    assert!((r.actor[0] - 628.).abs() < 5., "{:?}", r.actor);
    assert_eq!(r.objects[0].1, 109122683);
}

#[test]
fn s103_only_forward_vp2_steps_behind_the_target() {
    for (v, dir, bag, end, x, hits) in [
        (0, 1, true, 1142., 613., &[54., 273., 436., 690.][..]),
        (0, -1, true, 896., 613., &[55.]),
        (0, 1, false, 816., 613., &[]),
        (1, 1, true, 1118., 613., &[270., 431., 669.]),
        (1, -1, true, 1118., 613., &[297., 429., 665.]),
        (1, 1, false, 874., 613., &[]),
        (2, 1, true, 751., 627., &[51., 364.]),
        (2, -1, true, 674., 452., &[53.]),
        (2, 1, false, 591., 774., &[]),
    ] {
        let mut s = session(103, v, dir, bag);
        tap(&mut s, "A");
        s.advance(1800.);
        let r = s.report();
        near(r.end[0].0, end);
        check_times(r.hits.iter().map(|h| h.0), hits);
        assert!((r.actor[0] - x).abs() <= 5.);
        assert_eq!(r.motions.len(), 2);
        assert_eq!(r.effects.len(), [0, 2, 4][v as usize]);
        assert_eq!(
            r.objects.len(),
            hits.len().saturating_sub(usize::from(v != 1))
        );
        if !r.objects.is_empty() {
            assert_eq!(r.objects.last().unwrap().1, 26495);
            near(
                r.removals.last().unwrap().0,
                r.objects.last().unwrap().0 + 850.,
            );
        }
        assert!(r.missing.is_empty());
    }
}
#[test]
fn s103_forward_at_the_finish_moves_the_actor_without_advancing_the_sweep() {
    for v in 0..=2 {
        let mut s = session(103, v, 1, true);
        s.input("right", true);
        s.advance(65.);
        let origin = s.world().actor().pose.x;
        tap(&mut s, "A");
        s.advance(290.);
        assert_eq!(s.world().actor().pose.x, origin);
        s.advance(465.);
        s.input("right", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.motions.len(), if v == 2 { 3 } else { 2 });
        assert_eq!(r.hits.len(), [4, 3, 2][v as usize]);
        assert_eq!(s.world().actor().pose.dir, if v == 2 { -1 } else { 1 });
        let dx = r.actor[0] - origin;
        assert!((dx - [67., 68., 138.][v as usize]).abs() <= 5., "{v} {dx}");
        if v == 2 {
            assert_eq!(r.effects.len(), 6);
            near(r.hits[1].0, 505.);
            near(r.end[0].0, 898.);
        }
    }
}

#[test]
fn s123_lightning_shift_retargets_the_bag_without_accumulating_hit_stop_rounding() {
    for dir in [-1, 1] {
        let mut s = session(123, 0, dir, true);
        tap(&mut s, "A");
        let mut prev = 0.;
        for (at, x, z) in [
            (90., 643., 0.),
            (530., 783., 0.),
            (1020., 643., 50.),
            (1620., 783., 0.),
        ] {
            s.advance(at - prev);
            let p = s.world().actor().pose;
            assert_eq!((p.x, p.z), (x, z));
            prev = at;
        }
        s.advance(1400.);
        let r = s.report();
        check_times(
            r.hits.iter().map(|h| h.0),
            &[9., 248., 489., 733., 978., 1252., 1562., 1898.],
        );
        check_times(
            r.removals.iter().map(|h| h.0),
            &[373., 614., 855., 1101., 1385., 1619., 1996., 2657.],
        );
        near(r.end[0].0, 2693.);
        assert_eq!(r.objects.len(), 8);
        assert!(r.objects[..7].iter().all(|o| o.1 == 109064737));
        assert_eq!(r.objects[7].1, 109064738);
        assert_eq!(&r.actor[..3], &[783., 256., 0.]);
        assert!((19..=20).contains(&r.effects.len()));
        assert!(r.missing.is_empty());
    }
    let mut s = session(123, 0, 1, false);
    assert!(!s.input("A", true));
    assert_eq!(s.report().refused[0].1, "noTarget");
    assert!(s.report().objects.is_empty() && s.report().costs.is_empty());
}

#[test]
fn s124_descent_faces_right_and_returns_to_the_original_facing_after_five_waves() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(124, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1250.);
        assert_eq!(s.world().actor().pose.dir, dir);
        s.advance(1550.);
        let p = s.world().actor().pose;
        assert_eq!((p.x, p.z, p.dir), (if bag { 713. } else { 613. }, 3000., 1));
        s.advance(3100.);
        let r = s.report();
        check_times(r.motions.iter().map(|m| m.0), &[0., 1022., 2655.]);
        check_times(
            r.objects.iter().map(|o| o.0),
            &[484., 1454., 1996., 4037., 4935.],
        );
        check_times(
            r.removals.iter().map(|o| o.0),
            &[809., 1780., 2322., 4363., 5260.],
        );
        check_times(
            r.hits.iter().map(|h| h.0),
            if bag {
                &[488., 1460., 2001., 4042., 4939.]
            } else {
                &[]
            },
        );
        near(r.end[0].0, 5717.);
        assert_eq!(r.effects.len(), 8);
        assert_eq!(s.world().actor().pose.dir, dir);
        assert_eq!(s.world().actor().pose.z, 0.);
        assert!(s.world().objects().is_empty() && r.missing.is_empty());
        assert!(
            s.world()
                .targets()
                .iter()
                .all(|t| !t.statuses.contains_key("overpower"))
        );
    }
}

#[test]
fn s124_a_second_awakening_opener_only_blocks_the_linked_variant() {
    for v in [0, 1] {
        let mut s = session(124, v, 1, true);
        if v == 0 {
            s.input("down", true);
        }
        tap(&mut s, "linked");
        s.input("down", false);
        s.advance(10000.);
        assert!(s.world().cooldown(48) > 0.);
        assert_eq!(s.input("A", true), v == 0);
        s.input("A", false);
        if v == 0 {
            s.advance(6000.);
            assert_eq!(s.report().hits.len(), 6);
            assert!(s.world().cooldown(71) > 0.);
        }
    }
}
