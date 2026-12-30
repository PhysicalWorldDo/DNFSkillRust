//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 5, id), variant).unwrap();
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
fn s282_upper_relays_follow_contact_even_while_the_sword_is_frozen() {
    for (dir, bag, stages, hits, end) in [
        (
            1,
            true,
            [0., 253., 507., 691.],
            &[76., 329., 516., 876., 934., 985.][..],
            1225.,
        ),
        (
            -1,
            true,
            [0., 189., 446., 558.],
            &[264., 743., 797., 846.],
            1093.,
        ),
        (1, false, [0., 187., 372., 483.], &[], 951.),
    ] {
        let mut s = session(282, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1600.);
        let r = s.report();
        check_times(r.motions.iter().map(|m| m.0), &stages);
        check_times(r.hits.iter().map(|h| h.0), hits);
        let submits: &[f64] = if !bag {
            &[]
        } else if dir > 0 {
            &[930., 980.]
        } else {
            &[793., 842.]
        };
        check_times(
            r.objects.iter().filter(|o| o.1 == 30582).map(|o| o.0),
            submits,
        );
        check_times(
            r.removals.iter().filter(|o| o.1 == 30582).map(|o| o.0),
            &hits[hits.len() - submits.len()..],
        );
        near(r.end[0].0, end);
        assert!(s.world().objects().is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s283_delayed_cuts_keep_the_dash_clock_after_return_to_idle() {
    for (dir, bag, key, at) in [
        (1, true, "", 3000.),
        (-1, true, "", 3000.),
        (1, false, "", 3000.),
        (1, true, "X", 585.),
        (1, true, "A", 526.5),
        (1, true, "jump", 273.),
    ] {
        let mut s = session(283, 0, dir, bag);
        tap(&mut s, "A");
        if !key.is_empty() {
            s.advance(at);
            tap(&mut s, key);
        }
        s.advance(3800.);
        let r = s.report();
        if key == "jump" {
            assert!(r.objects.is_empty() && r.hits.is_empty() && r.effects.is_empty());
            assert_eq!(r.actor[0], 613.);
            continue;
        }
        near(r.end[0].0, at + 226.);
        assert_eq!(r.actor[0], 613. + dir as f64 * 400.);
        if bag {
            check_times(r.objects.iter().map(|o| o.0 - at), &[279., 379., 480.]);
            check_times(r.hits.iter().map(|h| h.0 - at), &[283., 384., 484.]);
            check_times(r.removals.iter().map(|o| o.0 - at), &[283., 384., 484.]);
        } else {
            assert!(r.objects.is_empty() && r.hits.is_empty());
        }
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn s284_rush_stops_during_second_loop_and_lingers_independently() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(284, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(312.);
        let spirit = &s.world().objects()[0].track;
        assert_eq!(spirit.pose.x, 613. + 450. * dir as f64);
        assert_eq!(spirit.pose.y, 254.);
        assert!((spirit.rate - 1.1).abs() < 1e-6);
        s.advance(2800.);
        let r = s.report();
        assert_eq!(r.actor[0], 613.);
        check_times(r.hits.iter().map(|h| h.0), if bag { &[118.] } else { &[] });
        check_times(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("vsendground_00.ani"))
                .map(|e| e.0),
            if bag { &[267.] } else { &[235.] },
        );
        near(r.end[0].0, 258.);
        check_times(
            r.removals.iter().map(|o| o.0),
            if bag { &[2467.] } else { &[2434.] },
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn s344_following_a_spirit_divides_the_entire_lifetime_of_each_receiver() {
    let mut s = session(344, 0, 1, true);
    tap(&mut s, "linked");
    s.advance(900.);
    let at = s.world().now();
    tap(&mut s, "A");
    s.advance(9000.);
    let r = s.report();
    check_times(
        r.hits.iter().filter(|h| h.0 >= at).map(|h| h.0 - at),
        &[
            892., 1317., 1379., 1449., 1513., 1582., 1649., 1718., 1796., 2155., 2313., 2474.,
            2634., 2796., 2960., 3118., 4370., 4852., 5450.,
        ],
    );
    near(r.end.last().unwrap().0 - at, 5610.);
    assert_eq!(r.hits.last().unwrap().2, "finish_exp");
    assert!(s.world().objects().is_empty());
}

#[test]
fn s337_alternating_stops_leave_the_fourth_spirit_cut_before_the_fifth_blade() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(337, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(4200.);
        let r = s.report();
        if bag {
            check_times(
                r.hits.iter().map(|h| h.0),
                &[
                    220., 294., 390., 506., 562., 673., 732., 844., 869., 1020., 1336., 1371.,
                ],
            );
            near(r.end[0].0, 1788.);
        } else {
            check_times(
                r.objects.iter().map(|o| o.0),
                &[7., 210., 352., 491., 631., 735.],
            );
            assert!(r.hits.is_empty());
            near(r.end[0].0, 1595.);
        }
        assert!((r.actor[0] - 613. - dir as f64 * 21.).abs() <= 1.);
    }
}

#[test]
fn s303_ambush_centres_on_the_bag_even_when_facing_away() {
    for (dir, linked) in [(1, false), (-1, false), (1, true)] {
        let mut s = session(303, 0, dir, true);
        if linked {
            tap(&mut s, "linked");
            s.advance(900.);
        }
        let at = s.world().now();
        tap(&mut s, "A");
        s.advance(780.);
        assert_eq!(&s.report().actor[..2], &[713., 256.]);
        s.advance(2730.);
        let end = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109037707))
            .unwrap();
        assert_eq!(end.track.pose.x, 713. + 152. * dir as f64);
        s.advance(3300.);
        let r = s.report();
        assert_eq!(&r.actor[..2], &[713. - 155. * dir as f64, 256.]);
        assert_eq!(s.world().actor().pose.dir as i32, -dir);
        check_times(
            r.hits.iter().filter(|h| h.0 >= at).map(|h| h.0 - at),
            &[911., 1605., 2175., 3045.],
        );
        near(r.end.last().unwrap().0 - at, 3696.);
        assert!(!s.world().targets()[0].statuses.contains_key("overpower"));
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn s302_dance_travels_without_arrow_input_and_relays_the_fourth_cut_immediately() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(302, v, dir, bag);
            tap(&mut s, "A");
            s.advance(2350.);
            let r = s.report();
            let dx = [312., 0., 323.][v as usize];
            assert!(
                (r.actor[0] - 613. - dir as f64 * dx).abs() <= 5.,
                "{v} {dir} {:?}",
                r.actor
            );
            if !bag {
                assert!(r.hits.is_empty() && r.objects.is_empty());
                continue;
            }
            let hits: &[f64] = match (v, dir) {
                (0, 1) => &[193., 401., 619., 1179., 1186., 1356.],
                (0, _) => &[197., 405.],
                (1, _) => &[111.],
                (2, 1) => &[332., 340., 514.],
                _ => &[336., 344.],
            };
            check_times(r.hits.iter().map(|h| h.0), hits);
            if let Some((time, id)) = r.objects.first() {
                assert_eq!(*id, 30582);
                assert_eq!(*time, r.hits[if v == 2 { 0 } else { 3 }].0);
            }
        }
    }
}

#[test]
fn s301_reverse_spin_faces_inward_and_submits_only_after_the_contact_stop() {
    for v in 0..=1 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(301, v, dir, bag);
            tap(&mut s, "A");
            s.advance(195.);
            let spin = &s.world().objects()[0].track;
            assert_eq!(spin.pose.dir as i32, if v == 1 { -dir } else { dir });
            assert_eq!(
                spin.pose.x,
                613. + dir as f64 * if v == 1 { 700. } else { 100. }
            );
            assert_eq!(spin.scale, 1.);
            s.advance(3900.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|e| e.1.contains("/lastwind"))
                    .count(),
                if v == 1 { 2 } else { 0 }
            );
            if bag {
                assert_eq!(r.hits.len(), 3, "{:?}", r.hits);
                let first = r.hits[0].0;
                // VP1 hits a room prop before the fixed bag in the client.
                // Only compare the bag's own stop and subsequent intervals.
                if v == 0 {
                    near(first, 427.);
                }
                check_times(
                    r.objects[1..].iter().map(|o| o.0 - first),
                    if v == 1 { &[171., 273.] } else { &[212., 353.] },
                );
                check_times(
                    r.hits[1..].iter().map(|o| o.0 - first),
                    if v == 1 { &[175., 276.] } else { &[218., 359.] },
                );
            } else {
                assert!(r.hits.is_empty() && r.objects.len() == 1);
            }
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn s299_vp2_accelerates_through_the_dash_before_releasing_the_attack() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(299, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(409.5);
        let dx = (s.report().actor[0] - 613.) * dir as f64;
        assert!((55.0..135.).contains(&dx), "{dx}");
        s.advance(3800.);
        let r = s.report();
        check_times(r.motions.iter().map(|m| m.0), &[0., 370., 450.]);
        assert_eq!(r.actor[0], 613. + 400. * dir as f64);
        near(r.end[0].0, 880.);
        near(r.objects[1].0, 463.);
        if !bag {
            assert!(r.hits.is_empty());
        } else {
            check_times(r.hits.iter().map(|h| h.0), &[467.]);
        }
        assert!(r.missing.is_empty());
    }
}

#[test]
fn s299_throw_marks_a_victim_then_one_spirit_and_the_actor_finish_in_order() {
    for v in 0..=1 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(299, v, dir, bag);
            tap(&mut s, "A");
            s.advance(780.);
            let objects = s.world().objects();
            assert_eq!(objects.len(), 3);
            let x = dir as f64;
            assert_eq!(objects[0].track.pose.x, 613. - x * 200.);
            assert_eq!(objects[1].track.pose.x, 613. + x * 200.);
            let p = objects[2].track.pose;
            assert_eq!(p.dir as i32, -dir);
            assert_eq!(p.x, if bag { 713. + 100. * x } else { 913. });
            assert_eq!(p.y, if bag { 256. } else { 254. });
            s.advance(4300.);
            let r = s.report();
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [109037669, 109037705, 109037704]
            );
            check_times(r.objects.iter().map(|o| o.0), &[3., 520., 630.]);
            if bag {
                let names: Vec<_> = r.hits.iter().map(|h| h.2.as_str()).collect();
                let mut keys = vec!["attack", "vsfinish", "bsfinish"];
                if v == 1 {
                    keys.push("addfinish");
                }
                assert_eq!(names, keys, "{:?}", r.hits);
                check_times(
                    r.hits.iter().map(|h| h.0),
                    if v == 1 {
                        &[63., 970., 1463., 2235.]
                    } else {
                        &[69., 974., 1466.]
                    },
                );
                near(r.end[0].0, if v == 1 { 2880. } else { 2083. });
            } else {
                assert!(r.hits.is_empty());
            }
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn s298_fall_speed_is_shared_but_only_vp2_enlarges_the_impact() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(298, v, dir, bag);
            tap(&mut s, "A");
            s.advance(234.);
            let body = &s.world().objects()[0].track;
            assert_eq!(body.pose.z, 170.);
            assert!((body.rate - 1.926).abs() < 1e-6);
            s.advance(195.);
            let body = &s.world().objects()[0].track;
            assert_eq!(body.scale, 1.);
            assert_eq!(body.pose.z, 0.);
            let mut count = 0;
            for fx in s.world().effects() {
                if [
                    "attackfloor_00.ani",
                    "attackback_00.ani",
                    "attackfront_00.ani",
                ]
                .iter()
                .any(|p| fx.track.motion.clock.path.ends_with(p))
                {
                    assert!((fx.track.scale - if v == 2 { 1.3 } else { 1. }).abs() < 1e-6);
                    count += 1;
                }
            }
            assert_eq!(count, 3);
            s.advance(3800.);
            let r = s.report();
            near(r.end[0].0, 280.);
            check_times(r.hits.iter().map(|h| h.0), if bag { &[378.] } else { &[] });
            near(
                r.removals.last().unwrap().0,
                if bag { 3106. } else { 3008. },
            );
            if v == 1 {
                near(r.objects[1].0, 370.);
                near(r.removals[0].0, 778.);
            }
            assert!(s.world().objects().is_empty() && r.missing.is_empty());
        }
    }
}

