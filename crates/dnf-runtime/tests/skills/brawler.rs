//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(1, 3, id), variant).unwrap();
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
fn b003_a_miss_finishes_the_full_attempt_without_creating_an_explosion() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(3, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1510.);
        let r = s.report();
        let hit = dir == 1 && bag;
        check_times(
            r.contacts.iter().map(|h| h.0),
            if hit { &[89., 252.] } else { &[] },
        );
        near(r.end[0].0, if hit { 246. } else { 320. });
        assert_eq!(r.effects.len(), usize::from(hit));
        assert_eq!(r.objects.len(), usize::from(hit));
        if hit {
            near(r.objects[0].0, 245.);
            assert_eq!(r.objects[0].1, 109121795);
            near(r.removals[0].0, 1207.);
        }
        assert!(r.missing.is_empty());
    }
}

#[test]
fn b003_repeated_input_does_not_retarget_or_duplicate_the_blast() {
    let mut scene = session(3, 0, 1, true).scene().clone();
    scene.options["targets"] =
        json!([{"x":713,"y":255,"mode":"lock"},{"x":721,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    tap(&mut s, "A");
    s.advance(135.);
    s.input("A", true);
    s.input("A", false);
    s.advance(1200.);
    let r = s.report();
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.contacts.len(), 2);
    assert_eq!(r.contacts[0].1, r.contacts[1].1);
    assert_eq!(r.begin.len(), 1);
}

#[test]
fn b013_the_two_sand_waves_pause_independently_of_the_thrower() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(13, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(900.);
        let r = s.report();
        let hit = dir == 1 && bag;
        check_times(r.objects.iter().map(|o| o.0), &[129., 208.]);
        check_times(
            r.contacts.iter().map(|h| h.0),
            if hit { &[134., 214.] } else { &[] },
        );
        for ((at, id), (end, removed)) in r.objects.iter().zip(&r.removals) {
            assert_eq!((*id, *removed), (21004, 21004));
            let life = end - at;
            assert!(
                (life - if hit { 387. } else { 367. }).abs() < 9.,
                "{dir} {bag}: {life}"
            );
        }
        assert_eq!(r.removals.len(), 2);
        near(r.end[0].0, 264.);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn b014_mount_turns_toward_the_grab_and_keeps_the_two_slide_origins() {
    for v in 0..=2 {
        for dir in [-1, 1] {
            let mut s = session(14, v, dir, true);
            tap(&mut s, "A");
            s.advance(2700.);
            let r = s.report();
            let p = s.world().actor().pose;
            assert_eq!((p.x, p.y, p.dir), (663., 256., 1));
            let times: &[f64] = match v {
                0 => &[37., 630.],
                1 => &[37., 680.],
                _ => &[37., 703., 800., 916., 1032., 1149., 1267., 1687.],
            };
            check_times(r.contacts.iter().map(|h| h.0), times);
            assert_eq!(r.effects.len(), if v == 1 { 11 } else { 9 });
            assert_eq!(r.objects.len(), times.len() - 1);
            assert_eq!(r.objects.last().unwrap().1, 109122850);
            assert!(
                r.objects[..r.objects.len() - 1]
                    .iter()
                    .all(|o| o.1 == 109122849)
            );
            assert_eq!(r.objects.len(), r.removals.len());
            near(
                r.removals.last().unwrap().0,
                [1516., 1680., 2577.][v as usize],
            );
            near(r.end[0].0, if v == 2 { 1960. } else { 900. });
            assert!(r.missing.is_empty());
        }
    }
}

#[test]
fn b014_out_of_range_uses_the_same_short_finish_as_an_empty_room() {
    for v in 0..=2 {
        for far in [true, false] {
            let mut scene = session(14, v, 1, false).scene().clone();
            if far {
                scene.options["targets"] = json!([{"x":1225,"y":255,"mode":"lock"}]);
            }
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(1700.);
            let r = s.report();
            assert_eq!(s.world().actor().pose.x, 613.);
            assert_eq!(r.effects.len(), if v == 1 { 7 } else { 5 });
            assert!(r.contacts.is_empty());
            check_times(r.objects.iter().map(|o| o.0), &[512.]);
            assert_eq!(r.objects[0].1, 109122850);
            near(r.end[0].0, 791.);
            near(r.removals[0].0, if v == 1 { 1511. } else { 814. });
            assert!(r.missing.is_empty());
        }
    }
}

#[test]
fn b014_jump_skips_only_the_linked_vp2_barrage() {
    for v in 0..=2 {
        let mut s = session(14, v, 1, true);
        tap(&mut s, "A");
        s.advance(450.);
        assert_eq!(s.input("jump", true), v == 2);
        s.input("jump", false);
        s.advance(1800.);
        let r = s.report();
        check_times(
            r.objects.iter().map(|o| o.0),
            if v == 2 { &[765.] } else { &[625.] },
        );
        assert_eq!(r.objects[0].1, 109122850);
        near(r.end[0].0, if v == 2 { 1039. } else { 900. });
    }
}

#[test]
fn b038_enchant_applies_on_return_and_survives_the_three_x_attacks() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(38, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(238.);
        assert!(!s.world().has("enchantPoison"));
        s.advance(982.);
        let r = s.report();
        assert!(s.world().has("enchantPoison"));
        near(r.end[0].0, 265.);
        check_times(r.effects.iter().map(|e| e.0), &[5., 166.]);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        if dir == 1 && bag {
            tap(&mut s, "X");
            s.advance(270.);
            tap(&mut s, "X");
            s.advance(230.);
            tap(&mut s, "X");
            s.advance(700.);
            let r = s.report();
            check_times(r.motions.iter().map(|e| e.0), &[0., 1225., 1491., 1724.]);
            check_times(r.contacts.iter().map(|e| e.0), &[1288., 1496., 1812.]);
            assert!(r.motions[1..].iter().all(|m| (m.2 - 1.722).abs() < 0.001));
            near(r.end.last().unwrap().0, 2204.);
            assert!(s.world().has("enchantPoison") && r.missing.is_empty());
            assert_eq!(r.costs.len(), 1);
        } else {
            tap(&mut s, "X");
            s.advance(740.);
            assert_eq!(s.report().motions.len(), 2);
            assert!(s.report().contacts.is_empty());
        }
        s.reset();
        tap(&mut s, "A");
        s.advance(130.);
        tap(&mut s, "interrupt");
        s.advance(400.);
        assert!(!s.world().has("enchantPoison"));
    }
}

#[test]
fn b043_double_throw_does_not_double_the_followup_punches_or_stack_sand() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(43, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(370.);
        assert!(!s.world().has("doubleThrow"));
        s.advance(850.);
        assert!(s.world().has("doubleThrow"));
        let r = s.report();
        check_times(r.effects.iter().map(|e| e.0), &[5., 245.]);
        near(r.end[0].0, 395.);
        assert!(r.objects.is_empty() && r.contacts.is_empty());
        if dir == 1 && bag {
            for dt in [270., 230., 800.] {
                tap(&mut s, "X");
                s.advance(dt);
            }
            let r = s.report();
            check_times(r.contacts.iter().map(|h| h.0), &[1284., 1497., 1816.]);
            assert!(r.objects.is_empty());
            assert!(s.press_skill(SkillKey::new(1, 3, 13), 0));
            s.advance(900.);
            let r = s.report();
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [21004, 21004]
            );
            assert!(s.world().has("doubleThrow") && r.missing.is_empty());
        }
        s.reset();
        tap(&mut s, "A");
        s.advance(300.);
        tap(&mut s, "interrupt");
        s.advance(500.);
        assert!(!s.world().has("doubleThrow"));
    }
}

