//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(2, 1, id), variant).unwrap();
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
fn r003_windmill_pauses_only_on_contact_and_steers_through_recovery() {
    for (dir, bag, drift) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(3, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(65.);
        if drift {
            s.input("right", true);
        }
        s.advance(22.);
        if bag {
            assert_eq!(s.world().active().unwrap().frame, 0);
        }
        s.advance(398.);
        if drift {
            s.input("right", false);
        }
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if bag { &[7., 167.] } else { &[] },
        );
        near(r.end[0].0, if bag { 433. } else { 241. });
        assert!(
            (r.actor[0] - if drift { 729. } else { 613. }).abs() < 7.,
            "{:?}",
            r.actor
        );
    }
}
#[test]
fn r003_windmill_cancels_the_dash_attack_during_its_contact_stop() {
    let mut s = session(3, 0, 1, true);
    s.input("right", true);
    s.advance(40.);
    s.input("right", false);
    s.advance(44.);
    s.input("right", true);
    s.advance(104.);
    tap(&mut s, "X");
    s.advance(60.);
    assert!(!s.input("A", true));
    s.input("A", false);
    s.advance(172.);
    tap(&mut s, "A");
    s.advance(244.);
    s.input("right", false);
    s.advance(340.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[346., 435., 591.]);
    near(r.end.last().unwrap().0, 858.);
    near(r.actor[0], 689.);
}
#[test]
fn r003_deadly_approach_can_turn_back_into_windmill_on_landing() {
    let mut s = session(3, 0, 1, true);
    assert!(s.press_skill(SkillKey::new(2, 1, 258), 0));
    s.input("A", false);
    s.advance(888.);
    assert!(
        s.press_skill(SkillKey::new(2, 1, 3), 0),
        "{:?}",
        s.report().refused
    );
    s.input("A", false);
    s.advance(660.);
    let r = s.report();
    near(r.actor[0], 940.);
    assert_eq!(s.world().actor().pose.dir, 1);
    assert_eq!(r.contacts.len(), 3);
    near(r.end.last().unwrap().0, 1120.);
}

#[test]
fn r004_knee_only_freezes_the_striking_frame_on_a_hit() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(4, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(250.);
        let hit = dir == 1 && bag;
        assert_eq!(s.world().active().unwrap().frame, if hit { 1 } else { 2 });
        s.advance(420.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[127.] } else { &[] },
        );
        near(r.end[0].0, if hit { 523. } else { 371. });
        assert_eq!(r.actor[0], 613.);
    }
}

#[test]
fn r005_headshot_demo_uses_western_fire_and_delays_the_bullet_only_after_contact() {
    let scene = Scenario::new(SkillKey::new(2, 1, 5), 0).unwrap();
    let mut demo = Session::new(crate::media(), scene).unwrap();
    demo.replay();
    check_times(demo.report().contacts.iter().map(|c| c.0), &[43., 315.]);
    for (dir, bag) in [(-1, true), (1, true), (-1, false), (1, false)] {
        let mut s = session(5, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1400.);
        let r = s.report();
        let hit = dir < 0 && bag;
        assert_eq!(r.begin, [(0., 20)]);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 109064100);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[43., 315.] } else { &[] },
        );
        near(r.objects[0].0, if hit { 310. } else { 238. });
        near(r.removals[0].0, if hit { 1276. } else { 1204. });
        near(r.end[0].0, if hit { 548. } else { 476. });
        assert_eq!(s.world().actor().pose.dir, -dir);
    }
}

#[test]
fn r006_punisher_checks_the_reach_but_only_the_floor_object_hits() {
    for (dir, bag, impact, end, release) in [
        (1, true, 544., 758., 1012.),
        (-1, true, 493., 710., 965.),
        (1, false, 0., 713., 914.),
    ] {
        let mut s = session(6, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 25231);
        near(r.objects[0].0, if bag && dir == 1 { 538. } else { 489. });
        let times = if bag { vec![impact] } else { vec![] };
        check_times(r.contacts.iter().map(|c| c.0), &times);
        near(r.removals[0].0, release);
        near(r.end[0].0, end);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn r007_mach_kick_freezes_on_hit_and_cancels_lift_shot_before_its_projectile() {
    for (lead, dir, bag, at, end) in [
        (0, 1, true, 0., 343.),
        (0, -1, true, 0., 220.),
        (0, 1, false, 0., 220.),
        (47, 1, true, 188., 518.),
        (47, 1, false, 115., 325.),
        (258, 1, true, 888., 1101.),
    ] {
        let mut s = session(7, 0, dir, bag);
        if lead == 0 {
            tap(&mut s, "A");
        } else {
            assert!(s.press_skill(SkillKey::new(2, 1, lead), 0));
            s.input("A", false);
            s.advance(at);
            assert!(
                s.press_skill(SkillKey::new(2, 1, 7), 0),
                "{lead}/{bag}: {:?}",
                s.report().refused
            );
            s.input("A", false);
        }
        s.advance(880.);
        let r = s.report();
        let times: &[f64] = match (lead, bag, dir) {
            (0, true, 1) => &[50.],
            (47, true, _) => &[31., 236.],
            (258, _, _) => &[310., 427., 547.],
            _ => &[],
        };
        check_times(r.contacts.iter().map(|c| c.0), times);
        near(r.end.last().unwrap().0, end);
        if lead == 47 {
            assert!(r.objects.is_empty());
        }
        if lead == 258 {
            assert_eq!(s.world().actor().pose.dir, 1);
        }
    }
}

#[test]
fn r009_wild_shot_has_one_thirty_round_clock_across_all_body_changes() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(9, v, dir, bag);
            tap(&mut s, "A");
            s.advance(3800.);
            let r = s.report();
            let fast = v == 1;
            let times: Vec<_> = if bag {
                (0..30)
                    .map(|i| {
                        if fast {
                            9. + 27. * i as f64
                        } else {
                            5. + 102.7 * i as f64
                        }
                    })
                    .collect()
            } else {
                vec![]
            };
            check_times(r.contacts.iter().map(|c| c.0), &times);
            let end = r.end[0].0;
            let range = if fast { 788.0..=905.0 } else { 2970.0..=3340.0 };
            assert!(range.contains(&end), "{v} {end}");
            assert!(r.motions.len() >= 8);
            assert_eq!(r.costs.len(), 1);
            assert_eq!(r.actor[0], 613.);
            assert_eq!(s.world().actor().pose.dir, dir);
        }
    }
}
#[test]
fn r009_a_jump_stops_the_barrage_and_only_repeated_shots_accelerate_it() {
    for v in 0..3 {
        for (stop, slow, fast) in [(275., 3, 11), (535., 6, 20)] {
            let mut s = session(9, v, 1, true);
            tap(&mut s, "A");
            tap(&mut s, "X");
            s.advance(stop);
            tap(&mut s, "jump");
            s.advance(1000.);
            let r = s.report();
            assert_eq!(
                r.contacts.len(),
                if v == 1 { fast } else { slow },
                "{v} {stop} {:?}",
                r.contacts
            );
            near(r.end[0].0, stop);
        }
        let mut s = session(9, v, 1, true);
        tap(&mut s, "A");
        for _ in 0..6 {
            tap(&mut s, "X");
            s.advance(130.);
        }
        s.advance(650.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 30, "{v} {:?}", r.contacts);
        near(r.contacts[29].0, if v == 1 { 793. } else { 953. });
        assert_eq!(r.costs.len(), 1);
    }
}

