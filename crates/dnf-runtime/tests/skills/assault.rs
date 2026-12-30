//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;
mod mounted;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(2, 5, id), variant).unwrap();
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
fn a342_dust_shoot_only_delays_the_projectile_when_the_opening_hit_connects() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(342, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(40.);
        let hit = dir > 0 && bag;
        assert_eq!(s.world().active().unwrap().freeze > 0., hit);
        s.advance(106.);
        let dust = &s.world().objects()[0].track;
        assert_eq!(dust.object, Some(490019023));
        assert_eq!(dust.pose.x, 613. + 230. * f64::from(dir));
        s.advance(2530.);
        let r = s.report();
        near(r.end[0].0, if hit { 545. } else { 529. });
        check_times(
            r.objects.iter().map(|e| e.0),
            &[if hit { 111. } else { 96. }],
        );
        check_times(
            r.contacts.iter().map(|e| e.0),
            if hit {
                &[31., 120., 153., 190., 229., 264., 305.]
            } else {
                &[]
            },
        );
        check_times(
            r.releases.iter().map(|e| e.0),
            if hit {
                &[530., 655., 826.]
            } else {
                &[515., 640., 811.]
            },
        );
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn a358_suppress_only_strikes_crossed_targets_and_keeps_the_dash_sparks() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(358, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(98.);
        assert_eq!(
            s.world().actor().pose.x,
            if dir == 1 { 1063. } else { 203. }
        );
        s.advance(1030.);
        let r = s.report();
        let hit = bag && dir == 1;
        check_times(
            r.contacts.iter().map(|o| o.0),
            if hit { &[27.] } else { &[] },
        );
        near(r.end[0].0, 280.);
        assert_eq!(r.objects.len(), usize::from(hit));
        assert_eq!(r.effects.len(), if hit { 8 } else { 7 });
        assert_eq!(r.releases.len(), r.effects.len());
        assert!(
            r.missing.is_empty() && s.world().objects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn a358_recovery_accepts_the_stock_or_a_facing_pistol_shot() {
    for (dir, at, turn, extra) in [
        (1, 110., "left", true),
        (1, 245., "left", true),
        (1, 160., "right", false),
        (-1, 160., "right", false),
    ] {
        let mut s = session(358, 0, dir, true);
        tap(&mut s, "A");
        s.advance(82.);
        s.input(turn, true);
        s.advance(at - 82.);
        tap(&mut s, "X");
        s.input(turn, false);
        s.advance(1120.);
        let r = s.report();
        check_times(
            r.objects.iter().filter(|o| o.1 == 22004).map(|o| o.0),
            &[at + 114.],
        );
        assert_eq!(
            r.contacts.len(),
            usize::from(dir > 0) + usize::from(extra),
            "{:?}",
            r.contacts
        );
        if extra {
            near(r.contacts[1].0, at + 363.);
        }
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
    let mut s = session(358, 0, 1, true);
    tap(&mut s, "A");
    s.advance(55.);
    assert!(s.press_skill(SkillKey::new(2, 5, 363), 0));
    s.advance(900.);
    let r = s.report();
    assert_eq!(r.begin.iter().map(|o| o.1).collect::<Vec<_>>(), [358, 363]);
    assert_eq!(r.contacts.len(), 1);
}

#[test]
fn a360_only_follows_the_radar_shots_that_hit_and_keeps_its_own_source() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(360, 0, dir, bag);
        assert!(!s.press_skill(SkillKey::new(2, 5, 360), 0));
        tap(&mut s, "A");
        s.advance(2300.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 372)]);
        let hit = dir > 0 && bag;
        near(r.end[0].0, if hit { 1292. } else { 750. });
        assert!(r.objects.iter().all(|o| o.1 == 30582));
        assert_eq!(r.objects.len(), if hit { 20 } else { 0 });
        assert_eq!(r.removals.len(), r.objects.len());
        let sources: Vec<_> = s
            .events()
            .iter()
            .filter(|e| matches!(e.kind, dnf_sim::world::EventKind::Accept { .. }))
            .map(|e| e.skill.id)
            .collect();
        if hit {
            assert_eq!(sources, [372, 360].repeat(10));
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[
                    404., 410., 452., 461., 506., 515., 561., 570., 615., 622., 669., 677., 724.,
                    732., 777., 785., 832., 839., 886., 894.,
                ],
            );
        } else {
            assert!(sources.is_empty());
        }
        assert!(r.missing.is_empty());
    }
}