#[test]
fn b044_provoke_attaches_on_both_sides_without_striking_the_target() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(44, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(302.);
        assert!(!s.world().has("provoke"));
        s.advance(170.);
        let r = s.report();
        near(r.end[0].0, 330.);
        let buff = &s.world().buffs()["provoke"];
        near(buff.start, 335.);
        assert_eq!(buff.until - buff.start, 60000.);
        if bag {
            assert_eq!(s.world().targets()[0].statuses["provoke"], buff.until);
        }
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
        check_times(r.effects.iter().map(|e| e.0), &[4., 207.]);
        s.reset();
        tap(&mut s, "A");
        s.advance(210.);
        tap(&mut s, "interrupt");
        s.advance(250.);
        assert!(!s.world().has("provoke"));
        assert!(
            s.world()
                .targets()
                .iter()
                .all(|t| !t.statuses.contains_key("provoke"))
        );
    }
}

#[test]
fn b052_spread_and_thrown_net_use_distinct_clocks_and_contacts() {
    for v in 0..=2 {
        for (dir, bag, down) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(52, v, dir, bag);
            if down {
                s.input("down", true);
            }
            tap(&mut s, "A");
            s.advance(550.);
            s.input("down", false);
            s.advance(850.);
            let r = s.report();
            let hit = dir == 1 && bag;
            let thrown = v == 1 || down && v == 0;
            near(
                r.end[0].0,
                if thrown {
                    470.
                } else if hit {
                    923.
                } else {
                    869.
                },
            );
            assert_eq!(r.contacts.len(), usize::from(hit));
            if hit {
                near(r.contacts[0].0, if thrown { 281. } else { 236. });
            }
            let path = &r.motions[1].1;
            if thrown {
                assert!(path.ends_with(if v == 1 {
                    "throwwebvp01throw_body.ani"
                } else {
                    "throwweb_throw.ani"
                }));
                assert_eq!(r.objects.len(), 1);
                assert_eq!(r.objects[0].1, 25236);
                near(r.objects[0].0, 275.);
                near(r.removals[0].0, 1221.);
            } else {
                assert!(path.ends_with(if v == 2 {
                    "vpthrowweb_body.ani"
                } else {
                    "throwweb_spread.ani"
                }));
                assert!(r.objects.is_empty());
            }
            assert!(r.missing.is_empty());
        }
    }
}

#[test]
fn b052_large_net_reaches_past_the_normal_spread_and_can_cancel_the_first_punch() {
    for v in 0..=2 {
        let mut s = session(52, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(1400.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|h| h.0),
            &[58., if v == 1 { 408. } else { 361. }],
        );
        assert_eq!(r.costs.len(), 1);
        if v != 1 {
            let mut scene = s.scene().clone();
            scene.options["targets"] = json!([{"x":1330,"y":255,"mode":"lock"}]);
            let mut far = Session::new(crate::media(), scene).unwrap();
            tap(&mut far, "A");
            far.advance(1150.);
            let r = far.report();
            assert_eq!(r.contacts.len(), usize::from(v == 2));
            if v == 2 {
                near(r.contacts[0].0, 288.);
            }
        }
    }
}