#[test]
fn r009_changing_the_pose_sequence_does_not_change_the_round_count() {
    for seed in [1, 17, 87, 20261220] {
        for v in [0, 1, 2] {
            let mut scene = Scenario::new(SkillKey::new(2, 1, 9), v).unwrap();
            scene.options["seed"] = seed.into();
            let mut s = Session::new(crate::media(), scene).unwrap();
            s.replay();
            let r = s.report();
            assert_eq!(r.contacts.len(), 30, "{seed} {v}");
            assert_eq!(r.end.len(), 1);
            assert!(
                r.refused.is_empty() && r.missing.is_empty(),
                "{:?} {:?}",
                r.refused,
                r.missing
            );
            assert!(r.motions.windows(2).all(|w| w[0].1 != w[1].1));
            let muzzle_count = r
                .effects
                .iter()
                .filter(|e| e.1.ends_with("/randomshootfire.ani"))
                .count();
            assert_eq!(muzzle_count, 2 * r.motions.len());
        }
    }
}

#[test]
fn r009_long_start_accepts_the_third_x_before_the_pose_changes() {
    for seed in 1..100 {
        let mut scene = session(9, 2, 1, true).scene().clone();
        scene.options["seed"] = seed.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        if !s.report().motions[0].1.ends_with("_2.ani") {
            continue;
        }
        for _ in 0..6 {
            tap(&mut s, "X");
            s.advance(130.);
        }
        s.advance(500.);
        let r = s.report();
        assert!(r.motions[1].2 > 6.3);
        assert_eq!(r.contacts.len(), 30);
        near(r.contacts[29].0, 1009.);
        return;
    }
    panic!("no long opening pose");
}

#[test]
fn r009_continued_x_after_vp1_recovery_starts_two_independent_pistol_shots() {
    let mut s = session(9, 1, 1, true);
    tap(&mut s, "A");
    for _ in 0..12 {
        s.input("X", true);
        s.input("X", false);
        s.advance(130.);
    }
    s.advance(600.);
    let r = s.report();
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    check_times(
        r.contacts.iter().skip(30).map(|c| c.0),
        &[952., 1111., 1470., 1628.],
    );
    assert_eq!(r.costs.len(), 1);
    assert_eq!(r.objects.len(), 2);
    assert!(r.objects.iter().all(|o| o.1 == 22001));
    assert_eq!(r.end.len(), 3);
}

#[test]
fn r010_bullet_guard_without_an_incoming_shot_stays_in_place_for_half_a_second() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(10, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(40.);
        let guard = s.world().active().unwrap();
        assert!(guard.stage.motion.ends_with("/bulletguard.ani"));
        assert_eq!(guard.frame, 0);
        s.advance(50.);
        assert_eq!(s.world().active().unwrap().frame, 1);
        s.advance(455.);
        let r = s.report();
        assert_eq!(r.end.len(), 1);
        near(r.end[0].0, 501.);
        assert_eq!(r.actor[..3], [613., 255., 0.]);
        assert_eq!(s.world().actor().pose.dir, dir);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn r012_short_gatling_keeps_sixteen_rounds_with_one_x_or_none() {
    for (dir, bag, x) in [
        (1, true, false),
        (1, true, true),
        (-1, true, false),
        (1, false, false),
    ] {
        let mut s = session(12, 0, dir, bag);
        tap(&mut s, "A");
        if x {
            tap(&mut s, "X");
        }
        s.advance(1950.);
        let r = s.report();
        assert!(
            r.missing.is_empty() && r.refused.is_empty(),
            "{:?}",
            r.missing
        );
        check_times(
            r.objects.iter().map(|o| o.0),
            &(0..16)
                .map(|i| 121. + 66. * f64::from(i))
                .collect::<Vec<_>>(),
        );
        assert!(r.objects.iter().all(|o| o.1 == 22200));
        assert_eq!(r.removals.len(), 16);
        near(r.end[0].0, 1420.);
        if dir == 1 && bag {
            assert!((12..=16).contains(&r.contacts.len()), "{:?}", r.contacts);
            near(r.contacts[0].0, 57.);
        } else {
            assert!(r.contacts.is_empty());
        }
    }
}
#[test]
fn r012_gatling_extended_fire_aim_changes_and_overheat() {
    for high_ms in [0., 1300., 3980.] {
        let mut s = session(12, 0, 1, true);
        tap(&mut s, "A");
        if high_ms > 0. {
            s.input("up", true);
        }
        for _ in 0..10 {
            tap(&mut s, "X");
            s.advance(130.);
        }
        if high_ms == 1300. {
            s.input("up", false);
        }
        s.advance(1450.);
        let r = s.report();
        assert!(
            r.missing.is_empty() && r.refused.is_empty(),
            "{:?} {:?}",
            r.missing,
            r.refused
        );
        assert_eq!(r.objects.len(), 30);
        let count = if high_ms == 0. {
            0
        } else if high_ms == 1300. {
            19
        } else {
            30
        };
        for (i, o) in r.objects.iter().enumerate() {
            near(o.0, 121. + 66. * i as f64);
            assert_eq!(
                o.1,
                if i < count { 22202 } else { 22200 },
                "{high_ms} {i} {o:?} {:?}",
                r.motions
            );
        }
        if count > 0 {
            assert!(
                r.motions
                    .iter()
                    .any(|m| m.1.ends_with("/gatlingupready.ani"))
            );
            assert!(
                r.motions
                    .iter()
                    .any(|m| m.1.ends_with("/gatlingupshoot.ani"))
            );
        }
        if count == 30 {
            assert_eq!(r.contacts.len(), 31);
        } else {
            assert!((22..=31).contains(&r.contacts.len()), "{:?}", r.contacts);
        }
        near(r.end[0].0, 2717.);
        s.advance(500.);
        assert!(s.world().objects().is_empty());
    }
}
#[test]
fn r012_jump_cuts_fire_after_seven_rounds_and_shortens_overheat() {
    let mut s = session(12, 0, 1, true);
    tap(&mut s, "A");
    for _ in 0..4 {
        tap(&mut s, "X");
        s.advance(130.);
    }
    s.advance(5.);
    tap(&mut s, "jump");
    s.advance(950.);
    let r = s.report();
    assert_eq!(r.objects.len(), 7);
    near(r.end[0].0, 651.);
    assert_eq!(r.removals.len(), 7);
}

#[test]
fn r012_continuing_to_tap_x_after_overheat_switches_to_the_revolver() {
    let mut s = session(12, 0, 1, true);
    tap(&mut s, "A");
    for _ in 0..31 {
        s.input("X", true);
        s.input("X", false);
        s.advance(130.);
    }
    s.advance(500.);
    let r = s.report();
    assert_eq!(r.objects.len(), 33);
    assert!(r.objects[..30].iter().all(|o| o.1 == 22200));
    assert!(r.objects[30..].iter().all(|o| o.1 == 22001));
    check_times(r.objects[30..].iter().map(|o| o.0), &[2926., 3446., 3964.]);
    assert_eq!(r.costs.len(), 1);
    assert_eq!(r.end.len(), 4);
    assert!(r.missing.is_empty());
}

#[test]
fn r013_holding_x_does_not_extend_the_flame_or_recast_after_recovery() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(13, 0, dir, bag);
        tap(&mut s, "A");
        s.input("X", true);
        s.advance(1250.);
        s.input("X", false);
        let r = s.report();
        assert_eq!(r.begin.len(), 1);
        near(r.end[0].0, 187.);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22201);
        near(r.objects[0].0, 184.);
        assert_eq!(r.removals.len(), 1);
        near(r.removals[0].0, 913.);
        let end = r
            .effects
            .iter()
            .find(|fx| fx.1.ends_with("/fire_end.ani"))
            .unwrap();
        near(end.0, 551.);
        if dir == 1 && bag {
            check_times(r.contacts.iter().map(|c| c.0), &[89.]);
        } else {
            assert!(r.contacts.is_empty());
        }
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn r013_flamethrower_cancels_the_revolver_after_the_body_hit() {
    let mut s = session(13, 0, 1, true);
    tap(&mut s, "X");
    s.advance(145.);
    tap(&mut s, "A");
    s.advance(1100.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[36., 240.]);
    assert_eq!(r.end.len(), 2);
    assert_eq!(r.end[0].2, "chain");
    near(r.end[1].0, 335.);
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.objects[0].1, 22201);
    assert_eq!(r.costs.len(), 1);
}
#[test]
fn r013_repeated_x_after_flames_registers_three_new_shots() {
    let mut s = session(13, 0, 1, true);
    tap(&mut s, "A");
    for _ in 0..13 {
        s.input("X", true);
        s.input("X", false);
        s.advance(100.);
    }
    s.advance(800.);
    let r = s.report();
    check_times(
        r.contacts.iter().map(|c| c.0),
        &[85., 242., 405., 741., 905., 1241., 1400.],
    );
    assert_eq!(
        r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
        [22201, 22001, 22001, 22001]
    );
    assert_eq!(r.costs.len(), 1);
}