#[test]
fn s297_cast_stays_screen_right_while_the_pair_crosses_in_facing_direction() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(297, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(117.);
        for (path, y) in [
            ("castforeground_06.ani", 280.),
            ("castbackground_10.ani", 220.),
        ] {
            let e = s
                .world()
                .effects()
                .iter()
                .find(|e| e.track.motion.clock.path.ends_with(path))
                .unwrap();
            assert_eq!([e.track.pose.x, e.track.pose.y], [663., y]);
        }
        s.advance(5000.);
        let r = s.report();
        near(r.objects[0].0, 721.);
        assert_eq!(r.actor[0], 613. + dir as f64 * 150.);
        check_times(
            r.hits.iter().map(|h| h.0),
            if bag {
                &[1418., 1428., 1593., 1607.]
            } else {
                &[]
            },
        );
        near(r.end[0].0, if bag { 2326. } else { 2025. });
        assert!(s.world().objects().is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s295_only_vp1_preparation_is_accelerated() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(295, v, dir, bag);
            tap(&mut s, "A");
            s.advance(2000.);
            let r = s.report();
            let fast = v == 1;
            assert!((r.motions[0].2 - if fast { 2.247 } else { 1.605 }).abs() < 1e-6);
            assert!((r.motions[1].2 - 1.605).abs() < 1e-6);
            near(r.motions[1].0, if fast { 292. } else { 521. });
            if bag {
                check_times(
                    r.hits.iter().map(|h| h.0),
                    if fast { &[312.] } else { &[545.] },
                );
                near(r.end[0].0, if fast { 768. } else { 1000. });
            } else {
                assert!(r.hits.is_empty());
                near(r.end[0].0, if fast { 678. } else { 901. });
            }
            assert_eq!(r.effects.len(), 3);
            assert!(r.missing.is_empty());
        }
    }
}