#[test]
fn a362_burst_bomb_flies_to_the_target_or_range_limit_and_only_the_blast_hits() {
    for (dir, bag, at, x, end) in [
        (1, true, 207., 740., 1048.),
        (-1, true, 397., 225., 1237.),
        (1, false, 480., 1114., 1321.),
    ] {
        let mut s = session(362, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(at + 60.);
        let bomb = &s.world().objects()[0].track;
        assert!(bomb.stage.motion.ends_with("boom_11.ani"));
        assert!((bomb.pose.x - x).abs() < 3., "{:?}", bomb.pose);
        s.advance(1300.);
        let r = s.report();
        let hit = dir > 0 && bag;
        near(r.end[0].0, if hit { 452. } else { 437. });
        near(r.actor[0], 613. - 30. * f64::from(dir));
        check_times(
            r.contacts.iter().map(|e| e.0),
            if hit { &[69., 215.] } else { &[] },
        );
        check_times(
            r.effects
                .iter()
                .filter(|o| o.1.ends_with("boom_00.ani"))
                .map(|o| o.0),
            &[at],
        );
        near(r.removals[0].0, end);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn a363_stock_freezes_on_contact_only_and_can_turn_during_suppress_recovery() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(363, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(102.);
        let hit = dir > 0 && bag;
        assert_eq!(s.world().active().unwrap().freeze > 0., hit);
        s.advance(800.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|c| c.0),
            if hit { &[78.] } else { &[] },
        );
        near(r.end[0].0, if hit { 410. } else { 359. });
        check_times(
            r.effects.iter().map(|e| e.0),
            if hit { &[34., 78.] } else { &[33.] },
        );
        assert_eq!(r.effects.len(), r.releases.len());
        assert!(r.missing.is_empty());
    }
    let mut s = session(358, 0, 1, true);
    tap(&mut s, "A");
    s.advance(82.);
    s.input("left", true);
    s.advance(135.);
    assert!(s.press_skill(SkillKey::new(2, 5, 363), 0));
    s.advance(290.);
    s.input("left", false);
    s.advance(720.);
    let r = s.report();
    near(r.end[1].0, 577.);
    assert_eq!(s.world().actor().pose.dir, -1);
    assert_eq!(r.contacts.len(), 1);
}

#[test]
fn a364_body_bunker_stays_at_the_deploy_site_then_plays_the_whole_ending() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(364, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1090.);
        assert!(
            s.world().objects()[0]
                .track
                .stage
                .motion
                .ends_with("/shield_00.ani")
        );
        s.input("right", true);
        s.advance(2250.);
        s.input("right", false);
        let shield = &s.world().objects()[0].track;
        assert_eq!(shield.pose.x, 613. + 60. * f64::from(dir));
        assert_eq!(shield.pose.y, 256.);
        assert_ne!(shield.pose.x, s.world().actor().pose.x);
        s.advance(860.);
        let shield = &s.world().objects()[0].track;
        assert!(shield.stage.motion.ends_with("/lightend_00.ani"));
        near(shield.elapsed, 48.);
        assert!((shield.scale - 1.1).abs() < 0.001);
        s.advance(500.);
        let r = s.report();
        near(r.end[0].0, 387.);
        let hit = dir > 0 && bag;
        check_times(
            r.contacts.iter().map(|e| e.0),
            if hit { &[161.] } else { &[] },
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.contains("arcdischarge_charging"))
                .count(),
            usize::from(hit)
        );
        check_times(r.removals.iter().map(|o| o.0), &[4552.]);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn a365_heart_drive_activates_during_the_second_stage_then_accepts_two_pistol_cycles() {
    let mut s = session(365, 0, 1, true);
    tap(&mut s, "A");
    s.advance(145.);
    assert!(!s.world().has("heartDrive"));
    s.advance(50.);
    assert!(s.world().has("heartDrive"));
    for at in [940., 1100., 1260., 1420., 1580.] {
        s.advance(at - s.world().time());
        tap(&mut s, "X");
    }
    s.advance(1600.);
    let r = s.report();
    near(r.buffs[0].0, 164.);
    check_times(r.end.iter().map(|e| e.0), &[516., 1355., 1836.]);
    check_times(r.contacts.iter().map(|o| o.0), &[987., 1134., 1466., 1616.]);
    check_times(
        r.objects.iter().filter(|o| o.1 == 22004).map(|o| o.0),
        &[1130., 1610.],
    );
    assert!(r.missing.is_empty() && r.refused.is_empty() && s.world().objects().is_empty());
    s.reset();
    assert!(!s.world().has("heartDrive"));
}

#[test]
fn a367_shotgun_loses_only_the_close_hit_after_turning_out_of_suppress() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(367, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1650.);
        let r = s.report();
        let hit = dir > 0 && bag;
        check_times(
            r.objects.iter().map(|e| e.0),
            if hit {
                &[162., 365., 569.]
            } else {
                &[148., 352., 562.]
            },
        );
        check_times(
            r.contacts.iter().map(|e| e.0),
            if hit { &[31., 165., 368., 572.] } else { &[] },
        );
        near(r.end[0].0, if hit { 938. } else { 926. });
        assert_eq!(r.removals.len(), 3);
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
    for (at, key, hits) in [
        (160., "right", vec![23.]),
        (160., "left", vec![26., 312., 515., 721.]),
        (217., "left", vec![25., 373., 577., 780.]),
    ] {
        let mut s = session(358, 0, 1, true);
        tap(&mut s, "A");
        s.advance(82.);
        s.input(key, true);
        s.advance(at - 82.);
        assert!(s.press_skill(SkillKey::new(2, 5, 367), 0));
        s.advance(300.);
        s.input(key, false);
        s.advance(1400.);
        let r = s.report();
        check_times(r.contacts.iter().map(|e| e.0), &hits);
        assert!(r.refused.is_empty());
    }
}