#[test]
fn r014_bbq_only_stops_the_knee_on_contact_and_never_grabs_the_fixed_bag() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let hit = dir == 1 && bag;
        let mut s = session(14, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(205.);
        let t = s.world().active().unwrap();
        assert_eq!(t.frame, if hit { 1 } else { 2 });
        assert_eq!(t.freeze > 0., hit);
        s.advance(395.);
        let r = s.report();
        assert_eq!(r.motions.len(), 1);
        assert!(r.objects.is_empty());
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[126.] } else { &[] },
        );
        near(r.end[0].0, if hit { 522. } else { 371. });
        assert_eq!(r.actor[..3], [613., 255., 0.]);
    }
}

#[test]
fn r015_all_demos_empty_the_magazine_and_release_every_shot() {
    for v in 0..3 {
        let scene = Scenario::new(SkillKey::new(2, 1, 15), v).unwrap();
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert!(
            r.refused.is_empty() && r.missing.is_empty(),
            "{v} {:?} {:?}",
            r.refused,
            r.missing
        );
        assert_eq!(r.end.len(), 1, "{v} {:?}", r.end);
        near(r.end[0].0, if v == 1 { 2250. } else { 3042. });
        assert_eq!(r.objects.len(), 45);
        assert!(
            r.objects
                .iter()
                .all(|o| o.1 == if v == 1 { 109128844 } else { 22001 })
        );
        assert_eq!(r.removals.len(), 45);
        assert_eq!(r.contacts.len(), 45, "{v} {:?}", r.contacts);
        assert_eq!(
            r.effects
                .iter()
                .filter(|fx| fx.1.ends_with("/reducerevolverdelayup.ani"))
                .count(),
            45
        );
        assert_eq!(r.costs.len(), 1);
    }
}
#[test]
fn r015_manual_stance_waits_for_x_and_a_short_burst_changes_hand() {
    for v in [0, 2] {
        let mut s = session(15, v, 1, true);
        tap(&mut s, "A");
        tap(&mut s, "X");
        s.advance(5250.);
        assert!(s.world().active().is_some() && s.report().objects.is_empty());
        tap(&mut s, "X");
        s.advance(259.);
        assert!(
            s.world()
                .active()
                .unwrap()
                .stage
                .motion
                .ends_with("/walkshootleftstay.ani")
        );
        tap(&mut s, "jump");
        s.advance(500.);
        let r = s.report();
        check_times(r.contacts.iter().map(|c| c.0), &[5305., 5355.]);
        near(r.end[0].0, 5512.);
    }
}
#[test]
fn r015_turning_in_motion_redirects_the_second_bullet_without_reversing_travel() {
    for v in 0..3 {
        let mut s = session(15, v, 1, true);
        tap(&mut s, "A");
        s.input("right", true);
        let mut last = 0.;
        for (t, key) in [
            (80., "X"),
            (210., "X"),
            (340., "X"),
            (470., "X"),
            (555., "linked"),
            (655., "X"),
            (785., "X"),
            (915., "X"),
            (980., "release"),
            (1045., "X"),
            (1175., "X"),
            (1480., "jump"),
        ] {
            s.advance(t - last);
            if key == "release" {
                s.input("right", false);
            } else {
                tap(&mut s, key);
            }
            last = t;
        }
        s.advance(810.);
        let r = s.report();
        assert_eq!(r.objects.len(), if v == 1 { 30 } else { 18 });
        assert_eq!(
            r.contacts.len(),
            if v == 1 { 25 } else { 13 },
            "{v} {:?}",
            r.contacts
        );
        assert!((r.actor[0] - 1009.).abs() < 4.);
        assert_eq!(s.world().actor().pose.dir, -1);
        near(r.end[0].0, 1484.);
        assert!(
            r.motions
                .iter()
                .any(|m| m.1.ends_with("/walkshootreadyback.ani"))
        );
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn r015_manual_shots_follow_the_turn_and_vp2_travels_faster_in_an_empty_room() {
    for v in [0, 2] {
        let mut s = session(15, v, -1, false);
        tap(&mut s, "A");
        s.input("right", true);
        s.advance(45.);
        s.input("right", false);
        s.advance(505.);
        tap(&mut s, "X");
        s.advance(190.);
        tap(&mut s, "X");
        s.advance(190.);
        tap(&mut s, "X");
        s.advance(140.);
        let p = s.world().objects()[0].track.pose;
        let x = s.world().actor().pose.x;
        assert_eq!(s.world().actor().pose.dir, 1);
        assert!((x - 633.).abs() < 4.);
        let dx = p.x - (x + 80.);
        let nominal = if v == 2 { 630. } else { 420. };
        assert!((dx - nominal).abs() < 17., "{v} {dx}");
        s.advance(490.);
        tap(&mut s, "jump");
        s.advance(220.);
        let r = s.report();
        assert!(r.contacts.is_empty());
        check_times(
            r.objects.iter().map(|o| o.0),
            &[604., 653., 790., 841., 980., 1033.],
        );
        near(r.end[0].0, 1563.);
        assert_eq!(r.removals.len(), 6);
    }
}

#[test]
fn r015_vp1_automatic_shots_cross_the_lane_and_can_cancel_an_opener() {
    let mut s = session(15, 1, 1, true);
    tap(&mut s, "A");
    s.input("up", true);
    s.advance(255.);
    s.input("up", false);
    s.advance(2060.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 3, "{:?}", r.contacts);
    assert!((r.actor[1] - 172.).abs() < 4.);
    let mut s = session(15, 1, 1, true);
    tap(&mut s, "X");
    s.advance(122.);
    tap(&mut s, "A");
    tap(&mut s, "jump");
    s.advance(2690.);
    let r = s.report();
    assert_eq!(r.end[0].2, "chain");
    near(r.end[1].0, 2377.);
    assert_eq!(r.contacts.len(), 46);
    assert_eq!(r.objects.len(), 45);
    assert!(r.objects.iter().all(|o| o.1 == 109128844));
}
#[test]
fn r015_cancelling_with_jump_keeps_only_the_rounds_already_fired() {
    for v in 0..3 {
        let mut s = session(15, v, 1, true);
        tap(&mut s, "A");
        tap(&mut s, "X");
        s.advance(185.);
        tap(&mut s, "X");
        s.advance(245.);
        tap(&mut s, "jump");
        s.advance(680.);
        let r = s.report();
        assert_eq!(r.objects.len(), if v == 1 { 9 } else { 2 });
        near(r.end[0].0, 434.);
        assert_eq!(r.objects.len(), r.removals.len());
    }
}

#[test]
fn r020_western_fire_replaces_the_low_shot_after_the_close_hit() {
    let mut s = session(20, 0, 1, true);
    tap(&mut s, "X");
    s.advance(48.);
    s.input("down", true);
    s.advance(132.);
    assert!(
        s.world()
            .active()
            .unwrap()
            .stage
            .motion
            .ends_with("/attack1shootdown.ani")
    );
    tap(&mut s, "A");
    s.advance(408.);
    s.input("down", false);
    s.advance(960.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[36.]);
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.objects[0].1, 109064100);
    near(r.objects[0].0, 421.);
    near(r.removals[0].0, 1386.);
    assert_eq!(r.end[0].2, "chain");
    near(r.end[1].0, 658.);
    assert_eq!(s.world().actor().pose.dir, -1);
    assert_eq!(r.costs.len(), 1);
    assert!(r.missing.is_empty());
}

#[test]
fn r020_a_revolver_bullet_already_fired_cannot_be_replaced() {
    let mut s = session(20, 0, 1, true);
    tap(&mut s, "X");
    s.advance(48.);
    s.input("down", true);
    s.advance(172.);
    assert!(!s.input("A", true));
    s.input("A", false);
    s.input("down", false);
    s.advance(450.);
    let r = s.report();
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.objects[0].1, 22002);
    assert_eq!(r.end.len(), 1);
}