#[test]
fn s294_base_keeps_two_contacts_and_vp2_accelerates_then_stops_at_range() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(294, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(4200.);
        let r = s.report();
        check_times(
            r.hits.iter().map(|h| h.0),
            if bag { &[257., 671.] } else { &[] },
        );
        assert_eq!(r.objects.len(), 1);
        assert!(r.missing.is_empty());
        let mut s = session(294, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(526.5);
        let projectile = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(109129178))
                .unwrap()
                .track
                .pose
        };
        let x = 613. + dir as f64 * 75.;
        let p = projectile(&s);
        assert_eq!(p.y, 255.);
        let travel = (p.x - x).abs();
        if dir == 1 && bag {
            assert!((110.0..155.0).contains(&travel), "{travel}");
        }
        s.advance(312.);
        assert_eq!(projectile(&s).x, x + dir as f64 * 600.);
        s.advance(2100.);
        let r = s.report();
        check_times(r.objects.iter().map(|o| o.0), &[60., 413.]);
        let hit = bag && dir == 1;
        check_times(r.hits.iter().map(|h| h.0), if hit { &[422.] } else { &[] });
        // No collision with the extra room prop in the Rust practice lane.
        near(r.removals[0].0, if hit { 1170. } else { 1140. });
        assert!(s.world().objects().is_empty() && r.missing.is_empty());
    }
}