#[test]
fn b059_snake_transforms_only_after_the_initial_burst_and_replaces_x() {
    for (dir, x) in [(1, 713), (-1, 713), (1, 0), (1, 1050)] {
        let mut scene = session(59, 0, dir, false).scene().clone();
        if x > 0 {
            scene.options["targets"] = json!([{"x":x,"y":255,"mode":"lock"}]);
        }
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(1010.);
        assert!(!s.world().has("poisonSnake"));
        s.advance(210.);
        assert!(s.world().has("poisonSnake"));
        let r = s.report();
        assert_eq!(r.contacts.len(), usize::from(x == 713));
        near(r.end[0].0, if x == 713 { 1153. } else { 1101. });
        if dir == 1 && x == 713 {
            for dt in [270., 230., 740.] {
                tap(&mut s, "X");
                s.advance(dt);
            }
            let r = s.report();
            check_times(r.contacts.iter().map(|h| h.0), &[475., 1295., 1563., 1797.]);
            check_times(r.effects.iter().map(|h| h.0), &[1294., 1562., 1796.]);
            near(r.end.last().unwrap().0, 2078.);
            assert_eq!(r.costs.len(), 1);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        } else {
            tap(&mut s, "X");
            s.advance(540.);
            assert_eq!(s.report().motions.len(), 2);
        }
        s.reset();
        tap(&mut s, "A");
        s.advance(450.);
        tap(&mut s, "interrupt");
        s.advance(1200.);
        assert!(!s.world().has("poisonSnake"));
    }
}

#[test]
fn b060_only_the_direct_brick_hit_freezes_the_actor_and_creates_dust() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(60, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(800.);
        let r = s.report();
        let hit = dir == 1 && bag;
        near(r.end[0].0, if hit { 568. } else { 266. });
        check_times(
            r.contacts.iter().map(|e| e.0),
            if hit { &[116., 321.] } else { &[] },
        );
        check_times(
            r.effects.iter().map(|e| e.0),
            if hit { &[320.] } else { &[] },
        );
        check_times(
            r.objects.iter().map(|e| e.0),
            if hit { &[116.] } else { &[] },
        );
        if hit {
            assert_eq!(r.objects[0].1, 21013);
            near(r.removals[0].0, 558.);
        }
        assert!(r.missing.is_empty());
    }
    for (x, y, sx, sy) in [(613, 255, 709., 255.), (622, 247, 713., 249.)] {
        let mut scene = session(60, 0, 1, true).scene().clone();
        scene.options["x"] = x.into();
        scene.options["y"] = y.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(160.);
        let p = s.world().objects()[0].track.pose;
        assert_eq!((p.x, p.y, p.z), (sx, sy, 30.));
    }
}

#[test]
fn b061_grab_gates_the_delayed_explosion_and_the_vp_specific_kick() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(61, v, dir, bag);
            tap(&mut s, "A");
            s.advance(if v == 2 { 610. } else { 660. });
            let hit = dir == 1 && bag;
            let p = s.world().actor().pose;
            let z = if !hit {
                0.
            } else if v == 1 {
                51.
            } else {
                13.
            };
            assert!((p.z - z).abs() <= 3., "{v}: {p:?}");
            if hit {
                let b = s.world().objects()[0].track.pose;
                assert_eq!((b.x, b.y, b.z), (683., 255., 53.));
            }
            s.advance(1200.);
            let r = s.report();
            let p = s.world().actor().pose;
            assert_eq!(
                p.x,
                if !hit {
                    613.
                } else if v == 1 {
                    514.
                } else {
                    414.
                }
            );
            assert_eq!(p.z, 0.);
            let contacts: &[f64] = if !hit {
                &[]
            } else if v == 2 {
                &[231., 614.]
            } else {
                &[230., 518., 614.]
            };
            check_times(r.contacts.iter().map(|h| h.0), contacts);
            assert_eq!(r.objects.len(), usize::from(hit));
            if hit {
                assert_eq!(r.objects[0].1, 25968);
                near(r.objects[0].0, 514.);
                near(r.removals[0].0, 1643.);
            }
            near(
                r.end[0].0,
                if !hit {
                    513.
                } else if v == 2 {
                    915.
                } else {
                    965.
                },
            );
            assert!(r.missing.is_empty() && r.refused.is_empty());
        }
    }
}