#[test]
fn r027_land_runner_tracks_from_either_side_after_the_actor_recovers() {
    for dir in [1, -1] {
        for seed in [1, 17, 87, 20261220] {
            let mut scene = session(27, 0, dir, true).scene().clone();
            scene.options["seed"] = seed.into();
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(260.);
            assert!(s.world().active().is_none());
            let rx = &s.world().objects()[0].track;
            assert_eq!(rx.object, Some(60002));
            assert_eq!(rx.from.x, 613. + f64::from(dir) * 30.);
            s.input("left", true);
            s.advance(2100.);
            s.input("left", false);
            let r = s.report();
            assert!(r.actor[0] < 450.);
            near(r.end[0].0, 254.);
            assert_eq!(r.summons.len(), 1);
            near(r.summons[0].0, 251.);
            assert_eq!(r.summons[0].1, 60002);
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, 22214);
            let at = r.objects[0].0;
            let observed = if dir == 1 {
                [703., 1202.]
            } else {
                [1173., 1702.]
            };
            assert!(observed.iter().any(|&v| (v - at).abs() < 20.), "{dir} {at}");
            check_times(r.contacts.iter().map(|c| c.0), &[at + 4.]);
            assert_eq!(r.removals.len(), 2);
            assert!(r.missing.is_empty() && s.world().objects().is_empty());
        }
    }
}
#[test]
fn r027_empty_room_runs_out_the_seven_second_fuse_instead_of_faking_a_hit() {
    let mut s = session(27, 0, 1, false);
    tap(&mut s, "A");
    s.advance(2700.);
    assert!(s.report().objects.is_empty());
    s.advance(4650.);
    let r = s.report();
    near(r.objects[0].0, 7253.);
    let p = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(22214))
        .unwrap()
        .track
        .pose;
    assert!((p.x - 1120.).abs() < 2., "{p:?}");
    assert_eq!(p.z, 30.);
    s.advance(460.);
    assert!(s.report().contacts.is_empty());
    assert!(s.world().objects().is_empty());
}

#[test]
fn r030_silver_bullet_only_adds_light_damage_to_a_confirmed_pistol_hit() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(30, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1120.);
        assert!(s.world().has("silverBullet"));
        assert!(s.report().contacts.is_empty() && s.report().objects.is_empty());
        for _ in 0..14 {
            s.input("X", true);
            s.input("X", false);
            s.advance(145.);
        }
        s.advance(740.);
        let r = s.report();
        near(r.end[0].0, 256.);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(r.objects.iter().filter(|o| o.1 == 22001).count(), 5);
        assert_eq!(s.world().var("silverRounds"), 27.);
        if dir > 0 && bag {
            check_times(
                r.contacts.iter().map(|c| c.0),
                &[
                    1159., 1314., 1321., 1596., 1755., 1763., 2031., 2189., 2196., 2463., 2627.,
                    2635., 2896., 3056., 3064.,
                ],
            );
            assert_eq!(r.objects.len(), 10);
            for pair in r.objects.chunks_exact(2) {
                assert_eq!((pair[0].1, pair[1].1), (22001, 48551));
            }
        } else {
            assert!(r.contacts.is_empty());
            assert_eq!(r.objects.len(), 5);
        }
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn r030_spend_the_last_round_on_discharge_and_replenish_on_recast() {
    let mut s = session(30, 0, 1, true);
    tap(&mut s, "A");
    s.advance(400.);
    for _ in 0..33 {
        tap(&mut s, "X");
        s.advance(505.);
    }
    let r = s.report();
    assert_eq!(r.objects.iter().filter(|o| o.1 == 22001).count(), 33);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 48551).count(), 32);
    assert!(!s.world().has("silverBullet"));
    assert_eq!(s.world().var("silverRounds"), 0.);
    tap(&mut s, "A");
    s.advance(400.);
    assert!(s.world().has("silverBullet"));
    assert_eq!(s.world().var("silverRounds"), 32.);
}

#[test]
fn r033_buffed_jump_fires_once_then_recoils_and_lands_on_frame_thirteen() {
    for (dir, bag) in [(1, true), (1, false), (-1, true)] {
        let mut s = session(33, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1260.);
        assert!(s.world().has("aerialFire"));
        assert!(s.report().objects.is_empty());
        tap(&mut s, "jump");
        s.advance(210.);
        assert!((s.world().actor().pose.z - 66.).abs() < 5.);
        for _ in 0..5 {
            s.input("X", true);
            s.input("X", false);
            s.advance(130.);
        }
        assert_eq!(s.world().active().unwrap().frame, 14);
        s.advance(220.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22003);
        near(r.objects[0].0, 1580.);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if dir == 1 && bag { &[1584.] } else { &[] },
        );
        near(r.end[0].0, 329.);
        near(r.end[1].0, 2194.);
        assert!((r.actor[0] - (613. - 33. * f64::from(dir))).abs() < 3.);
        assert_eq!(r.actor[2], 0.);
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}
#[test]
fn r033_empty_jump_does_not_spend_a_shot_and_the_buff_expires() {
    let mut s = session(33, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1260.);
    tap(&mut s, "jump");
    s.advance(1530.);
    assert!(s.world().active().is_none());
    assert_eq!(s.world().actor().pose.z, 0.);
    assert!(s.report().objects.is_empty());
    s.advance(22700.);
    assert!(!s.world().has("aerialFire"));
}