#[test]
fn a368_neodymium_fusee_holds_its_release_point_while_the_gunner_moves() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(368, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(450.);
        s.input("left", true);
        s.advance(790.);
        s.input("left", false);
        assert!(s.world().actor().pose.x < 613.);
        assert_eq!(s.world().objects().len(), 2);
        for o in s.world().objects() {
            assert_eq!([o.track.pose.x, o.track.pose.y], [613., 254.]);
        }
        s.advance(890.);
        let r = s.report();
        near(r.end[0].0, 401.);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109079653, 109079654]
        );
        check_times(r.objects.iter().map(|o| o.0), &[370., 1094.]);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if dir > 0 && bag {
                &[1098., 1167., 1236.]
            } else {
                &[]
            },
        );
        check_times(
            r.effects.iter().map(|o| o.0),
            &[130., 359., 359., 1097., 1140., 1182., 1224., 1224.],
        );
        check_times(r.removals.iter().map(|o| o.0), &[1534., 1552.]);
        check_times(
            r.releases.iter().map(|o| o.0),
            &[815., 1009., 1368., 1618., 1665., 1665., 1701., 1784.],
        );
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn a369_hit_confirm_expires_and_the_short_route_still_needs_a_target() {
    for vp in 0..3 {
        for (bag, dir) in [(false, 1), (true, -1), (true, 1)] {
            let mut s = session(369, vp, dir, bag);
            if vp != 1 || !bag {
                assert!(!s.input("A", true));
                assert!(s.report().begin.is_empty() && s.world().cooldown(369) == 0.);
                continue;
            }
            tap(&mut s, "A");
            s.advance(1140.);
            let r = s.report();
            check_times(r.contacts.iter().map(|o| o.0), &[73.]);
            near(r.end[0].0, 239.);
            assert_eq!(s.world().actor().pose.x, 568.);
            assert!(
                r.missing.is_empty() && s.world().objects().is_empty(),
                "{:?}",
                r.missing
            );
        }
        for at in [5080., 5290.] {
            let mut s = session(369, vp, 1, true);
            tap(&mut s, "X");
            s.advance(at);
            assert_eq!(s.input("A", true), vp == 1 || at == 5080., "{vp} {at}");
        }
    }
}
#[test]
fn a369_can_break_the_pistol_or_turn_back_after_suppress() {
    for (vp, at, times) in [
        (0, 245., &[38., 180., 282., 673.][..]),
        (1, 245., &[44., 189., 319.]),
        (2, 245., &[47., 187., 284., 651.]),
        (0, 100., &[37., 140., 526.]),
    ] {
        let mut s = session(369, vp, 1, true);
        tap(&mut s, "X");
        s.advance(at);
        tap(&mut s, "A");
        assert_eq!(
            s.world().cooldown(369),
            if vp == 2 { 9100. } else { 13000. }
        );
        s.advance(1620.);
        let r = s.report();
        check_times(r.contacts.iter().map(|o| o.0), times);
        assert_eq!(s.world().actor().pose.x, if vp == 1 { 568. } else { 553. });
        assert_eq!(s.world().has("breachSpeed"), vp == 2);
        if vp == 2 {
            tap(&mut s, "X");
            assert!(s.report().motions.last().unwrap().2 > 2.56);
            s.advance(9000.);
            assert!(!s.world().has("breachSpeed"));
            tap(&mut s, "X");
            assert_eq!(s.report().motions.last().unwrap().2, 2.56);
        }
        assert!(
            r.missing.is_empty() && s.world().objects().is_empty(),
            "{:?}",
            r.missing
        );
    }
    let mut s = session(358, 0, 1, true);
    tap(&mut s, "A");
    s.advance(160.);
    assert!(s.press_skill(SkillKey::new(2, 5, 369), 0));
    s.advance(1400.);
    check_times(s.report().contacts.iter().map(|o| o.0), &[23., 209., 583.]);
    assert_eq!(s.world().actor().pose.x, 873.);
    assert_eq!(s.world().actor().pose.dir, -1);
}

#[test]
fn a370_kick_shock_wave_holds_once_and_submunitions_finish_after_the_actor() {
    for vp in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(370, vp, dir, bag);
            tap(&mut s, "A");
            assert_eq!(
                s.world().cooldown(370),
                if vp == 1 { 30000. } else { 15000. }
            );
            s.advance(1050.);
            let hit = dir > 0 && bag;
            if bag {
                let status = &s.world().targets()[0].statuses;
                if hit && vp == 2 {
                    near(status["immobile"], 1840.);
                } else {
                    assert!(!status.contains_key("immobile"));
                }
            }
            s.advance(1600.);
            let r = s.report();
            near(r.end[0].0, 609.);
            assert!(r.objects.iter().map(|o| o.1).eq([490019024, 490019025]));
            check_times(
                r.contacts.iter().map(|o| o.0),
                if hit {
                    &[343., 590., 700., 821., 941.]
                } else {
                    &[]
                },
            );
            assert_eq!(
                r.effects.len(),
                if vp == 2 { 8 + usize::from(hit) } else { 5 }
            );
            assert_eq!(r.releases.len(), r.effects.len());
            near(r.releases.last().unwrap().0, 2473.);
            assert!(
                s.world().objects().is_empty() && r.missing.is_empty(),
                "{:?}",
                r.missing
            );
            assert!(
                s.world()
                    .targets()
                    .iter()
                    .all(|q| !q.statuses.contains_key("immobile"))
            );
        }
    }
}