#[test]
fn s294_vp1_storm_waits_for_the_loop_and_never_damages_in_the_end_clip() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(294, 1, dir, bag);
        tap(&mut s, "A");
        s.advance(234.);
        let wind = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109049802))
            .unwrap();
        assert_eq!(
            [wind.track.pose.x, wind.track.pose.y],
            [613. + 160. * dir as f64, 253.]
        );
        assert!(wind.track.strike().is_none());
        s.advance(3500.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        check_times(r.objects.iter().map(|o| o.0), &[62., 159.]);
        for layer in [
            "vsspinningslashatt1_05.ani",
            "vsspinningslashfinish_00.ani",
            "vptornadostartback_00.ani",
            "vptornadoendbottom_01.ani",
        ] {
            assert_eq!(
                r.effects.iter().filter(|e| e.1.ends_with(layer)).count(),
                1,
                "{layer}"
            );
        }
        if bag {
            assert_eq!(r.hits.len(), 24, "{:?}", r.hits);
            check_times(r.hits[..4].iter().map(|h| h.0), &[159., 268., 375., 507.]);
            for (i, h) in r.hits[4..].iter().enumerate() {
                assert_eq!(h.2, "darkwind");
                near(h.0, 646. + 150. * i as f64);
            }
        } else {
            assert!(r.hits.is_empty());
        }
        let end = &s.world().objects()[0].track;
        assert!(end.motion.clock.path.ends_with("vptornadoendfront_01.ani"));
        assert!(end.strike().unwrap().closed);
        s.advance(2200.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn s293_vp2_summons_two_start_layers_and_freezes_the_remote_swing_on_hit() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(293, v, dir, bag);
            tap(&mut s, "A");
            s.advance(4095.);
            let r = s.report();
            let layers = r
                .effects
                .iter()
                .filter(|e| e.1.contains("moonspiritslashcspirit_0"))
                .map(|e| e.0);
            if v == 2 {
                check_times(layers, &[215., 215.]);
                near(r.end[0].0, 267.);
                near(r.removals[0].0, if bag { 3635. } else { 3558. });
                check_times(r.hits.iter().map(|h| h.0), if bag { &[504.] } else { &[] });
            } else {
                assert_eq!(layers.count(), 0);
                assert_eq!(r.objects.len(), usize::from(v == 0));
                near(r.end[0].0, if bag { 664. } else { 594. });
                check_times(r.hits.iter().map(|h| h.0), if bag { &[300.] } else { &[] });
            }
            assert!(r.missing.is_empty() && s.world().objects().is_empty());
        }
    }
}