#[test]
fn r033_after_landing_the_next_x_is_a_ground_shot_from_the_recoil_position() {
    let mut s = session(33, 0, 1, true);
    tap(&mut s, "A");
    s.advance(1260.);
    tap(&mut s, "jump");
    s.advance(210.);
    tap(&mut s, "X");
    s.advance(870.);
    tap(&mut s, "X");
    s.advance(650.);
    let r = s.report();
    assert_eq!(
        r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
        [22003, 22001]
    );
    check_times(r.contacts.iter().map(|c| c.0), &[1587., 2466.]);
    assert_eq!(r.costs.len(), 1);
}

#[test]
fn r037_only_a_hit_freezes_the_slide_and_preserves_the_travel_distance() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(37, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(275.);
        let t = s.world().active().unwrap();
        let hit = dir == 1 && bag;
        assert_eq!(t.freeze > 0., hit);
        s.advance(650.);
        let r = s.report();
        near(r.end[0].0, if hit { 773. } else { 570. });
        assert_eq!(r.actor[0], if dir > 0 { 1063. } else { 196. });
        assert_eq!(r.contacts.len(), usize::from(hit));
        assert_eq!(r.effects.len(), 3);
        near(r.effects[2].0, if hit { 762. } else { 559. });
    }
}
#[test]
fn r037_a_connected_slide_chains_to_windmill_during_or_after_hit_stop() {
    for (at, x, end) in [(310., 622., 745.), (495., 867., 734.), (615., 1001., 850.)] {
        let mut s = session(37, 0, 1, true);
        tap(&mut s, "A");
        s.advance(at);
        tap(&mut s, "X");
        s.advance(640.);
        let r = s.report();
        assert_eq!(r.begin[1].1, 3);
        assert_eq!(r.end[0].2, "chain");
        near(r.end[1].0, end);
        assert!((r.actor[0] - x).abs() < 12., "{at} {:?}", r.actor);
        assert_eq!(r.contacts.len(), if at == 310. { 3 } else { 1 });
    }
    let mut s = session(37, 0, 1, false);
    tap(&mut s, "A");
    s.advance(495.);
    s.input("X", true);
    s.input("X", false);
    s.advance(400.);
    assert_eq!(s.report().begin.len(), 1);
}

#[test]
fn r037_dash_attack_cancel_carries_its_starting_position_into_the_slide() {
    let mut s = session(37, 0, 1, true);
    s.input("right", true);
    s.advance(40.);
    s.input("right", false);
    s.advance(45.);
    s.input("right", true);
    s.advance(105.);
    tap(&mut s, "X");
    s.advance(175.);
    tap(&mut s, "A");
    s.advance(290.);
    s.input("right", false);
    s.advance(700.);
    let r = s.report();
    check_times(r.contacts.iter().map(|c| c.0), &[345., 524.]);
    near(r.end[1].0, 1140.);
    assert!((r.actor[0] - 1113.).abs() < 7., "{:?}", r.actor);
}

#[test]
fn r047_lift_shot_flight_pauses_on_contact_and_ends_at_the_room_edge() {
    for (dir, bag, hit, release) in [
        (1, true, true, 796.),
        (1, false, false, 670.),
        (-1, true, false, 515.),
    ] {
        let mut s = session(47, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(980.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[31., 245.] } else { &[] },
        );
        near(r.end[0].0, if hit { 350. } else { 281. });
        near(r.objects[0].0, if hit { 242. } else { 170. });
        near(r.removals[0].0, release);
        assert_eq!(r.objects.len(), 1);
        assert!(r.missing.is_empty());
    }
}
#[test]
fn r047_landing_followup_turns_back_before_the_muzzle_is_placed() {
    for bag in [true, false] {
        let mut s = session(47, 0, 1, bag);
        assert!(s.press_skill(SkillKey::new(2, 1, 258), 0));
        s.input("A", false);
        s.advance(888.);
        assert!(s.press_skill(SkillKey::new(2, 1, 47), 0));
        s.input("A", false);
        s.advance(800.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if bag { 3 } else { 0 });
        assert_eq!(s.world().actor().pose.dir, 1);
        near(r.end.last().unwrap().0, 1156.);
        near(r.objects.iter().find(|o| o.1 == 22001).unwrap().0, 1040.);
        near(r.removals.iter().find(|o| o.1 == 22001).unwrap().0, 1403.);
    }
}

#[test]
fn r056_grenade_only_hits_on_explosion_and_lands_when_no_target_is_in_its_path() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(56, 0, dir, bag);
        tap(&mut s, "A");
        let air = dir == 1 && bag;
        s.advance(if air { 205. } else { 770. });
        let grenade = &s.world().objects()[0].track;
        let name = if air {
            "/grenadenonebombairdodge.ani"
        } else {
            "/grenadenonebombfloordodge.ani"
        };
        assert!(
            grenade.stage.motion.ends_with(name),
            "{:?}",
            grenade.stage.motion
        );
        assert!(
            (grenade.pose.x
                - if air {
                    671.
                } else {
                    613. + 253. * f64::from(dir)
                })
            .abs()
                < 4.
        );
        assert!((grenade.pose.z - if air { 75. } else { 0. }).abs() < 2.);
        s.advance(830.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 22219);
        near(r.objects[0].0, 55.);
        near(r.end[0].0, 258.);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if air { &[65.] } else { &[] },
        );
        near(r.removals[0].0, if air { 626. } else { 1118. });
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}
#[test]
fn r056_repeat_after_recovery_does_not_inherit_the_first_blast() {
    let mut s = session(56, 0, 1, true);
    tap(&mut s, "A");
    s.advance(5350.);
    tap(&mut s, "A");
    s.advance(850.);
    let r = s.report();
    assert_eq!(r.removals.len(), 2);
    assert_eq!(r.costs.len(), 2);
    check_times(r.contacts.iter().map(|c| c.0), &[65., 5413.]);
}