#[test]
fn a370_only_the_wide_route_reaches_the_far_edge_with_all_five_hits() {
    for vp in 0..3 {
        let mut scene = Scenario::new(SkillKey::new(2, 5, 370), vp).unwrap();
        // Left edge 1150 is outside the ordinary wave (1125) and
        // inside the +30% wave (1195).
        scene.options["targets"] = json!([{"x":1203,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        assert_eq!(
            s.report().contacts.len(),
            if vp == 1 { 5 } else { 0 },
            "vp {vp}"
        );
    }
}

#[test]
fn a371_leap_and_forward_blast_use_different_impact_points() {
    for vp in 0..3 {
        for (dir, bag, run) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(371, vp, dir, bag);
            if run {
                s.input("right", true);
            }
            tap(&mut s, "A");
            s.input("right", false);
            s.advance(450.);
            let x = if run && vp != 1 { 863. } else { 613. };
            assert_eq!(s.world().actor().pose.x, x);
            assert_eq!(
                s.world().objects()[0].track.pose.x,
                if vp == 1 {
                    x + 410. * f64::from(dir)
                } else {
                    x
                }
            );
            assert_eq!(
                s.world().active().unwrap().stage.reduction,
                if vp == 1 { 0.9 } else { 0. }
            );
            s.advance(3700.);
            let r = s.report();
            let times: &[f64] = if !bag || vp == 1 && dir < 0 {
                &[]
            } else {
                match vp {
                    0 => &[344., 452., 573., 957., 990., 1040.],
                    1 => &[252., 344., 444., 545., 645., 1136., 1179., 1230.],
                    _ => &[337., 453., 575.],
                }
            };
            check_times(r.contacts.iter().map(|o| o.0), times);
            near(r.end[0].0, if vp == 1 { 978. } else { 1105. });
            assert_eq!(r.objects.len(), if vp == 2 { 1 } else { 2 });
            assert_eq!(r.objects.len(), r.removals.len());
            assert_eq!(r.releases.len(), r.effects.len());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn a371_only_vp1_works_mid_jump_and_the_last_blast_can_land_after_landing() {
    for vp in 0..3 {
        let mut s = session(371, vp, 1, true);
        tap(&mut s, "jump");
        s.advance(300.);
        assert!(s.world().actor().pose.z > 0.);
        if vp != 1 {
            assert!(!s.input("A", true));
            assert_eq!(s.world().cooldown(371), 0.);
            continue;
        }
        tap(&mut s, "A");
        s.advance(360.);
        assert_eq!(s.world().actor().pose.z, 220.);
        assert_eq!(s.world().objects()[0].track.pose.z, 0.);
        s.advance(3300.);
        let r = s.report();
        assert_eq!(s.world().actor().pose.z, 0.);
        near(r.end[1].0, 1352.);
        check_times(
            r.contacts.iter().map(|o| o.0),
            &[582., 679., 778., 878., 986., 1437., 1479., 1533.],
        );
        assert!(
            r.missing.is_empty() && s.world().objects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn a372_only_the_wide_scan_finds_the_bag_behind_the_caster() {
    for vp in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(372, vp, dir, bag);
            tap(&mut s, "A");
            assert_eq!(s.world().active().unwrap().stage.invincible, vp == 1);
            s.advance(2100.);
            let r = s.report();
            let hit = bag && (dir > 0 || vp == 1);
            let pulses = if !hit {
                0
            } else if vp == 2 {
                20
            } else {
                15
            };
            assert_eq!(r.contacts.len(), pulses);
            assert_eq!(r.objects.len(), pulses);
            assert_eq!(r.removals.len(), pulses);
            assert_eq!(r.effects.len(), if vp == 1 { 7 } else { 6 });
            assert_eq!(r.releases.len(), r.effects.len());
            near(
                r.end[0].0,
                if !hit {
                    752.
                } else if vp == 2 {
                    1289.
                } else {
                    1564.
                },
            );
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            if hit {
                near(s.world().cooldown(372), 37900.);
                if vp != 2 {
                    assert!(
                        s.events()
                            .iter()
                            .filter(|e| matches!(e.kind, dnf_sim::world::EventKind::Accept { .. }))
                            .all(|e| e.skill.id == 372)
                    );
                    check_times(
                        r.contacts.iter().map(|o| o.0),
                        &[
                            411., 456., 511., 565., 619., 673., 728., 782., 836., 890., 944., 998.,
                            1052., 1105., 1160.,
                        ],
                    );
                }
            } else {
                near(s.world().cooldown(372), 3295.);
                s.advance(3000.);
                assert!(!s.input("A", true));
                s.input("A", false);
                s.advance(460.);
                tap(&mut s, "A");
            }
        }
    }
}

#[test]
fn a374_death_field_charges_on_the_first_hit_only_and_blocks_recovery_cancels() {
    for (dir, bag, lead) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(374, 0, dir, bag);
        let delay = if lead {
            tap(&mut s, "X");
            s.advance(122.);
            122.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(3900.);
        assert!(!s.press_skill(SkillKey::new(2, 5, 363), 0));
        s.advance(2100.);
        let r = s.report();
        let hit = dir > 0 && bag;
        if lead {
            near(r.contacts[0].0, 38.);
            assert_eq!(r.end[0].2, "chain");
        }
        check_times(
            r.contacts
                .iter()
                .skip(usize::from(lead))
                .map(|o| o.0 - delay),
            if hit {
                &[
                    1101., 1243., 1290., 1339., 1388., 1902., 2185., 2467., 2753., 3826.,
                ]
            } else {
                &[]
            },
        );
        check_times(
            r.releases.iter().map(|o| o.0 - delay),
            if hit {
                &[1595., 3769., 3799., 3906., 5587., 5767.]
            } else {
                &[3768., 3797., 3905., 5588., 5767.]
            },
        );
        assert_eq!(r.objects.len(), 3);
        assert_eq!(r.removals.len(), 3);
        near(r.end.last().unwrap().0 - delay, 4059.);
        assert!(
            r.missing.is_empty() && s.world().effects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn a375_kick_only_tracks_on_vp1_and_can_discharge_without_a_kick_contact() {
    for vp in 0..3 {
        for (x, y, dir, bag) in [
            (613, 255, 1, true),
            (613, 255, -1, true),
            (613, 170, 1, true),
            (482, 255, -1, true),
            (613, 170, 1, false),
            (482, 255, -1, false),
        ] {
            let mut scene = Scenario::new(SkillKey::new(2, 5, 375), vp).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            scene.options["x"] = x.into();
            scene.options["y"] = y.into();
            scene.options["targets"] = if bag {
                json!([{"x":713,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(755.);
            let seek = vp == 1 && bag;
            let pose = s.world().actor().pose;
            assert_eq!(
                (pose.x, pose.y, pose.dir),
                if seek {
                    (613., 256., 1)
                } else {
                    (x as f64, y as f64, dir)
                }
            );
            if seek {
                near(s.world().targets()[0].statuses["immobile"], 2210.);
            }
            s.advance(1800.);
            let r = s.report();
            let kick = bag && (x == 613 || seek);
            let arc = vp == 2 && (kick || dir < 0);
            assert_eq!(
                r.objects.len(),
                1 + usize::from(arc),
                "{vp} {x} {y} {dir} {bag}"
            );
            assert_eq!(r.removals.len(), r.objects.len());
            let mut sources = Vec::new();
            let mut times = Vec::new();
            if kick {
                sources.push(375);
                times.push(if vp == 2 { 434. } else { 211. });
            }
            if arc && bag {
                sources.push(400);
                times.push(546.);
            }
            assert_eq!(
                s.events()
                    .iter()
                    .filter(|e| matches!(e.kind, dnf_sim::world::EventKind::Accept { .. }))
                    .map(|e| e.skill.id)
                    .collect::<Vec<_>>(),
                sources,
                "{vp} {x} {y} {dir} {bag}"
            );
            check_times(r.contacts.iter().map(|o| o.0), &times);
            near(r.end[0].0, if vp == 2 { 680. } else { 451. });
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|e| e.1.ends_with("charging_01.ani"))
                    .count(),
                usize::from(kick)
            );
            assert!(
                r.missing.is_empty() && s.world().effects().is_empty(),
                "{:?}",
                r.missing
            );
        }
    }
}

#[test]
fn a376_only_shots_and_the_final_explosion_deal_damage_at_the_original_site() {
    for vp in 0..3 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(376, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(1100.);
            assert!(s.report().contacts.is_empty());
            s.input("right", true);
            s.advance(2300.);
            s.input("right", false);
            let obj = &s.world().objects()[0].track;
            assert_eq!(obj.pose.x, 613. + 80. * dir as f64);
            s.advance(5700.);
            let r = s.report();
            assert!(
                r.objects.iter().map(|o| o.1).eq([109079651, 109079652]),
                "{:?}",
                r.objects
            );
            near(r.objects[1].0, if vp == 1 { 7560. } else { 4242. });
            assert_eq!(r.removals.len(), 2);
            near(r.removals[1].0, if vp == 1 { 8710. } else { 5395. });
            let mut times = vec![];
            if bag {
                if dir == 1 {
                    for n in 0..if vp == 2 { 15 } else { 30 } {
                        times.push(1282. + 80. * n as f64);
                    }
                }
                times.push(if vp == 1 { 7570. } else { 4246. });
            }
            check_times(r.contacts.iter().map(|o| o.0), &times);
            assert_eq!(r.releases.len(), r.effects.len());
            assert!(
                r.missing.is_empty() && s.world().objects().is_empty(),
                "{:?}",
                r.missing
            );
        }
    }
}

#[test]
fn a376_two_charges_reject_the_third_cast_without_cancelling_pending_explosions() {
    let mut s = session(376, 2, 1, true);
    tap(&mut s, "A");
    s.advance(3600.);
    tap(&mut s, "A");
    s.advance(3600.);
    assert!(!s.input("A", true));
    s.input("A", false);
    near(s.world().cooldown(376), 17800.);
    s.advance(2240.);
    let r = s.report();
    assert_eq!(r.begin.len(), 2);
    assert_eq!(r.contacts.len(), 32);
    assert_eq!(r.objects.len(), 4);
    assert_eq!(r.removals.len(), 4);
    assert_eq!(r.contacts.iter().filter(|o| o.0 >= 7200.).count(), 1);
    near(r.contacts.last().unwrap().0, 7846.);
}

#[test]
fn a376_protection_requires_a_deployed_shield_and_the_caster_inside_it() {
    for (vp, walk, when) in [
        (0, false, 1550.),
        (1, false, 1550.),
        (2, false, 1550.),
        (1, false, 750.),
        (1, true, 2400.),
        (1, false, 7700.),
    ] {
        let mut s = session(376, vp, 1, true);
        tap(&mut s, "A");
        s.advance(550.);
        if walk {
            s.input("right", true);
        }
        s.advance(when - 550.);
        if walk {
            s.input("right", false);
        }
        assert!(s.press_skill(SkillKey::new(2, 5, 363), 0));
        let hp = s.world().actor().hp;
        tap(&mut s, "shift");
        let guard = when == 1550.;
        assert_eq!(s.world().active().is_some(), guard, "{vp} {when}");
        assert_eq!(
            hp - s.world().actor().hp,
            if guard && vp == 1 { 400 } else { 500 }
        );
    }
}

#[test]
fn a378_walker_fires_while_idle_pursues_from_behind_and_only_vp1_outlives_the_timer() {
    for vp in 0..2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(378, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(4400.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            let times: Vec<_> = r
                .objects
                .iter()
                .filter(|o| o.1 == 490018450)
                .map(|o| o.0)
                .collect();
            if !bag {
                assert!(times.is_empty());
                continue;
            }
            check_times(
                times.into_iter(),
                if dir == 1 {
                    &[1052., 1052., 1752., 2456., 3159., 3863.]
                } else {
                    &[1556., 2263., 2962., 3667., 4365.]
                },
            );
            assert_eq!(r.contacts.len(), if dir == 1 { 24 } else { 17 });
            if dir < 0 {
                continue;
            }
            s.advance(29360.);
            let r = s.report();
            assert_eq!(r.contacts.len(), if vp == 0 { 172 } else { 192 });
            if vp == 0 {
                let gone = r.removals.iter().find(|o| o.1 == 490018020).unwrap().0;
                near(gone, 31550.);
                assert!(s.world().objects().is_empty());
            } else {
                assert!(r.contacts.last().unwrap().0 > 33400.);
                assert!(
                    s.world()
                        .objects()
                        .iter()
                        .any(|o| o.track.object == Some(490018020))
                );
            }
        }
    }
}
#[test]
fn a378_beacon_explodes_once_and_the_boost_expires() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(378, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(3200.);
        let r = s.report();
        assert!(r.objects.iter().map(|o| o.1).eq([490018021, 109129242]));
        check_times(
            r.contacts.iter().map(|o| o.0),
            if dir > 0 && bag { &[1513.] } else { &[] },
        );
        assert!(
            r.missing.is_empty() && s.world().objects().is_empty(),
            "{:?}",
            r.missing
        );
        assert!(s.world().has("walkerDetonation"));
        assert!(!s.input("A", true));
        s.input("A", false);
        assert!(s.press_skill(SkillKey::new(2, 5, 372), 0));
        near(s.world().cooldown(372), 28000.);
        s.advance(29000.);
        assert!(!s.world().has("walkerDetonation"));
    }
}

#[test]
fn a378_mounted_gun_single_and_double_jump_restore_the_same_walker() {
    for vp in 0..2 {
        for double in [false, true] {
            let mut s = session(378, vp, 1, true);
            tap(&mut s, "A");
            s.advance(2350.);
            let mp = s.world().actor().mp;
            tap(&mut s, "A");
            s.advance(680.);
            assert!(s.world().has("walkerRide"));
            tap(&mut s, "X");
            s.advance(670.);
            tap(&mut s, "jump");
            let mut peak: f64 = 0.;
            for step in 0..160 {
                match step {
                    24 if double => tap(&mut s, "jump"),
                    39 | 63 => tap(&mut s, "X"),
                    _ => {}
                }
                s.advance(10.);
                peak = peak.max(s.world().actor().pose.z);
            }
            near(peak, if double { 261. } else { 193. });
            assert_eq!(s.world().actor().pose.z, 0.);
            let r = s.report();
            assert_eq!(r.contacts.len(), 13, "{:?}", r.contacts);
            assert_eq!(r.objects.iter().filter(|o| o.1 == 490018460).count(), 3);
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 490018931).count(),
                vp as usize
            );
            tap(&mut s, "A");
            s.advance(4200.);
            assert_eq!(s.world().actor().mp, mp);
            assert!(!s.world().has("walkerRide"));
            let r = s.report();
            assert_eq!(r.objects.iter().filter(|o| o.1 == 490018020).count(), 1);
            assert_eq!(r.contacts.len(), 37);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn a379_stop_then_resume_the_deployed_unit_without_spending_a_new_walker() {
    let mut s = session(379, 0, 1, true);
    assert!(!s.input("A", true));
    assert_eq!(s.world().cooldown(379), 0.);
    for vp in 0..3 {
        let mut s = session(378, vp, 1, true);
        tap(&mut s, "A");
        s.advance(2350.);
        let key = SkillKey::new(2, 5, 379);
        if vp == 2 {
            assert!(!s.press_skill(key, 0));
            continue;
        }
        assert!(s.press_skill(key, 0), "{:?}", s.report().refused);
        s.input("A", false);
        s.advance(1000.);
        assert!(!s.press_skill(key, 0));
        s.input("A", false);
        s.advance(1450.);
        assert_eq!(s.report().contacts.len(), 12);
        tap(&mut s, "A");
        s.advance(4800.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 40);
        check_times(
            r.objects
                .iter()
                .filter(|o| o.1 == 490018450 && o.0 > 2350.)
                .map(|o| o.0 - 4800.),
            &[22., 721., 1422., 2122., 2822., 3526., 4230.],
        );
        assert!(r.begin.iter().map(|o| o.1).eq([378, 379, 379]));
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        s.reset();
        assert_eq!(s.world().var("walkerStopped"), 0.);
    }
    let mut demo = Session::new(
        crate::media(),
        Scenario::new(SkillKey::new(2, 5, 379), 0).unwrap(),
    )
    .unwrap();
    demo.replay();
    let r = demo.report();
    assert!(
        r.refused.is_empty() && r.contacts.len() == 40,
        "{:?} {:?}",
        r.begin,
        r.refused
    );
}

#[test]
fn a380_stake_hits_exclude_the_same_receiver_from_the_explosion() {
    for vp in 0..3 {
        for (dir, bag, lead) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(380, vp, dir, bag);
            let lag = if lead {
                tap(&mut s, "X");
                s.advance(122.);
                122.
            } else {
                0.
            };
            tap(&mut s, "A");
            s.advance(45.);
            if lead {
                tap(&mut s, "damage");
            }
            if dir > 0 {
                s.input("right", true);
            }
            s.advance(581.);
            s.input("right", false);
            s.advance(2800.);
            let r = s.report();
            let hit = dir > 0 && bag;
            let mut times = vec![];
            if lead {
                times.push(38.);
            }
            if hit {
                times.extend([lag + 13., lag + if vp == 2 { 237. } else { 281. }]);
            }
            check_times(r.contacts.iter().map(|o| o.0), &times);
            near(
                r.end.last().unwrap().0 - lag,
                if vp == 2 { 704. } else { 750. },
            );
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 30582).count(),
                usize::from(hit)
            );
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|o| o.1.ends_with("debuff_00.ani"))
                    .count(),
                usize::from(hit && vp == 1)
            );
            assert_eq!(s.world().actor().pose.x, 613. - 99. * dir as f64);
            assert!(s.world().effects().is_empty());
            assert_eq!(r.effects.len(), r.releases.len());
            assert!(
                r.missing.is_empty() && s.world().objects().is_empty(),
                "{:?}",
                r.missing
            );
        }
        let mut scene = Scenario::new(SkillKey::new(2, 5, 380), vp).unwrap();
        scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock"},{"x":830,"y":255,"mode":"lock"},{"x":1020,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert!(
            r.contacts
                .iter()
                .map(|o| o.1.as_str())
                .eq(["1", "1", "2", "3"]),
            "{:?}",
            r.contacts
        );
        assert_eq!(r.objects.len(), 3);
    }
}

#[test]
fn a381_equalis_push_charges_once_before_twenty_barrage_hits() {
    for (dir, bag, lead) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(381, 0, dir, bag);
        let lag = if lead {
            tap(&mut s, "X");
            s.advance(122.);
            122.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(590.);
        let push = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109081446))
            .unwrap();
        assert!(push.track.stage.strike.as_ref().unwrap().contact_only);
        s.advance(3460.);
        let r = s.report();
        let count = s
            .events()
            .iter()
            .filter(|e| {
                e.skill.id == 381 && matches!(e.kind, dnf_sim::world::EventKind::Accept { .. })
            })
            .count();
        assert_eq!(count, if bag { 21 } else { 0 });
        let mut times = vec![];
        if lead {
            times.push(39.);
        }
        if bag {
            times.push(lag + 558.);
            times.extend((0..20).map(|i| lag + 1748. + 60. * i as f64));
        }
        check_times(r.contacts.iter().map(|o| o.0), &times);
        let charges: Vec<_> = r
            .effects
            .iter()
            .filter(|o| o.1.ends_with("charging_01.ani"))
            .map(|o| o.0 - lag)
            .collect();
        assert_eq!(charges.len(), usize::from(bag));
        if bag {
            near(charges[0], 558.);
        }
        near(r.end.last().unwrap().0 - lag, 3606.);
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn a383_sonic_collide_locks_before_cast_and_each_missile_owns_its_blast() {
    for (actor, target, dir, first, y) in [
        (613., 713., 1, 357., 255.),
        (613., 713., -1, 353., 255.),
        (263., 713., -1, 620., 255.),
        (813., 713., 1, 357., 255.),
        (613., 713., 1, 567., 137.),
    ] {
        let mut scene = Scenario::new(SkillKey::new(2, 5, 383), 0).unwrap();
        scene.inputs.clear();
        scene.options["x"] = json!(actor);
        scene.options["y"] = json!(y);
        scene.options["dir"] = json!(dir);
        scene.options["targets"] = json!([{"x":target,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        assert_eq!(s.world().actor().pose.x, actor);
        tap(&mut s, "A");
        s.advance(240.);
        let face = if target > actor { 1 } else { -1 };
        assert_eq!(s.world().actor().pose.dir, face);
        assert_eq!(s.world().objects().len(), 4);
        s.advance(3680.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|e| e.0),
            &[first, first + 50., first + 100., first + 150., 884., 1470.],
        );
        assert_eq!(
            r.objects.iter().map(|e| e.1).collect::<Vec<_>>(),
            [
                109079655, 109079655, 109079655, 109079655, 109079656, 109079656, 109079656,
                109079656, 109081445
            ]
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("charging_01.ani"))
                .count(),
            1
        );
        assert_eq!(&r.actor[..3], &[target - 60. * f64::from(face), 256., 0.]);
        near(r.end[0].0, 1726.);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty(),
            "{:?}",
            r.missing
        );
    }
    for targets in [json!([]), json!([{"x":1064,"y":255,"mode":"lock"}])] {
        let mut scene = Scenario::new(SkillKey::new(2, 5, 383), 0).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = targets;
        let mut s = Session::new(crate::media(), scene).unwrap();
        assert!(!s.input("A", true));
        assert!(s.report().costs.is_empty());
        assert!(s.report().objects.is_empty());
    }
}

#[test]
fn a384_last_resort_emp_holds_until_the_landing_wave() {
    for (dir, bag, lead) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(384, 0, dir, bag);
        let lag = if lead {
            tap(&mut s, "X");
            s.advance(122.);
            122.
        } else {
            0.
        };
        tap(&mut s, "A");
        s.advance(5600.);
        if bag {
            assert!(s.world().targets()[0].statuses.contains_key("immobile"));
        }
        s.advance(1900.);
        if bag {
            assert!(!s.world().targets()[0].statuses.contains_key("immobile"));
        }
        let r = s.report();
        let mut hits = vec![];
        if lead {
            hits.push(37.);
        }
        if bag {
            hits.extend(
                [
                    132., 1569., 1626., 1685., 1744., 1805., 1869., 1923., 1984., 2047., 2104.,
                    2168., 2228., 2646., 2743., 2844., 4514., 5832.,
                ]
                .map(|v| lag + v),
            );
        }
        check_times(r.contacts.iter().map(|e| e.0), &hits);
        check_times(
            r.objects
                .iter()
                .filter(|e| e.1 == 109080078)
                .map(|e| e.0 - lag),
            &[128., 1565., 2643., 4509., 5828.],
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("charging_01.ani"))
                .count(),
            usize::from(bag)
        );
        near(r.end.last().unwrap().0 - lag, 6788.);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn a384_first_awakening_link_does_not_block_equalis() {
    for (first, next, allowed) in [
        (374, 384, false),
        (384, 374, false),
        (381, 384, true),
        (384, 381, true),
    ] {
        let mut s = session(first, 0, 1, true);
        tap(&mut s, "A");
        s.advance(14500.);
        if first == 384 {
            near(s.world().cooldown(374), 120500.);
            near(s.world().cooldown(384), 255500.);
        }
        assert_eq!(
            s.press_skill(SkillKey::new(2, 5, next), 0),
            allowed,
            "{first} -> {next}: {:?}",
            s.report().refused
        );
        s.advance(8000.);
        assert_eq!(s.report().costs.len(), if allowed { 2 } else { 1 });
    }
}

#[test]
fn a400_fires_on_the_host_marker_without_interrupting_the_actor() {
    for (id, at, fire) in [
        (367, 158., 568.),
        (362, 153., 208.),
        (370, 335., 336.),
        (372, 132., 409.),
        (380, 270., 273.),
    ] {
        let mut s = session(374, 0, 1, true);
        tap(&mut s, "A");
        s.advance(6350.);
        assert_eq!(s.world().var("arcEnergy"), 100.);
        let key = SkillKey::new(2, 5, 400);
        assert!(!s.press_skill(key, 0));
        assert!(s.press_skill(key.profession().skill(id), 0));
        s.input("A", false);
        s.advance(at);
        assert!(s.press_skill(key, 0), "{id} {:?}", s.report().refused);
        assert_eq!(s.world().active().unwrap().skill(), id);
        assert!(!s.press_skill(key, 0));
        s.advance(2900.);
        let r = s.report();
        let arc: Vec<_> = r
            .objects
            .iter()
            .filter(|o| o.1 == 109064779)
            .map(|o| o.0 - 6350.)
            .collect();
        assert_eq!(arc.len(), 1, "{id} {:?}", r.begin);
        near(arc[0], fire + 100.);
        assert_eq!(
            s.events()
                .iter()
                .filter(|e| e.skill.id == 400
                    && matches!(e.kind, dnf_sim::world::EventKind::Accept { .. }))
                .count(),
            1
        );
        assert_eq!(s.world().var("arcEnergy"), 0.);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn a400_demo_uses_three_real_presses_and_one_discharge() {
    let scene = Scenario::new(SkillKey::new(2, 5, 400), 0).unwrap();
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert!(
        r.begin.iter().map(|o| o.1).eq([374, 367, 400]),
        "{:?} {:?}",
        r.begin,
        r.refused
    );
    assert!(
        r.end.iter().map(|o| (o.1, o.2.as_str())).eq([
            (374, "complete"),
            (400, "autonomous"),
            (367, "complete")
        ]),
        "{:?}",
        r.end
    );
    assert_eq!(r.contacts.len(), 15);
    assert!(r.refused.is_empty() && r.missing.is_empty());
    s.reset();
    assert_eq!(s.world().var("arcEnergy"), 0.);
}

#[test]
fn a400_charge_counts_casts_not_hits_and_survives_a_rejected_request() {
    let key = SkillKey::new(2, 5, 400);
    let mut s = session(383, 0, 1, true);
    tap(&mut s, "A");
    s.advance(4100.);
    assert_eq!(s.report().contacts.len(), 6);
    assert_eq!(s.world().var("arcEnergy"), 70.);
    assert!(s.press_skill(key.profession().skill(367), 0));
    s.input("A", false);
    s.advance(158.);
    assert!(!s.press_skill(key, 0));
    assert_eq!(s.world().var("arcEnergy"), 70.);
    s.advance(1250.);
    assert!(s.press_skill(key.profession().skill(364), 0));
    s.input("A", false);
    s.advance(1100.);
    assert_eq!(s.world().var("arcEnergy"), 100.);
    assert!(s.press_skill(key.profession().skill(368), 0));
    s.input("A", false);
    s.advance(136.);
    assert!(!s.press_skill(key, 0));
    s.advance(2000.);
    assert_eq!(s.world().var("arcEnergy"), 100.);
    assert!(s.report().objects.iter().all(|o| o.1 != 109064779));
    for (dir, bag) in [(-1, true), (1, false)] {
        let mut s = session(374, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(6350.);
        assert_eq!(s.world().var("arcEnergy"), 0.);
        assert!(s.press_skill(key.profession().skill(367), 0));
        s.input("A", false);
        s.advance(158.);
        assert!(!s.press_skill(key, 0));
    }
    for (id, vp, amount) in [
        (358, 0, 20.),
        (375, 0, 50.),
        (375, 2, 0.),
        (370, 2, 30.),
        (381, 0, 100.),
        (384, 0, 100.),
    ] {
        let mut s = session(id, vp, 1, true);
        tap(&mut s, "A");
        s.advance(7500.);
        assert_eq!(s.world().var("arcEnergy"), amount, "{id} {vp}");
    }
}