#[test]
fn s292_white_slash_only_registers_two_ground_layers_at_whole_percent_scale() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(292, v, dir, bag);
            tap(&mut s, "A");
            s.advance(234.);
            let fx = s.world().effects();
            assert_eq!(fx.len(), 2);
            for f in fx {
                assert!((f.track.scale - if v == 1 { 1.51 } else { 1.21 }).abs() < 1e-6);
                assert_eq!(f.track.pose.y, 269.);
            }
            s.advance(1200.);
            let r = s.report();
            assert!(r.effects[0].1.ends_with("attackdustfront_08.ani"));
            assert!(r.effects[1].1.ends_with("attackfloor_01.ani"));
            check_times(r.releases.iter().map(|e| e.0), &[928., 1205.]);
            check_times(r.hits.iter().map(|h| h.0), if bag { &[207.] } else { &[] });
            near(r.end[0].0, if bag { 610. } else { 511. });
        }
    }
}

#[test]
fn s291_cross_submits_on_entry_or_swaps_with_an_existing_spirit() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(291, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1100.);
        let r = s.report();
        check_times(r.objects.iter().map(|o| o.0), &[2., 347.]);
        assert_eq!(r.actor[0], 613. + 400. * dir as f64);
        if !bag {
            assert!(r.hits.is_empty());
            near(r.end[0].0, 766.);
        } else if dir > 0 {
            check_times(r.hits.iter().map(|h| h.0), &[228., 630.]);
            near(r.end[0].0, 910.);
        } else {
            // The room prop that also stopped the live attack is absent here.
            assert_eq!(r.hits.len(), 1);
            assert_eq!(r.hits[0].2, "attack2");
        }
    }
    let mut s = session(291, 0, 1, true);
    tap(&mut s, "linked");
    s.advance(900.);
    let at = s.world().now();
    tap(&mut s, "A");
    s.advance(39.);
    let o = &s.world().objects()[0].track;
    assert_eq!(o.object, Some(26810));
    assert_eq!([o.pose.x, o.pose.y], [1063., 254.]);
    s.advance(600.);
    let r = s.report();
    assert_eq!(&r.actor[..2], &[1063., 255.]);
    assert_eq!(r.objects.len(), 2);
    near(r.end[1].0 - at, 469.);
    near(r.hits[1].0 - at, 189.);
}

#[test]
fn s288_pierce_arc_precedes_dust_and_only_contact_delays_recovery() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(288, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1450.);
        let r = s.report();
        check_times(
            r.motions.iter().map(|m| m.0),
            &[0., 188., if bag { 439. } else { 342. }],
        );
        check_times(r.hits.iter().map(|h| h.0), if bag { &[223.] } else { &[] });
        let times = |suffix: &str| {
            r.effects
                .iter()
                .filter(|e| e.1.ends_with(suffix))
                .map(|e| e.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(times("ghostpierceattack_08.ani"), [r.motions[1].0]);
        near(times("attackdust_03.ani")[0], 221.);
        assert_eq!(times("ghostpierce/hit_02.ani").len(), usize::from(bag));
        near(times("endsmoke_01.ani")[0], if bag { 454. } else { 358. });
        near(r.end[0].0, if bag { 526. } else { 429. });
        assert!(s.world().effects().is_empty());
    }
}

#[test]
fn s285_retrace_uses_the_spirit_lane_and_respects_the_actor_boundary() {
    for (id, dir, bag, wait, x) in [
        (284, 1, true, 900., 1063.),
        (284, 1, false, 900., 1063.),
        (284, -1, true, 900., 196.),
        (287, 1, true, 1150., 663.),
    ] {
        let mut s = session(id, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(wait);
        let at = s.world().now();
        tap(&mut s, "linked");
        s.advance(117.);
        let r = s.report();
        assert_eq!(&r.actor[..2], &[x, 255.]);
        assert_eq!(r.end.last().unwrap().1, 285);
        near(r.end.last().unwrap().0 - at, 76.);
        near(r.motions.last().unwrap().0 - at, 37.);
        assert!(!s.input("linked", true));
    }
    let mut s = session(284, 0, 1, true);
    tap(&mut s, "A");
    s.advance(2700.);
    assert!(!s.input("linked", true));
    assert_eq!(s.report().actor[0], 613.);
}

#[test]
fn s287_all_five_slashes_keep_their_cadence_after_the_caster_recovers() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(287, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(4800.);
        let r = s.report();
        near(r.end[0].0, 271.);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 26762);
        near(r.objects[0].0, 87.);
        let hits: &[f64] = if bag {
            &[234., 393., 622., 881., 1268.]
        } else {
            &[]
        };
        check_times(r.hits.iter().map(|h| h.0), hits);
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.contains("speedslasheffect_"))
                .count(),
            5
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