#[test]
fn r060_death_by_revolver_applies_after_cast_and_adds_no_phantom_projectile() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(60, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(400.);
        assert!(!s.world().has("deathByRevolver"));
        s.advance(730.);
        assert!(s.world().has("deathByRevolver"));
        let before = s.report();
        assert!(before.objects.is_empty() && before.contacts.is_empty());
        near(before.end[0].0, 415.);
        assert_eq!(before.effects.len(), 2);
        for _ in 0..4 {
            s.input("X", true);
            s.input("X", false);
            s.advance(130.);
        }
        s.advance(420.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if dir > 0 && bag { &[1170., 1328.] } else { &[] },
        );
        // Without the 70 ms body stop the fourth X starts a new attack.
        assert_eq!(r.objects.len(), if dir > 0 && bag { 1 } else { 2 });
        assert!(r.objects.iter().all(|o| o.1 == 22001));
        assert_eq!(r.objects.len() + 1, r.begin.len());
        assert_eq!(r.costs.len(), 1);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn r064_scud_genocide_only_accelerates_the_run_receiving_x_and_aims_before_each_shot() {
    let fast: Vec<_> = (0..12).map(|i| (130. * f64::from(i), "X")).collect();
    let mut turn: Vec<_> = (0..6).map(|i| (130. * f64::from(i), "X")).collect();
    turn.push((860., "linked"));
    turn.extend((0..6).map(|i| (955. + 130. * f64::from(i), "X")));
    let mut twice = turn.clone();
    twice.insert(11, (1410., "linked"));
    for (buttons, first, end, contacts, x) in [
        (vec![], 3272., 9300., 98, 713.),
        (fast, 1691., 7717., 98, 713.),
        (turn, 1785., 7795., 33, 513.),
        (twice, 1787., 7805., 81, 713.),
        (
            vec![(0., "linked"), (860., "linked")],
            3259.,
            9265.,
            32,
            513.,
        ),
    ] {
        let mut s = session(64, 0, 1, true);
        tap(&mut s, "A");
        let mut now = 0.;
        for (at, key) in buttons {
            s.advance(at - now);
            tap(&mut s, key);
            now = at;
        }
        s.advance(10100. - now);
        let r = s.report();
        assert!(
            r.missing.is_empty() && r.refused.is_empty(),
            "{:?} {:?}",
            r.missing,
            r.refused
        );
        assert_eq!(r.objects.len(), 95);
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("/reducerevolverdelayup.ani"))
                .count(),
            70
        );
        assert_eq!(
            r.contacts.len(),
            contacts,
            "{first} {:?} {:?} {:?}",
            r.objects[34],
            r.objects[69],
            r.end
        );
        assert!(
            (r.objects[34].0 - first).abs() < 35.,
            "{first} {:?}",
            r.objects[34]
        );
        assert!((r.objects[69].0 - r.objects[35].0 - 2680.).abs() < 36.);
        assert!((r.end[0].0 - end).abs() < 70., "{end} {:?}", r.end);
        assert_eq!(r.actor[0], x);
        assert_eq!(r.costs.len(), 1);
    }
}

#[test]
fn r064_the_air_volley_can_reach_behind_but_the_empty_room_has_no_hits() {
    for (dir, bag) in [(-1, true), (1, false)] {
        let mut s = session(64, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(10100.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if bag { 28 } else { 0 });
        assert_eq!(r.objects.len(), 95);
        assert_eq!(r.objects.len(), r.removals.len());
        assert_eq!(r.actor[0], 613. + 100. * f64::from(dir));
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn r072_multi_headshot_vp_routes_choose_the_gun_without_turning() {
    for (v, at, end, id) in [
        (0, 398., 833., 22001),
        (1, 1266., 1714., 22004),
        (2, 81., 518., 22001),
    ] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(72, v, dir, bag);
            tap(&mut s, "A");
            s.advance(1880.);
            let r = s.report();
            assert_eq!(s.world().actor().pose.dir, dir);
            assert_eq!(r.objects.len(), 1, "{v} {:?}", r.motions);
            assert_eq!(r.objects[0].1, id);
            near(r.objects[0].0, at - 4.);
            if bag && (dir == 1 || v > 0) {
                check_times(r.contacts.iter().map(|c| c.0), &[at]);
            } else {
                assert!(r.contacts.is_empty());
            }
            if v == 2 && dir < 0 {
                assert!(r.motions[0].1.ends_with("shoot1.ani"));
            }
            near(r.end[0].0, end);
        }
    }
}
#[test]
fn r072_direction_edges_repeat_five_shots_without_steering_the_actor() {
    let mut s = session(72, 0, 1, true);
    tap(&mut s, "A");
    let mut last = 0.;
    for (at, key) in [
        (150., "right"),
        (410., "up"),
        (690., "left"),
        (960., "down"),
        (1220., "right"),
        (1450., "right"),
    ] {
        s.advance(at - last);
        s.input(key, true);
        s.advance(68.);
        s.input(key, false);
        last = at + 68.;
    }
    s.advance(400.);
    let r = s.report();
    check_times(
        r.objects.iter().map(|b| b.0),
        &[234., 488., 769., 1041., 1300.],
    );
    check_times(r.contacts.iter().map(|c| c.0), &[237., 1302.]);
    near(r.end[0].0, 1742.);
    assert_eq!(s.world().actor().pose.dir, 1);
    let mut s = session(72, 0, 1, true);
    s.input("up", true);
    tap(&mut s, "A");
    s.advance(255.);
    s.input("up", false);
    s.advance(75.);
    tap(&mut s, "linked");
    s.advance(600.);
    check_times(s.report().contacts.iter().map(|c| c.0), &[398.]);
}
#[test]
fn r072_close_pistol_can_cancel_before_the_round_leaves() {
    for (v, at) in [(0, 525.), (1, 1394.), (2, 209.)] {
        let mut s = session(72, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(1900.);
        let r = s.report();
        check_times(r.contacts.iter().map(|c| c.0), &[38., at]);
        assert_eq!(r.objects.len(), 1);
    }
}

#[test]
fn r104_suppressing_fire_distinguishes_bursts_from_the_five_mobile_rounds() {
    for (v, end, hits) in [
        (
            0,
            2127.,
            &[
                346., 400., 461., 525., 587., 649., 711., 775., 833., 895., 958., 1021., 1084.,
                1145., 1207., 1269., 1329., 1391., 1453., 1515., 1810.,
            ][..],
        ),
        (
            1,
            1635.,
            &[
                267., 307., 354., 404., 453., 499., 546., 595., 642., 692., 742., 788., 834., 882.,
                933., 979., 1029., 1076., 1125., 1171., 1390.,
            ][..],
        ),
        (2, 1585., &[151., 445., 744., 1040., 1380.][..]),
    ] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(104, v, dir, bag);
            tap(&mut s, "A");
            s.advance(2700.);
            let r = s.report();
            check_times(
                r.contacts.iter().map(|c| c.0),
                if dir == 1 && bag { hits } else { &[] },
            );
            assert_eq!(r.objects.len(), if v == 2 { 5 } else { 0 });
            near(r.end[0].0, end);
        }
    }
}
#[test]
fn r104_only_the_loop_accelerates_and_accepts_early_release() {
    for (v, end, last, finish, early, late) in [
        (0, 1750., 1174., 1434., 21, 4),
        (1, 1550., 1093., 1305., 1, 6),
        (2, 1587., 1042., 1389., 1, 2),
    ] {
        let mut s = session(104, v, 1, true);
        tap(&mut s, "A");
        for _ in 0..9 {
            tap(&mut s, "X");
            s.advance(130.);
        }
        s.advance(1100.);
        let r = s.report();
        let n = r.contacts.len();
        assert_eq!(n, if v == 2 { 5 } else { 21 });
        near(r.contacts[n - 2].0, last);
        near(r.contacts[n - 1].0, finish);
        near(r.end[0].0, end);
        for (at, count) in [(275., early), (535., late)] {
            let mut s = session(104, v, 1, true);
            tap(&mut s, "A");
            s.advance(at);
            tap(&mut s, "jump");
            s.advance(2300.);
            let r = s.report();
            assert_eq!(r.contacts.len(), count);
            near(r.end[0].0, if count == 21 { 2127. } else { at });
        }
    }
}
#[test]
fn r104_vp2_samples_steering_at_the_start_of_each_shot() {
    for (key, walk, hold, x, y, hits) in [
        ("right", 0., 45., 675., 255., 5),
        ("up", 0., 255., 613., 225., 5),
        ("up", 66., 524., 613., 186., 1),
        ("down", 66., 524., 613., 324., 1),
        ("left", 66., 524., 476., 255., 0),
        ("right", 65., 695., 799., 255., 2),
    ] {
        let mut s = session(104, 2, 1, true);
        s.input(key, true);
        s.advance(walk);
        tap(&mut s, "A");
        s.advance(hold);
        s.input(key, false);
        s.advance(2200.);
        let r = s.report();
        assert!(
            (r.actor[0] - x).abs() < 4. && (r.actor[1] - y).abs() < 4.,
            "{:?}",
            r.actor
        );
        assert_eq!(r.contacts.len(), hits, "{key} {hold} {:?}", r.contacts);
    }
}

