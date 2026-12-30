//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(3, 1, id), variant).unwrap();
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
fn e004_dragon_fang_only_pauses_on_contact_across_the_shared_bindings() {
    for (branch, rate) in [(1, 3.313), (2, 3.892), (3, 4.345), (4, 3.618), (5, 3.88)] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut scene = Scenario::new(SkillKey::new(3, branch, 4), 0).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if bag {
                json!([{"x":713,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(82.);
            let hit = bag && dir > 0;
            assert_eq!(s.world().active().unwrap().freeze > 0., hit);
            s.advance(410.);
            let r = s.report();
            assert_eq!(r.contacts.len(), usize::from(hit));
            if hit {
                near(r.contacts[0].0, 160. / rate);
            }
            near(r.end[0].0, 660. / rate + if hit { 120. } else { 0. });
            assert_eq!(r.actor[0], 613.);
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn e004_forward_does_not_slide_the_thrust() {
    let mut s = session(4, 0, 1, true);
    s.input("right", true);
    tap(&mut s, "A");
    s.advance(165.);
    s.input("right", false);
    s.advance(300.);
    let r = s.report();
    check_times(r.contacts.iter().map(|o| o.0), &[46.]);
    near(r.end[0].0, 317.);
    assert_eq!(r.actor[0], 613.);
}

#[test]
fn e012_upper_swing_turns_back_on_the_second_axis_and_stops_only_on_hit() {
    for (dir, bag, key, depth) in [
        (1, true, "", 0.),
        (-1, true, "", 0.),
        (1, false, "", 0.),
        (1, true, "up", -1.),
        (1, true, "down", 1.),
    ] {
        let mut s = session(12, 0, dir, bag);
        if !key.is_empty() {
            s.input(key, true);
        }
        tap(&mut s, "A");
        s.advance(143.);
        let p = s.world().actor().pose;
        assert!((p.y - 255. - 57. * depth).abs() < 3., "{key} {p:?}");
        s.advance(112.);
        let hit = bag && dir == 1;
        assert_eq!(s.world().active().unwrap().freeze > 0., hit);
        if !key.is_empty() {
            s.input(key, false);
        }
        s.advance(255.);
        let r = s.report();
        if hit {
            near(r.contacts[0].0, if depth == 0. { 165. } else { 177. });
        }
        assert_eq!(r.contacts.len(), usize::from(hit));
        near(r.end[0].0, if hit { 448. } else { 328. });
        assert!(
            (r.actor[0] - 613. - 205. * f64::from(dir)).abs() < 3.,
            "{:?}",
            r.actor
        );
        assert!((r.actor[1] - 255. + 4. * depth).abs() < 2.);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn e012_witch_and_enchantress_share_the_shorter_stop_but_not_the_motion_rate() {
    for (branch, rate, dx) in [(4, 2.247, 212.), (5, 2.41, 217.)] {
        for (dir, bag, axis) in [
            (1, true, ""),
            (-1, true, ""),
            (1, false, ""),
            (1, true, "up"),
            (1, true, "down"),
        ] {
            let mut scene = Scenario::new(SkillKey::new(3, branch, 12), 0).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if bag {
                json!([{"x":713,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            if !axis.is_empty() {
                s.input(axis, true);
            }
            tap(&mut s, "A");
            s.advance(300. / rate);
            let sign = match axis {
                "up" => -1.,
                "down" => 1.,
                _ => 0.,
            };
            assert!((s.world().actor().pose.y - 255. - 61. * sign).abs() < 5.);
            s.advance(74.);
            let hit = dir > 0 && bag;
            assert_eq!(s.world().active().unwrap().freeze > 0., hit);
            if !axis.is_empty() {
                s.input(axis, false);
            }
            s.advance(260.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.objects.is_empty());
            assert_eq!(r.contacts.len(), usize::from(hit));
            if hit && branch == 4 {
                near(r.contacts[0].0, if axis.is_empty() { 150. } else { 171. });
            }
            near(r.end[0].0, 680. / rate + if hit { 80. } else { 0. });
            assert!((r.actor[0] - 613. - f64::from(dir) * dx).abs() < 4.);
            assert!((r.actor[1] - 255. + sign * 5.).abs() < 3.);
        }
    }
}

#[test]
fn e012_summoner_and_battle_mage_keep_their_own_speed_on_the_shared_route() {
    for (branch, rate, dx) in [(2, 2.418, 219.), (3, 2.574, 221.)] {
        for bag in [true, false] {
            let mut scene = Scenario::new(SkillKey::new(3, branch, 12), 0).unwrap();
            scene.inputs.clear();
            scene.options["targets"] = if bag {
                json!([{"x":713,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(550.);
            let r = s.report();
            assert_eq!(r.contacts.len(), usize::from(bag));
            near(r.end[0].0, 680. / rate + if bag { 120. } else { 0. });
            assert!((r.actor[0] - 613. - dx).abs() < 4.);
        }
    }
}

#[test]
fn e014_palm_reads_reverse_at_the_strike_change_and_skips_the_charge_loop() {
    for (dir, bag, reverse) in [
        (1, true, None),
        (-1, true, None),
        (1, false, None),
        (1, true, Some(0.)),
        (1, true, Some(20.)),
        (1, true, Some(44.)),
        (1, true, Some(72.)),
        (1, true, Some(141.)),
        (-1, true, Some(20.)),
        (-1, true, Some(72.)),
    ] {
        let mut s = session(14, 0, dir, bag);
        let key = if dir == 1 { "left" } else { "right" };
        if reverse == Some(0.) {
            s.input(key, true);
        }
        tap(&mut s, "A");
        if let Some(at) = reverse {
            s.advance(at);
            s.input(key, true);
            s.advance(162.);
            s.input(key, false);
        }
        s.advance(510.);
        let r = s.report();
        let face = if reverse == Some(0.) { -dir } else { dir };
        let fixed = matches!(reverse, Some(20. | 44.));
        let hit = bag && face > 0;
        assert_eq!(
            r.contacts.len(),
            usize::from(hit),
            "{dir} {reverse:?} {:?}",
            r.contacts
        );
        if hit {
            near(r.contacts[0].0, 75.);
        }
        near(r.end[0].0, if hit { 438. } else { 239. });
        let dx = if fixed { 0. } else { 242. * f64::from(face) };
        assert!(
            (r.actor[0] - 613. - dx).abs() < 6.,
            "{dir} {reverse:?} {:?}",
            r.actor
        );
        assert!(r.missing.is_empty());
    }
}

#[test]
fn e015_the_lantern_flies_to_the_wall_unless_contact_arms_the_explosion() {
    for (dir, bag, edge) in [(1, true, 684.), (-1, true, 175.), (1, false, 1392.)] {
        let mut s = session(15, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(550.);
        let hit = dir > 0 && bag;
        let unit = &s.world().objects()[0].track;
        assert_eq!(unit.object, Some(26220));
        assert_eq!(
            unit.stage.motion.ends_with("jol_explosion_boom.ani"),
            hit,
            "{}",
            unit.stage.motion
        );
        if !hit {
            assert!(unit.stage.motion.ends_with("jol_move_jack.ani"));
        }
        s.advance(if hit {
            200.
        } else if dir < 0 {
            780.
        } else {
            1550.
        });
        let unit = &s.world().objects()[0].track;
        assert!((unit.pose.x - edge).abs() < 5., "{:?}", unit.pose);
        assert_eq!(unit.pose.z, 53.);
        s.advance(1700.);
        let r = s.report();
        near(r.end[0].0, 343.);
        if hit {
            check_times(r.contacts.iter().map(|o| o.0), &[146., 157.]);
            near(r.removals[0].0, 1171.);
        } else {
            assert!(r.contacts.is_empty());
        }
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
fn e015_airborne_shots_launch_from_the_jump_then_recoil_and_land() {
    for (at, z, dir, bag, hold) in [
        (220., 75., 1, true, false),
        (220., 75., -1, true, false),
        (220., 75., 1, false, false),
        (430., 126., 1, true, false),
        (448., 129., 1, true, true),
    ] {
        let mut s = session(15, 0, dir, bag);
        tap(&mut s, "jump");
        s.advance(at);
        assert!(s.input("A", true), "{:?}", s.report().refused);
        if !hold {
            s.input("A", false);
        }
        s.advance(181.);
        let unit = &s.world().objects()[0].track;
        assert!((unit.from.z - z).abs() < 5., "{at} {:?}", unit.from);
        assert!((unit.from.x - 613. - 68. * f64::from(dir)).abs() < 5.);
        s.advance(325.);
        if hold {
            s.input("A", false);
        }
        let unit = &s.world().objects()[0].track;
        if !bag || dir < 0 {
            assert!(
                unit.pose.z <= 1. && (unit.pose.x - 613. - 176. * f64::from(dir)).abs() < 6.,
                "{:?}",
                unit.pose
            );
        }
        s.advance(2100.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if bag && dir > 0 { 2 } else { 0 });
        near(r.objects[0].0 - at, 145.);
        near(
            r.end.last().unwrap().0,
            if at < 300. { 1050. } else { at + 966. },
        );
        assert!(
            (r.actor[0] - 613. + 121. * f64::from(dir)).abs() < 5. && r.actor[2] == 0.,
            "{:?}",
            r.actor
        );
        assert!(
            s.world().active().is_none() && r.missing.is_empty() && s.world().objects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn e015_distant_target_intercepts_the_moving_lantern_after_control_returns() {
    for branch in [1, 2, 4, 5] {
        let mut scene = Scenario::new(SkillKey::new(3, branch, 15), 0).unwrap();
        scene.options["targets"] = json!([{"x":1030,"y":255,"mode":"lock"}]);
        scene.until = 2950.;
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(r.contacts.len(), 2, "{branch} {:?}", r.contacts);
        assert!(r.contacts[0].0 > r.end[0].0 && r.contacts[1].0 > r.contacts[0].0);
        assert!(
            r.missing.is_empty() && s.world().objects().is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn e016_frost_head_uses_pitch_for_the_first_arc_then_bounces_to_the_edge() {
    for (dir, key, peak, ground, until, bounces) in [
        (1, "", 95., 580., 4338., 6),
        (1, "up", 175., 1130., 4258., 5),
        (1, "down", 95., 370., 4420., 6),
        (-1, "", 95., 580., 2383., 3),
    ] {
        let mut s = session(16, 0, dir, dir < 0);
        if !key.is_empty() {
            s.input(key, true);
        }
        tap(&mut s, "A");
        let mut high: f64 = 0.;
        let mut low = None;
        for tick in 0..1180 {
            s.advance(4.);
            if tick == 81 && !key.is_empty() {
                s.input(key, false);
            }
            if let Some(o) = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(26221))
            {
                let z = o.track.pose.z;
                high = high.max(z);
                if z <= 1. && low.is_none() {
                    low = Some(s.world().now());
                }
            }
        }
        s.advance(300.);
        near(low.unwrap(), ground);
        assert!((high - peak).abs() < 3.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert!(r.contacts.is_empty());
        near(r.removals[0].0, until);
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("jumpeffect.ani"))
                .count(),
            bounces
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("disappear.ani"))
                .count(),
            1
        );
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
    }
}
#[test]
fn e016_frost_head_creates_expansion_at_the_hit_target_only() {
    for x in [713, 988] {
        let mut scene = Scenario::new(SkillKey::new(3, 1, 16), 0).unwrap();
        scene.options["targets"] = json!([{"x":x,"y":255,"mode":"lock"}]);
        scene.until = 3990.;
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(if x == 713 { 250. } else { 1700. });
        let ice = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(23026))
            .unwrap()
            .track
            .pose;
        assert_eq!([ice.x, ice.y, ice.z], [x as f64, 255., 5.]);
        s.play_to(3990.);
        let r = s.report();
        assert_eq!(r.objects.len(), 2, "{x} {:?}", r.objects);
        assert_eq!(r.objects[1].1, 23026);
        assert_eq!(r.contacts.len(), 1);
        near(r.objects[1].0, r.contacts[0].0 + 6.);
        if x == 713 {
            near(r.contacts[0].0, 150.);
            near(r.removals.last().unwrap().0, 684.);
        } else {
            assert!(r.contacts[0].0 > 1300.);
        }
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn e017_all_three_florae_rotate_back_into_range_and_retire_independently() {
    for (dir, times) in [(1, [146., 160., 560.]), (-1, [148., 361., 777.])] {
        let mut s = session(17, 0, dir, true);
        tap(&mut s, "A");
        s.advance(1000.);
        let r = s.report();
        check_times(r.contacts.iter().map(|e| e.0), &times);
        check_times(r.removals.iter().map(|e| e.0), &times);
        assert_eq!(r.objects.len(), 3);
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
    let mut s = session(17, 0, 1, false);
    tap(&mut s, "A");
    s.advance(2638.);
    let units = s.world().objects();
    assert_eq!(units.len(), 3);
    for (o, (x, y)) in units.iter().zip([(-74., -2.), (44., -17.), (29., 19.)]) {
        let p = o.track.pose;
        assert!(
            (p.x - 613. - x).abs() < 6. && (p.y - 255. - y).abs() < 3.,
            "{p:?}"
        );
    }
    s.advance(5350.);
    assert_eq!(s.world().objects().len(), 3);
    s.advance(300.);
    let r = s.report();
    assert!(r.contacts.is_empty() && s.world().objects().is_empty());
    check_times(r.removals.iter().map(|e| e.0), &[8145.; 3]);
}

#[test]
fn e018_pluto_follows_the_caster_in_depth_and_pauses_only_on_actual_contact() {
    for (dir, bag, key, at, final_y, hits, end) in [
        (1, true, "", 0., 255., 2, 928.),
        (-1, true, "", 0., 255., 0, 826.),
        (1, false, "", 0., 255., 0, 831.),
        (1, true, "up", 340., 180., 1, 880.),
        (1, true, "down", 340., 329., 1, 880.),
        (1, true, "up", 735., 231., 2, 928.),
        (1, true, "down", 735., 279., 2, 928.),
    ] {
        let mut s = session(18, 0, dir, bag);
        tap(&mut s, "A");
        if !key.is_empty() {
            s.advance(at);
            s.input(key, true);
        }
        s.advance(end - at - 23.);
        let p = s.world().objects()[0].track.pose;
        assert!((p.y - final_y).abs() < 6., "{key} {at} {p:?}");
        s.advance(210.);
        let r = s.report();
        assert_eq!(r.contacts.len(), hits, "{key} {at} {:?}", r.contacts);
        if hits == 2 {
            check_times(r.contacts.iter().map(|o| o.0), &[150., 746.]);
        }
        near(r.removals[0].0, end);
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn e020_whip_uses_one_attack_across_three_frames_and_rejects_early_recasts() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(20, 0, dir, bag);
        tap(&mut s, "A");
        let mut now = 0.;
        for at in [165., 248., 345., 520.] {
            s.advance(at - now);
            assert!(!s.input("A", true));
            s.input("A", false);
            now = at;
        }
        let r = s.report();
        let hit = bag && dir > 0;
        assert_eq!(r.begin.len(), 1);
        assert_eq!(r.contacts.len(), usize::from(hit));
        if hit {
            near(r.contacts[0].0, 80.);
        }
        near(r.end[0].0, if hit { 215. } else { 167. });
        s.advance(1680.);
        tap(&mut s, "A");
        s.advance(400.);
        assert_eq!(s.report().contacts.len(), 2 * usize::from(hit));
        assert!(s.report().missing.is_empty());
    }
    for branch in [1, 4, 5] {
        let mut scene = Scenario::new(SkillKey::new(3, branch, 20), 0).unwrap();
        scene.options["targets"] =
            json!([{"x":713,"y":255,"mode":"lock"},{"x":795,"y":255,"mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert!(
            r.contacts.iter().map(|e| e.1.as_str()).eq(["1", "2"]),
            "{branch} {:?}",
            r.contacts
        );
        assert!(r.contacts[1].0 > r.contacts[0].0 + 50.);
    }
}

#[test]
fn e026_void_orb_keeps_pulsing_after_recovery_and_ends_in_a_wider_explosion() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(26, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(2650.);
        let hit = dir > 0 && bag;
        assert!(s.world().active().is_none());
        assert_eq!(s.world().objects().len(), 1);
        assert_eq!(s.report().contacts.len(), if hit { 14 } else { 0 });
        s.advance(850.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 109070307);
        if hit {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[
                    302., 477., 643., 812., 983., 1156., 1327., 1494., 1665., 1834., 2007., 2175.,
                    2343., 2512., 2688.,
                ],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        near(r.end[0].0, 377.);
        near(r.removals[0].0, 3216.);
        assert!(r.effects.iter().any(|o| o.1.ends_with("/end_04.ani")));
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
    }
    let mut scene = Scenario::new(SkillKey::new(3, 1, 26), 0).unwrap();
    scene.options["targets"] = json!([{"x":950,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    check_times(r.contacts.iter().map(|o| o.0), &[2688.]);
    assert!(s.world().objects().is_empty());
}

#[test]
fn e027_halloween_fall_and_burst_each_hit_once_and_only_stop_on_contact() {
    for vp in [0, 1] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(27, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(800.);
            assert!(s.world().active().is_none());
            assert_eq!(s.world().buffs().contains_key("invincible"), vp == 1);
            s.advance(2350.);
            assert!(!s.world().buffs().contains_key("invincible"));
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [48012, 26217]
            );
            let hits: &[f64] = match (vp, dir, bag) {
                (_, _, false) => &[],
                (0, 1, _) => &[1135., 1446.],
                (0, _, _) => &[1088.],
                (1, 1, _) => &[965., 1176.],
                _ => &[945.],
            };
            check_times(r.contacts.iter().map(|o| o.0), hits);
            near(r.end[0].0, 486.);
            near(
                r.removals.last().unwrap().0,
                if vp == 0 { 2353. } else { 2082. } + 50. * hits.len() as f64,
            );
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn e027_rain_only_the_field_hits_and_each_pumpkin_lands_independently() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(27, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(3700.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.objects[0].1, 109127726);
        assert_eq!(r.objects.iter().filter(|o| o.1 == 109127727).count(), 12);
        assert_eq!(
            r.effects
                .iter()
                .filter(|o| o.1.ends_with("_particle01_vp.ani"))
                .count(),
            48
        );
        assert_eq!(
            r.effects
                .iter()
                .filter(|o| o.1.ends_with("_explosion_04_vp.ani"))
                .count(),
            12
        );
        near(r.end[0].0, 486.);
        if bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[871., 1122., 1375., 1626., 1882., 2133., 2384., 2637.],
            );
        } else {
            assert!(r.contacts.is_empty())
        }
        near(
            r.removals.iter().find(|o| o.1 == 109127726).unwrap().0,
            if bag { 2641. } else { 2288. },
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn e031_sun_burst_expansion_runs_on_the_object_clock_in_both_directions() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(31, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(92.);
        let unit = &s.world().objects()[0].track;
        assert_eq!(unit.freeze > 0., bag);
        assert_eq!(unit.pose.z, 85.);
        s.advance(if bag { 405. } else { 355. });
        let unit = &s.world().objects()[0].track;
        assert_eq!(unit.frame, 6);
        assert!(unit.fields.is_none());
        assert_eq!(unit.motion.clock.frames[6].attack_boxes[0][3], 168.);
        s.advance(65.);
        let unit = &s.world().objects()[0].track;
        assert_eq!(unit.frame, 7);
        assert!(unit.motion.clock.frames[7].attack_boxes.is_empty());
        s.advance(400.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 23015);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if bag { &[67.] } else { &[] },
        );
        near(r.end[0].0, 379.);
        near(r.removals[0].0, if bag { 713. } else { 659. });
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn e033_transcendent_rune_applies_on_recovery_and_owns_both_manual_skills() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(33, 0, dir, bag);
        for id in [2, 29] {
            assert!(!s.press_skill(SkillKey::new(3, 1, id), 0));
        }
        tap(&mut s, "A");
        s.advance(210.);
        assert!(!s.world().buffs().contains_key("transcendentRune"));
        s.advance(100.);
        for name in ["transcendentRune", "elementalBurn", "showtime"] {
            near(s.world().buffs()[name].start, 243.);
        }
        for id in [2, 29] {
            assert!(!s.press_skill(SkillKey::new(3, 1, id), 0));
        }
        let r = s.report();
        assert!(r.contacts.is_empty() && r.objects.is_empty() && r.missing.is_empty());
        assert_eq!(r.end.len(), 1);
        near(r.end[0].0, 243.);
        s.advance(20100.);
        assert!(!s.world().buffs().contains_key("showtime"));
        assert!(s.world().buffs().contains_key("elementalBurn"));
        s.reset();
        assert!(!s.world().buffs().contains_key("elementalBurn"));
    }
}

#[test]
fn e033_showtime_refresh_needs_four_distinct_elements_even_in_an_empty_room() {
    let mut s = session(33, 0, 1, false);
    tap(&mut s, "A");
    s.advance(1600.);
    for (id, mask) in [(15, 1.), (57, 1.), (16, 3.), (17, 7.), (18, 0.)] {
        assert!(
            s.press_skill(SkillKey::new(3, 1, id), 0),
            "{id}: {:?}",
            s.report().refused
        );
        s.input("A", false);
        s.advance(1700.);
        assert_eq!(s.world().var("elementalMarks"), mask, "{id}");
        assert_eq!(s.world().buffs()["showtime"].start > 1000., id == 18);
    }
    assert!(s.report().contacts.is_empty());
    s.reset();
    assert!(s.press_skill(SkillKey::new(3, 1, 15), 0));
    s.advance(700.);
    assert_eq!(s.world().var("elementalMarks"), 0.);
    assert!(!s.world().buffs().contains_key("showtime"));
}

#[test]
fn e034_gate_selects_after_startup_in_all_four_directions() {
    for vp in [0, 1] {
        for (dir, key, element, debuff) in [
            (1, "left", "fire", "burn"),
            (1, "up", "ice", "slow"),
            (-1, "right", "dark", "blind"),
            (1, "down", "light", "shock"),
        ] {
            let mut s = session(34, vp, dir, true);
            tap(&mut s, "A");
            s.advance(520.);
            assert_eq!(s.world().active().unwrap().frame, 5);
            assert!(s.report().objects.is_empty());
            s.input(key, true);
            s.advance(39.);
            s.input(key, false);
            s.advance(241.);
            let gate = &s.world().objects()[0].track;
            if vp == 0 {
                assert!(gate.stage.motion.contains(&format!("/{element}/start/")));
            }
            assert_eq!(gate.pose.x, 713.);
            assert_eq!(gate.pose.z, if vp == 0 { 0. } else { 342. });
            s.advance(800.);
            let r = s.report();
            near(r.end[0].0, 930.);
            near(r.objects[0].0, 689.);
            if vp == 1 {
                assert!(s.world().targets()[0].statuses.contains_key(debuff));
                assert!(s.world().targets()[0].statuses.contains_key("overpower"));
            }
            s.advance(5100.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            let objects: Vec<_> = r.objects.iter().map(|o| o.1).collect();
            if vp == 0 {
                assert_eq!(objects, [26100]);
                check_times(
                    r.contacts.iter().map(|o| o.0),
                    &[
                        1153., 1305., 1461., 1618., 1772., 1927., 2081., 2235., 2389., 2543.,
                    ],
                );
                near(r.removals[0].0, 3512.);
            } else {
                assert_eq!(objects, [109064041, 109064042]);
                check_times(r.contacts.iter().map(|o| o.0), &[1429.]);
                near(r.removals.last().unwrap().0, 2399.);
                assert!(!s.world().targets()[0].statuses.contains_key(debuff));
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn e034_gate_requires_a_target_and_a_new_direction_but_allows_delayed_selection() {
    for vp in [0, 1] {
        let mut empty = session(34, vp, 1, false);
        assert!(!empty.input("A", true));
        assert!(empty.report().costs.is_empty());
        assert!(empty.world().active().is_none());
        let mut s = session(34, vp, 1, true);
        tap(&mut s, "A");
        s.input("right", true);
        s.advance(220.);
        s.input("right", false);
        s.advance(630.);
        assert!(s.report().objects.is_empty());
        s.input("right", true);
        s.advance(120.);
        s.input("right", false);
        s.advance(3800.);
        let r = s.report();
        near(r.end[0].0, 1260.);
        near(r.contacts[0].0, if vp == 0 { 1488. } else { 1758. });
        s.reset();
        tap(&mut s, "A");
        s.advance(4400.);
        assert_eq!(s.world().active().unwrap().frame, 5);
        assert!(s.report().objects.is_empty());
    }
}

#[test]
fn e034_vp2_does_not_wait_for_input_and_keeps_the_gate_until_it_closes() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(34, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(2680.);
        assert_eq!(s.world().objects().len(), 1);
        let r = s.report();
        near(r.end[0].0, 445.);
        assert!(
            r.effects
                .iter()
                .any(|o| o.1.ends_with("thegatevpend_00.ani"))
        );
        if bag && dir == 1 {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[
                    549., 712., 884., 1055., 1225., 1395., 1565., 1735., 1905., 2075.,
                ],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        s.advance(1000.);
        let r = s.report();
        near(r.removals[0].0, 3385.);
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty()
        );
    }
}

#[test]
fn e037_mana_shield_second_press_dismisses_without_another_action_or_cost() {
    for (branch, cast) in [(1, 170.), (2, 173.), (4, 186.), (5, 213.)] {
        let mut scene = Scenario::new(SkillKey::new(3, branch, 37), 0).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = json!([]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(135.);
        assert!(!s.world().buffs().contains_key("manaShield"));
        s.advance(2065.);
        near(s.world().buffs()["manaShield"].start, cast);
        let before = s.report();
        let remaining = s.world().cooldown(37);
        assert!(remaining > 0.);
        tap(&mut s, "A");
        assert!(!s.world().buffs().contains_key("manaShield"));
        assert!(s.world().active().is_none());
        let cancelled = s.report();
        assert_eq!(cancelled.motions, before.motions);
        assert_eq!(cancelled.costs, before.costs);
        assert_eq!(s.world().cooldown(37), remaining);
        s.advance(1920.);
        assert!(!s.input("A", true));
        s.input("A", false);
        assert!(!s.world().buffs().contains_key("manaShield"));
        s.advance(3630.);
        tap(&mut s, "A");
        s.advance(350.);
        assert!(s.world().buffs().contains_key("manaShield"));
        let r = s.report();
        assert_eq!(r.motions.len(), 2);
        assert_eq!(r.costs.len(), 2);
        assert!(r.missing.is_empty() && r.contacts.is_empty());
        s.reset();
        assert!(!s.world().buffs().contains_key("manaShield"));
    }
}

#[test]
fn e055_lightning_demos_use_three_one_or_six_strikes() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut scene = Scenario::new(SkillKey::new(3, 1, 55), vp).unwrap();
            scene.options["dir"] = dir.into();
            if !bag {
                scene.options["targets"] = json!([]);
            }
            let mut s = Session::new(crate::media(), scene).unwrap();
            if vp == 1 {
                s.play_to(1570.);
                assert_eq!(s.world().objects()[0].track.frame, -1);
                assert!(s.report().contacts.is_empty());
                s.advance(160.);
                assert_eq!(s.world().objects()[0].track.frame, 2);
                s.advance(2070.);
            } else {
                s.replay();
            }
            let r = s.report();
            assert!(
                r.refused.is_empty() && r.missing.is_empty(),
                "{vp}: {:?} {:?}",
                r.refused,
                r.missing
            );
            assert_eq!(r.begin.len(), 1);
            assert_eq!(r.end.len(), 1);
            near(r.end[0].0, [2022., 904., 430.][vp as usize]);
            let expected: &[f64] = match (vp, bag, dir) {
                (_, false, _) | (1, _, -1) => &[],
                (0, _, _) => &[1205., 1758., 2319.],
                (1, _, _) => &[1704.],
                _ => &[265., 514., 767., 1017., 1265., 1517.],
            };
            check_times(r.contacts.iter().map(|o| o.0), expected);
            let count = [3, 1, 0][vp as usize];
            for id in [48012, 26355] {
                assert_eq!(r.objects.iter().filter(|o| o.1 == id).count(), count);
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn e055_moving_the_cursor_does_not_move_the_mage_or_an_already_fired_bolt() {
    for (vp, key, at, ms, x, y, hit) in [
        (0, "right", 380., 480., 877., 255., true),
        (0, "left", 310., 305., 445., 255., false),
        (0, "up", 380., 480., 613., 116., false),
        (1, "right", 380., 480., 1209., 255., false),
        (1, "left", 310., 305., 562., 255., true),
        (1, "down", 380., 480., 813., 463., false),
    ] {
        let mut s = session(55, vp, 1, true);
        tap(&mut s, "A");
        s.advance(at);
        s.input(key, true);
        s.advance(ms);
        s.input(key, false);
        s.advance(960. - at - ms);
        tap(&mut s, "X");
        s.advance(50.);
        let mark = s.world().objects()[0].track.pose;
        assert!(
            (mark.x - x).abs() < 7. && (mark.y - y).abs() < 5.,
            "{vp} {key} {mark:?}"
        );
        assert_eq!(s.world().actor().pose.x, 613.);
        s.advance(320.);
        if vp == 0 {
            tap(&mut s, "jump");
        }
        s.advance(2400.);
        let r = s.report();
        assert_eq!(r.contacts.len(), usize::from(hit), "{vp} {key} {mark:?}");
        if hit {
            near(r.contacts[0].0, if vp == 0 { 1530. } else { 2030. });
        }
        assert!(
            s.world().active().is_none()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn e055_aim_can_be_cancelled_without_firing_or_followed_up_with_the_same_shortcut() {
    for vp in [0, 1] {
        let mut s = session(55, vp, 1, true);
        tap(&mut s, "A");
        s.advance(14750.);
        assert_eq!(s.world().active().unwrap().index, 2);
        assert!(s.report().objects.is_empty());
        tap(&mut s, "jump");
        s.advance(80.);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        s.reset();
        tap(&mut s, "A");
        s.advance(685.);
        assert!(s.press_skill(SkillKey::new(3, 1, 55), vp));
        s.input("A", false);
        s.advance(785.);
        if vp == 0 {
            tap(&mut s, "jump");
        }
        s.advance(2000.);
        let r = s.report();
        assert_eq!(r.begin.len(), 1);
        near(r.end[0].0, if vp == 0 { 1471. } else { 958. });
        check_times(
            r.contacts.iter().map(|o| o.0),
            if vp == 0 { &[1255.] } else { &[1757.] },
        );
    }
}

#[test]
fn e056_ice_wall_manager_shares_one_hit_per_target_across_five_pillars() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(56, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(145.);
        let parts = s.world().objects();
        assert_eq!(parts.len(), 6);
        assert_eq!(parts[0].track.object, Some(26358));
        assert_eq!(parts[0].track.freeze > 0., bag);
        assert!(
            parts[1..]
                .iter()
                .all(|p| p.track.object == Some(26359) && p.track.strike().is_none())
        );
        for at in [820., 1700., 2670.] {
            s.advance(at - s.world().time());
            assert!(!s.input("A", true));
            s.input("A", false);
            assert_eq!(s.world().objects().len(), 6);
        }
        s.advance(530.);
        assert_eq!(s.world().objects().len(), 5);
        s.advance(500.);
        let r = s.report();
        near(r.end[0].0, 128.);
        near(r.removals[0].0, 3116.);
        assert_eq!(r.removals.len(), 6);
        for obj in &r.removals[1..] {
            near(obj.0, 3430.);
        }
        check_times(
            r.contacts.iter().map(|o| o.0),
            if bag { &[108.] } else { &[] },
        );
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty()
        );
    }
    let mut scene = Scenario::new(SkillKey::new(3, 1, 56), 0).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock"},{"x":510,"y":255,"mode":"lock"},{"x":1200,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(r.contacts.len(), 2);
    assert_ne!(r.contacts[0].1, r.contacts[1].1);
}

#[test]
fn e057_fire_pillar_waits_for_the_first_overlap_and_only_bursts_on_a_target() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(57, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(42.);
        s.input("up", true);
        s.advance(220.);
        let floor = &s.world().objects()[0].track;
        assert_eq!(floor.pose.x, 613. + 200. * f64::from(dir));
        assert_eq!(floor.pose.y, 255.);
        s.input("up", false);
        s.advance(430.);
        assert!(s.report().contacts.is_empty());
        assert_eq!(s.report().objects.len(), 1);
        s.advance(200.);
        if bag {
            let burst = s
                .world()
                .effects()
                .iter()
                .find(|f| f.track.motion.clock.path.ends_with("flamestrikeb_02.ani"))
                .unwrap();
            assert_eq!(burst.track.pose.x, 713.);
            assert_eq!(burst.track.pose.dir, 1);
        }
        s.advance(1300.);
        let r = s.report();
        near(r.end[0].0, 342.);
        assert_eq!(r.objects[0].1, 109070309);
        assert_eq!(r.objects.len(), if bag { 2 } else { 1 });
        if bag {
            assert_eq!(r.objects[1].1, 30582);
            check_times(
                r.contacts.iter().map(|o| o.0),
                if dir == 1 { &[799.] } else { &[839.] },
            );
        } else {
            assert!(r.contacts.is_empty() && r.effects.is_empty());
        }
        near(r.removals.last().unwrap().0, 1346.);
        assert!(
            s.world().objects().is_empty()
                && s.world().effects().is_empty()
                && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
    }
}

#[test]
fn e057_two_targets_entering_different_rings_receive_separate_eruptions() {
    let mut scene = Scenario::new(SkillKey::new(3, 1, 57), 0).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock"},{"x":1160,"y":255,"mode":"lock"},{"x":1300,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    check_times(r.contacts.iter().map(|o| o.0), &[794., 874.]);
    assert_ne!(r.contacts[0].1, r.contacts[1].1);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 30582).count(), 2);
}

#[test]
fn e058_black_hole_distinguishes_suction_and_hold_and_only_vp1_reaches_behind() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(58, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(620.);
            if vp == 2 {
                assert!(s.world().cooldown(58) > 51000.);
                if bag {
                    assert_eq!(
                        s.world().targets()[0].statuses.contains_key("overpower"),
                        dir == 1
                    );
                }
            }
            assert!(s.report().contacts.is_empty());
            s.advance(4400.);
            let r = s.report();
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, if vp == 2 { 109129026 } else { 26415 });
            near(r.end[0].0, 485.);
            let expected: &[f64] = match (vp, bag, dir) {
                (_, false, _) | (0 | 2, _, -1) => &[],
                (1, _, -1) => &[2328.],
                (0, _, _) => &[
                    829., 1003., 1174., 1344., 1519., 1695., 1864., 2040., 2215., 2385., 2556.,
                    2725., 2897., 3069., 3239., 3634.,
                ],
                (1, _, _) => &[
                    824., 923., 1028., 1131., 1235., 1337., 1441., 1544., 1648., 1751., 1854.,
                    1958., 2061., 2165., 2268., 2637.,
                ],
                _ => &[1255.],
            };
            assert_eq!(
                r.contacts.len(),
                expected.len(),
                "{vp} {dir} {bag} {:?}",
                r.contacts
            );
            check_times(r.contacts.iter().map(|o| o.0), expected);
            if bag {
                let target = &s.world().targets()[0];
                assert_eq!(target.statuses.contains_key("blind"), vp == 1);
                assert_eq!(target.statuses.contains_key("slow"), vp == 1);
                assert!(!target.statuses.contains_key("overpower"));
            }
            assert!(
                s.world().objects().is_empty()
                    && s.world().effects().is_empty()
                    && r.missing.is_empty()
            );
        }
    }
}

#[test]
fn e058_reentry_detonates_the_same_hole_without_a_new_cast_cost_or_cooldown() {
    for (vp, at, can_finish) in [
        (0, 1631., true),
        (0, 1962., true),
        (0, 2306., true),
        (0, 3100., true),
        (1, 1680., true),
        (1, 1927., true),
        (1, 2330., true),
        (1, 3000., false),
        (2, 1550., false),
        (2, 2200., false),
        (2, 3000., false),
    ] {
        let mut s = session(58, vp, 1, true);
        tap(&mut s, "A");
        s.advance(at);
        let before = s.report();
        let cooldown = s.world().cooldown(58);
        assert_eq!(
            s.press_skill(SkillKey::new(3, 1, 58), vp),
            can_finish,
            "{vp} {at}"
        );
        assert_eq!(s.world().cooldown(58), cooldown);
        s.input("A", false);
        s.advance(2600.);
        let r = s.report();
        assert_eq!(r.costs, before.costs);
        assert_eq!(r.motions, before.motions);
        assert_eq!(r.objects, before.objects);
        assert_eq!(
            r.contacts.len(),
            before.contacts.len() + usize::from(can_finish),
            "{vp} {at}"
        );
        if can_finish {
            near(r.contacts.last().unwrap().0, at + 248.);
        }
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn e058_only_the_suction_variants_move_a_mobile_target_and_a_held_key_does_not_detonate() {
    for vp in 0..=2 {
        let mut scene = Scenario::new(SkillKey::new(3, 1, 58), vp).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = json!([{"x":600,"y":255,"mode":"mobile"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        assert!(s.input("A", true));
        s.advance(985.);
        let x = s.world().targets()[0].pose.x;
        if vp == 2 {
            assert_eq!(x, 600.);
        } else {
            assert!(x > 620., "{x}");
        }
        s.advance(875.);
        s.input("A", false);
        assert_eq!(s.report().objects.len(), 1);
        if vp != 2 {
            assert!(
                s.world().objects()[0]
                    .track
                    .stage
                    .motion
                    .ends_with("_loop_dodge.ani")
            );
        }
    }
}

#[test]
fn e059_arctic_burst_runs_eight_waves_and_stacked_fields_reach_behind() {
    for vp in [0, 1] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(59, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(6400.);
            let r = s.report();
            assert!(
                r.missing.is_empty() && r.refused.is_empty(),
                "{:?} {:?}",
                r.missing,
                r.refused
            );
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, 26219);
            near(r.end[0].0, if vp == 0 { 518. } else { 480. });
            let expected: &[f64] = match (vp, bag, dir) {
                (_, false, _) | (0, _, -1) => &[],
                (0, _, _) => &[524., 972., 1429., 1882., 2334., 2786., 3243., 3698.],
                _ => &[522., 856., 1231., 1605., 1976., 2349., 2723., 3096.],
            };
            check_times(r.contacts.iter().map(|o| o.0), expected);
            if !expected.is_empty() {
                near(r.removals[0].0, if vp == 0 { 5840. } else { 5248. });
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn e059_arctic_burst_stacks_are_paid_and_recharged_separately() {
    let mut s = session(59, 1, 1, true);
    tap(&mut s, "A");
    s.advance(3506.);
    tap(&mut s, "A");
    s.advance(620.);
    assert_eq!(s.world().objects().len(), 2);
    s.advance(2950.);
    assert!(!s.input("A", true));
    s.input("A", false);
    assert_eq!(s.report().contacts.len(), 16);
    assert_eq!(s.report().costs.len(), 2);
    s.advance(2500.);
    tap(&mut s, "A");
    assert!(s.world().cooldown(59) > 9300.);
}

#[test]
fn e059_arctic_burst_vp2_waits_then_confirms_one_pillar_or_cancels() {
    for (dir, bag, key, hit) in [
        (1, true, "", true),
        (-1, true, "", false),
        (1, false, "", false),
        (1, true, "left", true),
        (1, true, "up", false),
        (1, true, "down", false),
    ] {
        let mut s = session(59, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(430.);
        if !key.is_empty() {
            s.input(key, true);
        }
        s.advance(326.);
        if !key.is_empty() {
            s.input(key, false);
        }
        s.advance(176.);
        assert!(s.report().objects.is_empty());
        tap(&mut s, "X");
        s.advance(770.);
        assert_eq!(s.world().objects()[0].track.object, Some(109127724));
        if bag {
            assert_eq!(s.world().targets()[0].statuses.contains_key("freeze"), hit);
        }
        s.advance(4000.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 1205.);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [48012, 109127724]
        );
        near(r.removals.last().unwrap().0, 3668.);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if hit { &[1502., 2407.] } else { &[] },
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
    let mut s = session(59, 2, 1, true);
    tap(&mut s, "A");
    s.advance(4400.);
    assert_eq!(s.world().active().unwrap().index, 2);
    tap(&mut s, "jump");
    s.advance(100.);
    assert!(s.world().active().is_none() && s.report().objects.is_empty());
}

#[test]
fn e070_sesto_elemento_counts_both_opening_hits_and_keeps_the_explosion_after_recovery() {
    for (dir, bag, held) in [
        (1, true, 55.),
        (-1, true, 55.),
        (1, true, 805.),
        (1, true, 1810.),
        (1, false, 55.),
        (-1, false, 55.),
    ] {
        let mut s = session(70, 0, dir, bag);
        assert!(s.input("A", true));
        s.advance(held);
        s.input("A", false);
        s.advance(4350. - held);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().objects().len(), 1);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 25703);
        check_times(r.motions.iter().map(|o| o.0), &[1., 163., 3229., 3545.]);
        near(r.end[0].0, 4164.);
        if bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[
                    386., 389., 542., 698., 851., 1002., 1156., 1310., 1460., 1613., 1769., 1918.,
                    2072., 2227., 2381., 2531., 2686., 2838., 2989., 3144., 3992.,
                ],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        s.advance(1800.);
        let r = s.report();
        near(r.removals[0].0, 5830.);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn e111_curtain_separates_the_field_from_its_finishing_object() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(111, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(1100.);
            if bag {
                assert_eq!(
                    s.world().targets()[0].statuses.contains_key("overpower"),
                    vp == 1 && dir == 1
                );
            }
            s.advance(5700.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [26416, 26417]
            );
            near(r.objects[1].0, if vp == 1 { 5279. } else { 3276. });
            near(r.removals[0].0, if vp == 1 { 5918. } else { 3917. });
            let waves = if vp != 1 && bag && dir == 1 { 20 } else { 0 };
            let finish = bag && (dir == 1 || vp == 2);
            assert_eq!(
                r.contacts.len(),
                waves + usize::from(finish),
                "{vp} {dir} {bag}"
            );
            assert_eq!(
                r.effects
                    .iter()
                    .filter(|o| o.1.ends_with("elementalcurtain_hit.ani"))
                    .count(),
                waves
            );
            if finish {
                near(
                    r.contacts.last().unwrap().0,
                    if vp == 1 { 5602. } else { 3601. },
                );
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn e111_only_vp1_can_shatter_early_and_it_does_not_cast_again() {
    for vp in 0..=2 {
        for ms in [1533., 1970., 2279., 3094.] {
            let mut s = session(111, vp, 1, true);
            tap(&mut s, "A");
            s.advance(ms);
            assert_eq!(s.press_skill(SkillKey::new(3, 1, 111), vp), vp == 1);
            s.input("A", false);
            s.advance(4700. - ms);
            let r = s.report();
            assert_eq!(r.costs.len(), 1);
            assert_eq!(r.motions.len(), 2);
            if vp == 1 {
                check_times(r.contacts.iter().map(|o| o.0), &[ms + 330.]);
                assert_eq!(r.objects.len(), 2);
                assert!(!s.world().targets()[0].statuses.contains_key("slow"));
            } else {
                assert_eq!(r.contacts.len(), 21);
            }
        }
    }
}
#[test]
fn e111_expanded_curtain_protects_only_inside_the_active_area() {
    let mut s = session(111, 2, 1, true);
    tap(&mut s, "A");
    s.advance(420.);
    let hp = s.world().actor().hp;
    tap(&mut s, "shift");
    assert_eq!(hp - s.world().actor().hp, 250);
    assert!(s.world().active().is_some());
    s.advance(600.);
    s.input("left", true);
    s.advance(1100.);
    s.input("left", false);
    tap(&mut s, "shift");
    assert_eq!(hp - s.world().actor().hp, 750);
    let mut scene = Scenario::new(SkillKey::new(3, 1, 111), 2).unwrap();
    scene.options["dir"] = json!(-1);
    scene.options["targets"] = json!([{"x":712,"y":255,"mode":"lock"}]);
    let mut edge = Session::new(crate::media(), scene).unwrap();
    edge.replay();
    assert_eq!(edge.report().contacts.len(), 21);
}

#[test]
fn e113_third_wave_ends_channel_and_finisher_stays_with_the_ground() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(113, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(870.);
            s.input("left", true);
            s.advance(1080.);
            s.input("left", false);
            assert_eq!(s.world().actor().pose.x < 610., vp == 2);
            if bag {
                assert_eq!(
                    s.world().targets()[0].statuses.contains_key("overpower"),
                    dir == 1
                );
            }
            s.advance(3150.);
            if bag {
                assert!(!s.world().targets()[0].statuses.contains_key("overpower"));
            }
            let r = s.report();
            let connects = dir == 1 && bag;
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, 26218);
            check_times(
                r.contacts.iter().map(|o| o.0),
                if connects {
                    &[745., 1395., 2046., 2938.]
                } else {
                    &[]
                },
            );
            near(
                r.end[0].0,
                if vp == 2 {
                    820.
                } else if connects {
                    2290.
                } else {
                    2187.
                },
            );
            near(r.removals[0].0, if connects { 4573. } else { 4365. });
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn e113_protection_is_limited_to_vp1_channel() {
    for vp in 0..=2 {
        let mut s = session(113, vp, 1, true);
        tap(&mut s, "A");
        s.advance(950.);
        let hp = s.world().actor().hp;
        tap(&mut s, "shift");
        assert_eq!(hp - s.world().actor().hp, if vp == 1 { 250 } else { 500 });
    }
}

#[test]
fn e307_growth_and_blast_stay_at_the_summoned_crystal() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(307, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(680.);
            s.input("left", true);
            s.advance(930.);
            s.input("left", false);
            s.advance(1800.);
            let blast = &s.world().objects()[0].track;
            near(blast.pose.x, 613. + dir as f64 * 300.);
            s.advance(1690.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            let id = if vp == 2 { 109127728 } else { 26501 };
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [id, id + 1]
            );
            near(r.end[0].0, 468.);
            near(r.objects[1].0, if vp == 1 { 3279. } else { 3288. });
            near(r.removals[1].0, if vp == 1 { 4862. } else { 4874. });
            check_times(
                r.effects
                    .iter()
                    .filter(|o| o.1.ends_with("_loop.ani"))
                    .map(|o| o.0),
                if vp == 1 {
                    &[225.]
                } else {
                    &[225., 830., 1483., 2188.]
                },
            );
            assert_eq!(
                r.effects
                    .iter()
                    .any(|o| o.1.contains("side_front_start01.ani")),
                vp != 2
            );
            assert_eq!(
                r.effects.iter().any(|o| o.1.contains("finish_back_00.ani")),
                vp == 2
            );
            assert_eq!(
                r.contacts.len(),
                usize::from(bag && (dir == 1 || vp == 1)),
                "{vp} {dir} {bag}"
            );
            if let Some(hit) = r.contacts.first() {
                near(hit.0, if vp == 1 { 3480. } else { 3494. });
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn e307_only_vp1_accepts_second_request_without_new_cast() {
    for vp in 0..=2 {
        for ms in [1585., 2012., 2347., 3156.] {
            let mut s = session(307, vp, 1, true);
            tap(&mut s, "A");
            s.advance(ms);
            assert_eq!(s.press_skill(SkillKey::new(3, 1, 307), vp), vp == 1);
            s.input("A", false);
            s.advance(5100. - ms);
            let r = s.report();
            assert_eq!(r.costs.len(), 1);
            assert_eq!(r.motions.len(), 2);
            assert_eq!(r.objects.len(), 2);
            assert_eq!(r.contacts.len(), 1);
            near(r.contacts[0].0, if vp == 1 { ms + 200. } else { 3494. });
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn e365_only_an_enabled_reach_can_summon_the_exploding_doll() {
    for branch in [1, 2, 4, 5] {
        for (dir, bag, x, success) in [
            (1, true, 713, true),
            (-1, true, 713, false),
            (1, false, 713, false),
            (1, true, 744, false),
        ] {
            let mut scene = Scenario::new(SkillKey::new(3, branch, 365), 0).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if bag {
                json!([{"x":x,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(415.);
            assert!(s.report().contacts.is_empty());
            s.advance(1610.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert_eq!(r.motions.len(), 2, "{branch} {dir} {bag} {:?}", r.motions);
            assert!(
                r.motions[1].1.ends_with(if success {
                    "keepoutsuccessbody.ani"
                } else {
                    "keepoutfail_body.ani"
                }),
                "{branch} {dir} {bag} {:?}",
                r.motions
            );
            assert_eq!(r.objects.len(), usize::from(success));
            assert_eq!(r.contacts.len(), usize::from(success), "{:?}", r.contacts);
            if branch == 1 {
                near(r.motions[1].0, if success { 496. } else { 370. });
                near(r.end[0].0, if success { 608. } else { 484. });
                if success {
                    near(r.contacts[0].0, 626.);
                    near(r.removals[0].0, 1576.);
                }
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn e390_beam_closes_after_fifteen_ticks_even_while_the_lightning_is_visible() {
    use dnf_sim::world::attack_bounds;
    for (dir, bag, hold) in [
        (1, true, 55.),
        (1, true, 680.),
        (1, true, 1620.),
        (-1, true, 55.),
        (1, false, 55.),
    ] {
        let mut s = session(390, 0, dir, bag);
        s.input("A", true);
        let mut at = 0.;
        for ms in [55., 140., 680., 1390., 1440., 1620., 2050.] {
            s.advance(ms - at);
            at = ms;
            if ms == hold {
                s.input("A", false);
            }
            if ms == 140. || ms == 680. {
                s.input("right", ms == 140.);
            }
            if ms == 1390. || ms == 1440. {
                let b = attack_bounds(&s.world().objects()[0].track);
                assert_eq!(b.is_empty(), ms == 1440., "{ms} {b:?}");
                if let Some(area) = b.first() {
                    assert!((786.5..=788.6).contains(&(area[3] - area[0])));
                }
            }
        }
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.actor[0], 613.);
        assert_eq!(r.objects.len(), 1);
        near(r.end[0].0, 1885.);
        near(r.removals[0].0, 1890.);
        if dir == 1 && bag {
            let expected: Vec<_> = (0..15).map(|i| 371. + 70. * f64::from(i)).collect();
            check_times(r.contacts.iter().map(|o| o.0), &expected);
        } else {
            assert!(r.contacts.is_empty());
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn e391_both_planets_stay_at_ground_level_while_the_caster_is_hidden() {
    for (dir, bag) in [(1, true), (-1, true), (1, false), (-1, false)] {
        let mut s = session(391, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(650.);
        if bag {
            assert!(!s.world().targets()[0].statuses.contains_key("overpower"));
        }
        let mut at = 650.;
        for (ms, motion) in [
            (4410., "planetcrashattackbox.ani"),
            (5490., "planetexplosionattackbox.ani"),
        ] {
            s.advance(ms - at);
            at = ms;
            let w = s.world();
            near(w.actor().pose.z, 2000.);
            if bag {
                assert!(w.targets()[0].statuses.contains_key("overpower"));
            }
            let planet = &w.objects()[0].track;
            assert!(
                planet.stage.motion.ends_with(motion),
                "{}",
                planet.stage.motion
            );
            assert_eq!(planet.pose.z, 0.);
            assert_eq!(planet.object, Some(109072275));
        }
        s.advance(290.);
        if bag {
            assert!(!s.world().targets()[0].statuses.contains_key("overpower"));
        }
        s.advance(2110.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.actor[2], 0.);
        near(r.end[0].0, 6766.);
        check_times(r.objects.iter().map(|o| o.0), &[4326., 5046.]);
        check_times(r.removals.iter().map(|o| o.0), &[4633., 5538.]);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if bag {
                &[4333., 5050., 5117., 5189., 5260., 5330., 5401., 5467.]
            } else {
                &[]
            },
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
#[test]
fn e391_both_observed_awakening_orders_have_separate_casts() {
    for (first, next, delay) in [(70, 391, 14925.), (391, 70, 17466.)] {
        let mut s = session(first, 0, 1, true);
        tap(&mut s, "A");
        s.advance(delay);
        assert!(
            s.press_skill(SkillKey::new(3, 1, next), 0),
            "{:?}",
            s.report().refused
        );
        s.advance(8200.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 29);
        assert_eq!(r.end.len(), 2);
        assert_eq!(r.costs.len(), 2);
    }
}