#[test]
fn b064_air_cast_reuses_jump_height_and_keeps_the_mist_at_floor_level() {
    for (air, dir, bag) in [
        (false, 1, true),
        (false, -1, false),
        (true, 1, true),
        (true, -1, false),
    ] {
        let mut s = session(64, 0, dir, bag);
        if air {
            tap(&mut s, "jump");
            s.advance(220.);
            assert!((s.world().actor().pose.z - 78.).abs() <= 4.);
        }
        tap(&mut s, "A");
        s.advance(if air { 270. } else { 490. });
        let cloud = &s.world().objects()[0].track;
        assert_eq!(cloud.pose.z, 0.);
        let z = if air { 78. } else { 129. };
        assert!((s.world().actor().pose.z - z).abs() <= 4.);
        s.advance(190.);
        assert_eq!(s.world().active().unwrap().frame, 12);
        s.advance(if air { 215. } else { 330. });
        assert_eq!(s.world().active().unwrap().frame, 13);
        s.advance(if air { 12305. } else { 11440. });
        let r = s.report();
        near(r.end.last().unwrap().0, if air { 965. } else { 1078. });
        assert_eq!(s.world().actor().pose.z, 0.);
        assert_eq!(r.objects.len(), 1);
        near(r.objects[0].0, if air { 422. } else { 446. });
        assert_eq!(r.objects[0].1, 109122681);
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("/throwair.ani"))
                .count(),
            9
        );
        assert_eq!(s.world().objects().len(), 1);
        assert_eq!(
            s.world()
                .effects()
                .iter()
                .filter(|fx| fx.track.motion.clock.path.contains("/poisonmistloop"))
                .count(),
            2
        );
        assert!(
            r.contacts.is_empty() && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
        s.advance(2000.);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn b075_pin_shares_hit_stop_but_poison_spirit_has_its_own_clock() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(75, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(352.);
        let hit = dir == 1 && bag;
        assert_eq!(s.world().effects().is_empty(), !hit);
        s.advance(240.);
        let r = s.report();
        near(r.end[0].0, if hit { 391. } else { 321. });
        assert_eq!(r.effects.len(), if hit { 2 } else { 1 });
        check_times(
            r.contacts.iter().map(|e| e.0),
            if hit { &[88.] } else { &[] },
        );
        assert!(r.objects.is_empty());
    }
    for lead in [38, 59] {
        let mut s = session(lead, 0, 1, true);
        tap(&mut s, "A");
        s.advance(2100.);
        let before = s.report();
        assert!(s.press_skill(SkillKey::new(1, 3, 75), 0));
        s.advance(1100.);
        let r = s.report();
        let at = r.begin.last().unwrap().0;
        let snake = lead == 59;
        near(
            r.end.last().unwrap().0 - at,
            if snake { 319. } else { 391. },
        );
        check_times(
            r.contacts[before.contacts.len()..].iter().map(|h| h.0 - at),
            if snake { &[94.] } else { &[86.] },
        );
        assert_eq!(r.objects.len(), usize::from(snake));
        if snake {
            assert_eq!(r.objects[0].1, 109064732);
            near(r.objects[0].0 - at, 7.);
            near(r.removals[0].0 - at, 762.);
            assert!(
                r.effects
                    .last()
                    .unwrap()
                    .1
                    .ends_with("/hiddenstingbottom_00.ani")
            );
            near(r.effects.last().unwrap().0 - at, 131.);
        }
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn b076_all_six_mines_share_a_seven_hit_limit_for_each_target() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(76, v, dir, bag);
            tap(&mut s, "A");
            s.advance(1800.);
            let r = s.report();
            check_times(
                r.objects.iter().map(|o| o.0),
                &[7., 16., 34., 55., 71., 88.],
            );
            assert!(r.objects.iter().all(|o| o.1 == 109086666));
            near(r.end[0].0, 205.);
            let expected: &[f64] = if !bag {
                &[]
            } else if dir == 1 {
                &[472., 510., 530., 560., 573., 598., 610.]
            } else if v == 1 {
                &[468., 508., 558., 606., 610., 642., 658.]
            } else {
                &[668., 706., 735., 757., 772., 800., 810.]
            };
            check_times(r.contacts.iter().map(|h| h.0), expected);
            assert_eq!(r.removals.len(), 6);
            assert_eq!(r.effects.len(), 46);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
    let mut scene = session(76, 0, 1, true).scene().clone();
    scene.options["targets"] =
        json!([{"x":713,"y":255,"mode":"lock"},{"x":715,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    tap(&mut s, "A");
    s.advance(1850.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 14);
    assert_eq!(
        r.contacts.iter().filter(|h| h.1 == r.contacts[0].1).count(),
        7
    );
}

#[test]
fn b076_only_vp2_can_drop_all_six_at_once_without_interrupting_a_jump() {
    for (v, dir, bag) in [
        (0, 1, true),
        (1, 1, true),
        (2, 1, true),
        (2, -1, true),
        (2, 1, false),
    ] {
        let mut s = session(76, v, dir, bag);
        tap(&mut s, "jump");
        s.advance(240.);
        assert_eq!(s.input("A", true), v == 2);
        s.input("A", false);
        s.advance(180.);
        assert!(s.world().actor().pose.z > 130.);
        assert!(
            s.world()
                .objects()
                .iter()
                .all(|o| o.track.pose.z.abs() < 1.)
        );
        s.advance(1480.);
        let r = s.report();
        assert_eq!(r.motions.len(), 1);
        assert_eq!(s.world().actor().pose.z, 0.);
        if v == 2 {
            assert_eq!(r.objects.len(), 6);
            for o in &r.objects {
                near(o.0, 240.);
            }
            let times: &[f64] = if !bag {
                &[]
            } else if dir == 1 {
                &[709.]
            } else {
                &[857.]
            };
            check_times(r.contacts.iter().map(|h| h.0), times);
            assert_eq!(r.removals.len(), 6);
        } else {
            assert!(r.objects.is_empty() && r.contacts.is_empty());
        }
    }
}

#[test]
fn b076_ground_mines_survive_an_x_followup_and_can_cancel_the_first_punch() {
    for v in 0..=2 {
        let mut s = session(76, v, 1, true);
        tap(&mut s, "A");
        s.advance(380.);
        tap(&mut s, "X");
        s.advance(1600.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 8);
        assert_eq!(r.removals.len(), 6);
        s.reset();
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(1900.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 8);
        near(r.contacts[1].0, 594.);
        assert_eq!(r.costs.len(), 1);
    }
}

#[test]
fn b077_full_storm_keeps_twenty_five_batches_and_one_delayed_finisher() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(77, v, dir, bag);
            tap(&mut s, "A");
            s.advance(5000.);
            let r = s.report();
            let fast = v == 1;
            near(r.end[0].0, if fast { 1389. } else { 3831. });
            assert_eq!(r.objects.len(), 101);
            for (i, group) in r.objects[..100].chunks_exact(4).enumerate() {
                for (at, id) in group {
                    assert_eq!(*id, 21029);
                    near(*at, (i as f64 * if fast { 48. } else { 145. }).max(7.));
                }
            }
            assert_eq!(r.objects[100].1, 21052);
            near(r.objects[100].0, if fast { 1271. } else { 3657. });
            assert_eq!(r.contacts.len(), if bag { 51 } else { 0 }, "{v}/{dir}");
            if bag {
                near(
                    r.contacts.last().unwrap().0,
                    if fast { 1699. } else { 4083. },
                );
            }
            assert_eq!(r.removals.len(), 101);
            assert!(r.missing.is_empty(), "{:?}", r.missing.first());
        }
    }
}
#[test]
fn b077_x_speeds_up_the_long_routes_and_jump_drops_the_pending_batches() {
    for v in 0..=2 {
        for cancel in [true, false] {
            let mut s = session(77, v, 1, true);
            tap(&mut s, "A");
            if cancel {
                s.advance(590.);
                tap(&mut s, "jump");
            } else {
                for dt in [195., 160., 165., 155.] {
                    s.advance(dt);
                    tap(&mut s, "X");
                }
            }
            s.advance(4100.);
            let r = s.report();
            let fast = v == 1;
            let count = if !cancel {
                100
            } else if fast {
                52
            } else {
                20
            };
            assert_eq!(r.objects.len(), count + 1);
            assert_eq!(r.contacts.len(), count / 2 + 1);
            assert_eq!(r.objects[count].1, 21052);
            let at = if cancel {
                594.
            } else if fast {
                1271.
            } else {
                2739.
            };
            near(r.objects[count].0, at);
            near(r.contacts.last().unwrap().0, at + 426.);
            near(
                r.end[0].0,
                if cancel {
                    if fast { 712. } else { 769. }
                } else if fast {
                    1389.
                } else {
                    2869.
                },
            );
        }
    }
}

#[test]
fn b092_impact_blast_and_poison_have_separate_ranges_and_clocks() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(92, v, dir, bag);
            tap(&mut s, "A");
            s.advance(4380.);
            let r = s.report();
            let boxed = v == 1;
            let impact = bag && (v == 2 || dir == 1);
            let x = 613. + dir as f64 * if boxed { 250. } else { 182. };
            assert_eq!(s.world().actor().pose.x, x);
            assert_eq!(s.world().actor().pose.z, 0.);
            let mut hits = Vec::new();
            if boxed {
                assert_eq!(
                    r.objects.iter().map(|p| p.1).collect::<Vec<_>>(),
                    [109071759, 109071760, 25642]
                );
                if bag {
                    hits.push(563.);
                }
                if impact {
                    hits.extend([563., 1062., 1566., 2068., 2570.]);
                }
                near(r.end[0].0, 555.);
            } else {
                assert_eq!(
                    r.objects.iter().map(|p| p.1).collect::<Vec<_>>(),
                    [26049, 25642]
                );
                let at = if impact { 967. } else { 955. };
                check_times(r.objects.iter().map(|p| p.0), &[at, at + 236.]);
                if impact {
                    hits.push(499.);
                }
                if bag {
                    hits.extend((0..5).map(|i| at + 8. + i as f64 * 50.));
                    hits.extend((0..7).map(|i| at + 243. + i as f64 * 502.));
                }
                near(r.end[0].0, at + 521.);
            }
            check_times(r.contacts.iter().map(|p| p.0), &hits);
        }
    }
}