#[test]
fn r104_cancel_pistol_keeps_the_body_hit_but_not_its_round() {
    for (v, total, at) in [(0, 22, 1939.), (1, 22, 1517.), (2, 6, 1515.)] {
        let mut s = session(104, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(2400.);
        let r = s.report();
        assert_eq!(r.contacts.len(), total);
        near(r.contacts[0].0, 38.);
        near(r.contacts[total - 1].0, at);
        assert!(r.objects.iter().all(|o| o.1 == 109128982));
    }
}

#[test]
fn r127_fast_draw_alternates_hands_and_preserves_the_talisman_bursts() {
    for (v, rounds, id, times, end) in [
        (
            0,
            24,
            22021,
            &[
                66., 115., 170., 223., 282., 337., 391., 474., 520., 578., 632., 687., 741., 795.,
                878., 923., 977., 1033., 1087., 1145., 1202., 1286., 1336., 1396., 1449., 1503.,
                1557., 1612.,
            ][..],
            1732.,
        ),
        (
            1,
            18,
            109071758,
            &[
                48., 88., 139., 190., 240., 295., 343., 370., 415., 464., 516., 566., 616., 670.,
                694., 737., 790., 840., 890., 940., 996.,
            ][..],
            1051.,
        ),
        (
            2,
            2,
            109128975,
            &[
                69., 117., 182., 253., 325., 391., 458., 475., 526., 591., 662., 730., 799., 869.,
            ][..],
            915.,
        ),
    ] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(127, v, dir, bag);
            tap(&mut s, "A");
            s.advance(2300.);
            let r = s.report();
            assert_eq!(r.objects.len(), rounds, "{v}");
            assert!(r.objects.iter().all(|o| o.1 == id));
            check_times(
                r.contacts.iter().map(|c| c.0),
                if dir == 1 && bag { times } else { &[] },
            );
            if dir == 1 && bag {
                near(r.end[0].0, end);
            }
            assert_eq!(r.removals.len(), rounds);
        }
    }
}
#[test]
fn r127_acceleration_keeps_the_first_field_rate_and_resumes_basic_attacks() {
    for (v, n, end) in [(0, 30, 1347.), (1, 23, 1057.), (2, 18, 725.)] {
        let mut s = session(127, v, 1, true);
        tap(&mut s, "A");
        for _ in 0..12 {
            s.input("X", true);
            s.input("X", false);
            s.advance(130.);
        }
        s.advance(750.);
        let r = s.report();
        assert_eq!(r.contacts.len(), n, "{v} {:?}", r.contacts);
        near(r.end[0].0, end);
        if v == 2 {
            check_times(
                r.contacts.iter().take(14).map(|c| c.0),
                &[
                    69., 112., 186., 247., 319., 386., 390., 427., 455., 477., 526., 578., 632.,
                    681.,
                ],
            );
            assert_eq!(r.objects.iter().filter(|o| o.1 == 22001).count(), 2);
        }
    }
}

#[test]
fn r130_seventh_flow_holds_the_last_lane_at_the_left_boundary() {
    for (dir, key, x, y, hits) in [(1, "left", 930., 222., 9), (-1, "right", 196., 155., 6)] {
        let mut s = session(130, 0, dir, true);
        tap(&mut s, "A");
        s.advance(95.);
        s.input(key, true);
        s.advance(2450.);
        s.input(key, false);
        s.advance(1400.);
        let r = s.report();
        assert_eq!(r.contacts.len(), hits, "{:?}", r.contacts);
        assert_eq!(r.objects.len(), 14);
        assert_eq!(s.world().actor().pose.dir, dir);
        assert!(
            (r.actor[0] - x).abs() < 10. && (r.actor[1] - y).abs() < 10.,
            "{:?}",
            r.actor
        );
        near(r.end[0].0, 2949.);
    }
}
#[test]
fn r130_seventh_flow_only_speeds_up_the_crossing_runs() {
    let mut s = session(130, 0, 1, true);
    tap(&mut s, "A");
    for _ in 0..12 {
        tap(&mut s, "X");
        s.advance(130.);
    }
    s.advance(2250.);
    let r = s.report();
    check_times(
        r.contacts.iter().map(|c| c.0),
        &[574., 649., 695., 811., 904., 974., 1046., 1143., 1225.],
    );
    near(r.motions[11].0, 1282.);
    near(r.motions[12].0, 1428.);
    near(r.motions[13].0, 1791.);
    near(r.end[0].0, 2632.);
    assert_eq!(r.objects.len(), 14);
    assert!((r.actor[0] - 925.).abs() < 10.);
}

#[test]
fn r257_triple_tap_separates_gun_hit_stop_from_two_projectile_stops() {
    for (dir, bag, end, removals) in [
        (1, true, 443., [924., 967.]),
        (-1, true, 322., [613., 658.]),
        (1, false, 316., [749., 794.]),
    ] {
        let mut s = session(257, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1200.);
        let r = s.report();
        near(r.end[0].0, end);
        check_times(
            r.contacts.iter().map(|c| c.0),
            if dir == 1 && bag {
                &[62., 374., 423.]
            } else {
                &[]
            },
        );
        check_times(r.removals.iter().map(|o| o.0), &removals);
        assert!(r.objects.iter().all(|o| o.1 == 22001));
    }
}
#[test]
fn r257_holding_down_selects_low_boxes_and_bullets_that_hit_the_floor() {
    let mut s = session(257, 0, 1, true);
    s.input("down", true);
    s.advance(65.);
    tap(&mut s, "A");
    s.advance(425.);
    s.input("down", false);
    s.advance(600.);
    let r = s.report();
    assert!(r.motions.iter().all(|m| m.1.contains("tripletaba_")));
    assert!(r.objects.iter().all(|o| o.1 == 22002));
    check_times(r.contacts.iter().map(|c| c.0), &[132., 446., 497.]);
    near(r.end[0].0, 506.);
    check_times(r.removals.iter().map(|o| o.0), &[693., 741.]);
    assert!(r.missing.is_empty(), "{:?}", r.missing);
}

#[test]
fn r258_deadly_approach_grows_the_boxes_before_the_first_rear_contact() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(258, v, dir, bag);
            tap(&mut s, "A");
            s.advance(450.);
            assert_eq!(s.world().actor().pose.dir, -dir);
            s.advance(750.);
            let r = s.report();
            let expected: &[f64] = match (dir, bag, v) {
                (_, false, _) => &[],
                (1, true, _) => &[314., 426., 547.],
                (_, true, 1) => &[432., 550., 673.],
                _ => &[436., 590.],
            };
            check_times(r.contacts.iter().map(|c| c.0), expected);
            assert_eq!(r.objects.len(), 3);
            assert_eq!(r.removals.len(), 3);
            near(
                r.removals[2].0,
                if bag && (v == 1 || dir == 1) {
                    992.
                } else {
                    950.
                },
            );
            near(r.end[0].0, 1000.);
            assert_eq!(s.world().actor().pose.dir, dir);
            near(r.actor[0], if dir > 0 { 941. } else { 284. });
        }
    }
}
#[test]
fn r258_launch_samples_forward_once_and_ignores_jump_and_repeated_shortcuts() {
    for v in 0..=2 {
        let mut s = session(258, v, 1, true);
        s.input("right", true);
        tap(&mut s, "A");
        s.advance(45.);
        s.input("right", false);
        s.advance(230.);
        tap(&mut s, "jump");
        s.advance(642.);
        tap(&mut s, "linked");
        s.advance(260.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 3);
        assert_eq!(r.begin.len(), 1);
        near(r.actor[0], 1020.);
        near(r.end[0].0, 998.);
        let mut s = session(258, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(1200.);
        let r = s.report();
        check_times(r.contacts.iter().map(|c| c.0), &[38., 439., 555., 675.]);
        assert_eq!(r.objects.len(), 3);
    }
}

#[test]
fn r272_wipe_out_only_counts_the_barrage_and_keeps_firing_after_recovery() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(272, v, dir, bag);
            tap(&mut s, "A");
            s.advance(1600.);
            let r = s.report();
            let hits: &[f64] = match (v, dir, bag) {
                (_, _, false) => &[],
                (1, _, _) => &[
                    402., 423., 446., 474., 496., 525., 548., 574., 597., 624., 648., 674., 698.,
                    722.,
                ],
                (_, 1, _) => &[318., 377., 433., 497., 558., 612., 674.],
                _ => &[],
            };
            check_times(r.contacts.iter().map(|c| c.0), hits);
            assert_eq!(r.objects.len(), if v == 1 { 2 } else { 3 });
            if v == 1 {
                near(r.objects[1].0, 400.);
            }
            near(
                r.end[0].0,
                if v != 1 {
                    538.
                } else if bag {
                    619.
                } else {
                    568.
                },
            );
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}
#[test]
fn r272_only_the_expanded_wave_reaches_the_far_bag() {
    for v in 0..=2 {
        let mut scene = Scenario::new(SkillKey::new(2, 1, 272), v).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = json!([{"x":1260,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(1300.);
        assert_eq!(s.report().contacts.len(), if v == 2 { 7 } else { 0 });
    }
}
#[test]
fn r272_wipe_out_can_cancel_the_first_basic_shot() {
    for v in 0..=2 {
        let mut s = session(272, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(1600.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if v == 1 { 15 } else { 8 });
        assert!(r.objects.iter().all(|o| o.1 != 22001));
    }
}

#[test]
fn r337_accel_trigger_can_stop_during_the_run_but_not_after_the_finisher() {
    for (at, x, count, end) in [
        (190., 665., 1, 193.),
        (275., 744., 3, 277.),
        (535., 995., 6, 539.),
        (925., 1125., 7, 1297.),
    ] {
        let mut s = session(337, 0, 1, true);
        tap(&mut s, "A");
        s.advance(at);
        tap(&mut s, "jump");
        s.advance(2500.);
        let r = s.report();
        assert_eq!(r.contacts.len(), count, "{at} {:?}", r.contacts);
        near(r.end[0].0, end);
        near(r.actor[0], x);
        assert_eq!(r.objects.len(), if count == 7 { 2 } else { 1 });
        near(r.removals[0].0, end);
        assert_eq!(s.world().actor().pose.dir, if count == 7 { -1 } else { 1 });
    }
}
#[test]
fn r337_the_kick_cancels_before_the_blast_and_preserves_facing() {
    for bag in [true, false] {
        let mut s = session(337, 0, 1, bag);
        tap(&mut s, "A");
        s.advance(620.);
        assert!(s.press_skill(SkillKey::new(2, 1, 7), 0));
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if bag { 6 } else { 0 });
        assert_eq!(r.objects.len(), 1);
        near(r.removals[0].0, 620.);
        near(r.end.last().unwrap().0, 831.);
        near(r.actor[0], 1063.);
        assert_eq!(s.world().actor().pose.dir, 1);
    }
    let mut s = session(337, 0, -1, true);
    tap(&mut s, "A");
    s.advance(2500.);
    let r = s.report();
    check_times(
        r.contacts.iter().map(|c| c.0),
        &[141., 196., 254., 308., 367., 426., 839.],
    );
    near(r.actor[0], 196.);
    assert_eq!(s.world().actor().pose.dir, 1);
    near(r.removals[1].0, 2369.);
    let mut s = session(337, 0, 1, true);
    tap(&mut s, "X");
    s.advance(122.);
    tap(&mut s, "A");
    s.advance(2500.);
    assert_eq!(s.report().contacts.len(), 8);
}

#[test]
fn r338_death_crisis_leaves_the_final_ten_pulses_running_after_recovery() {
    for dir in [1, -1] {
        let mut s = session(338, 0, dir, true);
        tap(&mut s, "A");
        s.advance(275.);
        tap(&mut s, "jump");
        s.advance(6100.);
        let r = s.report();
        assert_eq!(r.objects.len(), 11);
        assert_eq!(r.removals.len(), 11);
        assert_eq!(r.contacts.len(), 82);
        near(r.contacts[0].0, 257.);
        check_times(
            r.contacts.iter().skip(72).map(|c| c.0),
            &[
                5131., 5218., 5307., 5399., 5490., 5577., 5667., 5760., 5849., 5938.,
            ],
        );
        near(r.end[0].0, 5913.);
        assert!(r.contacts.last().unwrap().0 > r.end[0].0);
        assert_eq!(s.world().actor().pose.dir, dir);
    }
    let mut s = session(338, 0, 1, true);
    tap(&mut s, "X");
    s.advance(122.);
    tap(&mut s, "A");
    s.advance(6300.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 83);
    near(r.contacts[0].0, 37.);
    near(r.contacts[1].0, 377.);
    assert_eq!(r.objects.len(), 11);
}
#[test]
fn r338_either_awakening_can_follow_the_other_at_the_observed_delay() {
    for (first, second, delay) in [(130, 338, 13500.), (338, 130, 8300.)] {
        let mut s = session(first, 0, 1, true);
        tap(&mut s, "A");
        s.advance(delay);
        assert!(
            s.press_skill(SkillKey::new(2, 1, second), 0),
            "{:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(6500.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 91, "{first} {:?}", r.contacts);
        assert_eq!(r.objects.len(), 25);
        near(r.actor[0], 930.);
    }
}

#[test]
fn r342_dust_shot_separates_six_hits_from_the_eleven_visual_objects() {
    for (dir, bag, walk) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(342, 0, dir, bag);
        if walk {
            s.input("up", true);
            s.advance(42.);
            s.input("up", false);
            s.advance(40.);
            s.input("right", true);
            s.advance(42.);
            s.input("right", false);
            s.advance(40.);
        }
        tap(&mut s, "A");
        s.advance(750.);
        let r = s.report();
        let hits: &[f64] = if walk {
            &[211., 239., 276., 310., 347., 380.]
        } else if bag && dir == 1 {
            &[43., 74., 111., 147., 180., 213.]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|c| c.0), hits);
        let offset = if walk { 164. } else { 0. };
        check_times(
            r.objects.iter().map(|o| o.0 - offset),
            &[
                38., 38., 39., 42., 59., 106., 110., 126., 213., 217., 236., 318.,
            ],
        );
        assert_eq!(r.objects.iter().filter(|o| o.1 == 109064257).count(), 1);
        assert_eq!(r.removals.len(), 12);
        near(r.removals.last().unwrap().0 - offset, 424.);
        near(r.end[0].0 - offset, 468.);
        assert!(r.missing.is_empty());
    }
}