#[test]
fn b092_down_and_air_casts_stay_in_place_and_only_air_skips_the_normal_ascent() {
    for v in 0..3 {
        for air in [false, true] {
            let mut s = session(92, v, 1, true);
            if air {
                tap(&mut s, "jump");
                s.advance(240.);
            } else {
                s.input("down", true);
            }
            let z = s.world().actor().pose.z;
            tap(&mut s, "A");
            s.input("down", false);
            s.advance(211.);
            let boxed = v == 1;
            let p = s.world().actor().pose;
            assert_eq!(p.x, 613.);
            assert!(
                (p.z - if boxed {
                    220.
                } else if air {
                    z
                } else {
                    66.
                })
                .abs()
                    < 1.
            );
            if boxed {
                let b = &s.world().objects()[0].track;
                assert_eq!(b.pose.x, 613.);
                assert!(b.pose.z.abs() < 6., "{}", b.pose.z);
            }
            s.advance(4180.);
            let r = s.report();
            let base = if air { 240. } else { 0. };
            let t = if boxed {
                555.
            } else if air {
                817.
            } else {
                895.
            };
            near(r.objects[usize::from(boxed)].0, base + t);
            assert_eq!(r.contacts.len(), if boxed { 6 } else { 13 });
            assert_eq!(s.world().actor().pose.z, 0.);
            assert_eq!(s.world().actor().pose.x, 613.);
        }
    }
}

#[test]
fn b092_wide_ground_objects_scale_their_local_boxes_once() {
    let mut s = session(92, 2, 1, true);
    tap(&mut s, "A");
    s.advance(1030.);
    let bounds = dnf_sim::world::attack_bounds(&s.world().objects()[0].track);
    assert_eq!(bounds[0][3] - bounds[0][0], 993.);
    s.advance(800.);
    let bounds = dnf_sim::world::attack_bounds(&s.world().objects()[0].track);
    assert!(((bounds[0][3] - bounds[0][0]) - 862.5).abs() <= 1.);
}

#[test]
fn b099_the_grab_gate_controls_recovery_and_the_delayed_explosion() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(99, v, dir, bag);
            tap(&mut s, "A");
            s.advance(135.);
            s.input("A", true);
            s.input("A", false);
            s.advance(1850.);
            let r = s.report();
            let hit = dir == 1 && bag;
            check_times(
                r.contacts.iter().map(|h| h.0),
                if hit { &[87., 364.] } else { &[] },
            );
            near(r.end[0].0, if hit { 244. } else { 320. });
            assert_eq!(r.objects.len(), usize::from(hit));
            assert_eq!(r.begin.len(), 1);
            if hit {
                assert_eq!(r.objects[0].1, 21046);
                near(r.objects[0].0, 243.);
                near(r.removals[0].0, 1327.);
                assert!(
                    r.effects
                        .iter()
                        .any(|p| p.1.ends_with("/explosionback_00.ani"))
                );
            }
        }
    }
}

#[test]
fn b099_only_one_grab_but_the_explosion_can_reach_more_than_one_target() {
    for v in 0..3 {
        let mut scene = session(99, v, 1, true).scene().clone();
        scene.options["targets"] =
            json!([{"x":713,"y":255,"mode":"lock"},{"x":730,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(300.);
        let blast = &s.world().objects()[0].track;
        assert_eq!(blast.scale, if v == 1 { 1.5 } else { 1.25 });
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        check_times(r.contacts.iter().map(|h| h.0), &[87., 364., 364.]);
    }
}

#[test]
fn b104_only_a_connected_finish_stops_the_actor_and_the_bricks_work_after_recovery() {
    for v in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(104, v, dir, bag);
            tap(&mut s, "A");
            s.advance(3500.);
            let r = s.report();
            let front = dir == 1 && bag;
            let mut hits = Vec::new();
            if front {
                hits.push(266.);
            }
            if v == 1 {
                if front {
                    hits.push(563.);
                }
                check_times(
                    r.objects.iter().filter(|o| o.1 == 21121).map(|o| o.0),
                    &[560., 679., 802., 921., 1043.],
                );
            } else if bag {
                if v == 0 && front {
                    hits.push(557.);
                }
                let start = if v == 2 { 2013. } else { 619. };
                hits.extend((0..5).map(|i| start + i as f64 * 121.));
            }
            assert_eq!(r.objects.len(), if v == 1 { 7 } else { 2 });
            assert_eq!(r.objects[1].1, if v == 2 { 109128822 } else { 21102 });
            check_times(r.contacts.iter().map(|c| c.0), &hits);
            near(
                r.end[0].0,
                if v == 2 {
                    445.
                } else if v == 0 && front {
                    940.
                } else {
                    743.
                },
            );
            assert!(s.world().objects().is_empty());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn b104_direction_is_read_after_ready_and_only_vp1_can_start_in_midair() {
    for v in 0..3 {
        for (key, dx) in [("right", 146.), ("left", 0.), ("down", 0.)] {
            let mut s = session(104, v, 1, true);
            if key != "left" {
                s.input(key, true);
                s.advance(65.);
            }
            let x = s.world().actor().pose.x;
            tap(&mut s, "A");
            s.advance(70.);
            if key == "left" {
                s.input(key, true);
            }
            s.advance(240.);
            s.input(key, false);
            assert!((s.world().actor().pose.x - x - dx).abs() < 1.);
            let brick = &s.world().objects()[1].track;
            assert!((brick.pose.x - x - 122. - dx).abs() < 2.);
            s.advance(2400.);
            assert_eq!(
                s.report().contacts.len(),
                if dx > 0. {
                    [5, 1, 5][v as usize]
                } else {
                    [7, 2, 6][v as usize]
                },
                "{v} {key} {x} {:?}",
                s.report().contacts
            );
        }
        let mut s = session(104, v, 1, true);
        tap(&mut s, "jump");
        s.advance(240.);
        assert_eq!(s.input("A", true), v == 1);
        if v == 1 {
            s.advance(1200.);
            let r = s.report();
            assert_eq!(r.objects.len(), 7);
            check_times(r.contacts.iter().map(|c| c.0), &[509., 807.]);
            near(r.end.last().unwrap().0, 983.);
            assert_eq!(s.world().actor().pose.z, 0.);
        }
    }
}

#[test]
fn b104_an_opening_punch_can_be_cancelled_before_the_jump() {
    for v in 0..3 {
        let mut s = session(104, v, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(3100.);
        let r = s.report();
        assert_eq!(r.contacts.len(), [8, 3, 7][v as usize]);
        assert_eq!(r.costs.len(), 1);
        near(r.objects[0].0, 382.);
    }
}

#[test]
fn b106_fast_ready_keeps_normal_kick_speed_and_only_contact_costs_300_ms() {
    for v in 0..3 {
        for (dir, bag, x) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(106, v, dir, bag);
            if x {
                tap(&mut s, "X");
                s.advance(122.);
            }
            tap(&mut s, "A");
            s.advance(1450.);
            let r = s.report();
            let hit = dir == 1 && bag;
            let start = if x { 122. } else { 0. };
            let release = start + if v == 1 { 206. } else { 310. };
            let kick = r.motions.last().unwrap();
            assert_eq!(kick.1.ends_with("attackvp_body.ani"), v == 2);
            near(kick.0, release);
            assert_eq!(kick.2, 1.);
            assert_eq!(r.motions[usize::from(x)].2, if v == 1 { 1.5 } else { 1. });
            near(
                r.end.last().unwrap().0,
                release + 363. + if hit { 300. } else { 0. },
            );
            assert_eq!(r.contacts.len(), usize::from(x) + usize::from(hit));
            if hit {
                near(r.contacts.last().unwrap().0, release + 8.);
            }
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|e| e.1.contains("/groundkick/"))
                    .count(),
                8
            );
            assert!(r.objects.is_empty());
        }
    }
}

#[test]
fn b114_snake_cave_needs_the_completed_stance_even_after_reset() {
    let mut s = session(114, 0, 1, true);
    let lead = SkillKey::new(1, 3, 59);
    let den = SkillKey::new(1, 3, 114);
    assert!(!s.press_skill(den, 0));
    assert!(s.press_skill(lead, 0));
    s.input("A", false);
    s.advance(580.);
    assert!(!s.press_skill(den, 0));
    s.advance(1520.);
    assert!(s.press_skill(den, 0));
    s.advance(1250.);
    assert_eq!(s.report().contacts.len(), 9);
    s.reset();
    assert!(!s.press_skill(den, 0));
    assert!(s.report().costs.is_empty());
}

#[test]
fn b114_the_stance_survives_jump_and_the_air_dive_starts_at_jump_height() {
    for (dir, bag, air) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(114, 0, dir, bag);
        let den = SkillKey::new(1, 3, 114);
        assert!(s.press_skill(SkillKey::new(1, 3, 59), 0));
        s.input("A", false);
        s.advance(2100.);
        assert!(s.select(den, 0));
        if air {
            tap(&mut s, "jump");
            s.advance(240.);
        }
        let start = if air { 2340. } else { 2100. };
        let z = s.world().actor().pose.z;
        assert!(s.press_skill(den, 0), "{:?}", s.report().refused);
        s.input("A", false);
        s.advance(282.);
        assert_eq!(s.world().actor().pose.z, z);
        s.advance(1400.);
        let r = s.report();
        assert_eq!(
            s.world().actor().pose.x,
            613. + dir as f64 * if air { 30. } else { 76. }
        );
        assert_eq!(s.world().actor().pose.z, 0.);
        let burst = if air { 453. } else { 469. };
        let contacts: Vec<_> = r
            .contacts
            .iter()
            .filter(|p| p.0 >= start)
            .map(|p| p.0 - start)
            .collect();
        assert_eq!(contacts.len(), if bag { 8 } else { 0 });
        for (i, at) in contacts.into_iter().enumerate() {
            near(at, burst + i as f64 * 63.);
        }
        near(
            r.end.last().unwrap().0 - start,
            if air { 1010. } else { 1023. },
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|p| p.1.contains("/snakecave"))
                .count(),
            21
        );
        assert_eq!(
            r.motions
                .iter()
                .filter(|m| m.1.contains("snakecavereadyair"))
                .count(),
            if air { 2 } else { 0 }
        );
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn b126_rising_overlap_selects_the_dive_without_counting_a_seventh_hit() {
    for (dir, bag, air, dx, time, first, wave) in [
        (1, true, false, 105., 1127., 424., 661.),
        (-1, true, false, 59., 1162., 533., 841.),
        (1, false, false, 59., 1158., 0., 0.),
        (1, true, true, 75., 998., 292., 529.),
        (-1, true, true, 75., 814., 0., 530.),
        (1, false, true, 28., 1026., 0., 0.),
    ] {
        let mut s = session(126, 0, dir, bag);
        let start = if air {
            tap(&mut s, "jump");
            s.advance(240.);
            240.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(2500.);
        let r = s.report();
        let p = s.world().actor().pose;
        assert!(
            (p.x - 613. - dir as f64 * dx).abs() <= 3.,
            "{dir} bag={bag} air={air} x={}",
            p.x
        );
        assert_eq!(p.z, 0.);
        let dive = bag && (dir == 1 || air);
        assert_eq!(
            r.motions.last().unwrap().1.ends_with("attackb_body.ani"),
            dive
        );
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 109064734);
        let mut expected = Vec::new();
        if first > 0. {
            expected.push(first);
        }
        if bag {
            expected.extend((0..5).map(|i| wave + 100. * i as f64));
        }
        check_times(r.contacts.iter().map(|t| t.0 - start), &expected);
        near(r.end.last().unwrap().0 - start, time);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn b126_forward_leap_can_pass_the_bag_without_freezing_the_dive() {
    let mut s = session(126, 0, 1, true);
    s.input("right", true);
    s.advance(65.);
    tap(&mut s, "A");
    s.advance(430.);
    s.input("right", false);
    s.advance(1700.);
    let r = s.report();
    assert!((s.world().actor().pose.x - 892.).abs() < 7.);
    near(r.end[0].0 - 65., 946.);
    check_times(
        r.contacts.iter().map(|h| h.0 - 65.),
        &[665., 766., 864., 964., 1064.],
    );
}

#[test]
fn b127_chaos_tracks_the_fog_victim_without_turning_or_moving_in_an_empty_room() {
    for air in [false, true] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(127, 0, dir, bag);
            let start = if air {
                tap(&mut s, "jump");
                s.advance(220.);
                220.
            } else {
                0.
            };
            let z = s.world().actor().pose.z;
            tap(&mut s, "A");
            s.advance(510.);
            assert_eq!(s.world().actor().pose.z, z);
            assert_eq!(s.world().objects()[0].track.pose.z, 0.);
            s.advance(5360.);
            let p = s.world().actor().pose;
            assert_eq!(
                (p.x, p.y, p.z, p.dir),
                if bag {
                    (713., 256., 0., dir)
                } else {
                    (613., 255., 0., dir)
                }
            );
            let r = s.report();
            assert_eq!(r.objects.iter().filter(|o| o.1 == 109064789).count(), 4);
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 30582).count(),
                if bag { 2 } else { 0 }
            );
            let hits = [
                if air { 446. } else { 488. },
                1127.,
                1488.,
                1967.,
                2067.,
                2167.,
                2267.,
                2367.,
                2467.,
                2567.,
                2667.,
                5267.,
            ];
            check_times(
                r.contacts.iter().map(|c| c.0 - start),
                if bag { &hits } else { &[] },
            );
            near(r.end.last().unwrap().0 - start, 5707.);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn b127_chaos_after_snake_cave_still_uses_the_target_instead_of_a_fixed_dash() {
    let mut scene = session(127, 0, 1, true).scene().clone();
    scene.options["mp"] = 50000.into();
    let mut s = Session::new(crate::media(), scene).unwrap();
    for (id, wait) in [(59, 2100.), (114, 3600.), (127, 6000.)] {
        assert!(
            s.press_skill(SkillKey::new(1, 3, id), 0),
            "{id}: {:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(wait);
    }
    assert_eq!(s.world().actor().pose.x, 713.);
    let r = s.report();
    assert_eq!(r.contacts.iter().filter(|p| p.0 > 5700.).count(), 12);
}

#[test]
fn b130_pounce_strikes_the_traversed_line_at_the_end_of_the_dash() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(130, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(145.);
        assert!(s.report().contacts.is_empty());
        s.advance(490.);
        let r = s.report();
        let hit = dir == 1 && bag;
        assert_eq!(s.world().actor().pose.x, 613. + 250. * dir as f64);
        assert_eq!(r.effects.len(), 3);
        check_times(
            r.contacts.iter().map(|h| h.0),
            if hit { &[175.] } else { &[] },
        );
        near(r.end[0].0, if hit { 462. } else { 409. });
    }
}

#[test]
fn b130_the_first_punch_and_crouch_can_both_lead_into_pounce() {
    for crouch in [true, false] {
        let mut s = session(130, 0, 1, true);
        let delay = if crouch {
            assert!(s.press_skill(SkillKey::new(1, 3, 2), 0));
            s.input("A", false);
            185.
        } else {
            tap(&mut s, "X");
            122.
        };
        s.advance(delay);
        assert!(
            s.press_skill(SkillKey::new(1, 3, 130), 0),
            "{:?}",
            s.report().refused
        );
        s.advance(560.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if crouch { 1 } else { 2 });
        near(r.contacts.last().unwrap().0, delay + 175.);
        near(r.end.last().unwrap().0, delay + 460.);
    }
}

#[test]
fn b130_sting_can_cancel_the_end_even_during_hit_stop_and_reverse_direction() {
    let sting = SkillKey::new(1, 3, 75);
    for (dir, bag, turn) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(130, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(65.);
        if turn {
            s.input("left", true);
        }
        s.advance(125.);
        assert!(s.press_skill(sting, 0), "{:?}", s.report().refused);
        s.input("A", false);
        s.advance(214.);
        if turn {
            s.input("left", false);
        }
        s.advance(360.);
        let r = s.report();
        assert_eq!(s.world().actor().pose.dir, if turn { -1 } else { dir });
        let expected: &[f64] = if turn {
            &[173., 280.]
        } else if dir == 1 && bag {
            &[173.]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|h| h.0), expected);
        near(r.end.last().unwrap().0, if turn { 583. } else { 512. });
    }
    let mut s = session(130, 0, 1, true);
    tap(&mut s, "A");
    s.advance(115.);
    assert!(!s.press_skill(sting, 0));
}
