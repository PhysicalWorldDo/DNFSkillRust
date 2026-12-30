//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(2, 4, id), variant).unwrap();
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

fn volley(s: &mut Session) {
    for t in [940., 1100., 1260., 1420., 1580.] {
        s.advance(t - s.world().time());
        tap(s, "X");
    }
    s.advance(2800.);
    assert!(s.report().refused.is_empty());
}
#[test]
fn s001_explosive_rounds_load_without_attacking_then_split_on_each_musket_impact() {
    for (seed, dir, bag) in [
        (20261220, 1, true),
        (20261221, 1, true),
        (20261220, -1, true),
        (20261220, 1, false),
    ] {
        let mut scene = Scenario::new(SkillKey::new(2, 4, 1), 0).unwrap();
        scene.inputs.clear();
        scene.options["seed"] = json!(seed);
        scene.options["dir"] = json!(dir);
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        tap(&mut s, "A");
        s.advance(500.);
        let r = s.report();
        near(r.end[0].0, 165.);
        assert!(r.objects.is_empty() && r.contacts.is_empty());
        volley(&mut s);
        let r = s.report();
        let front = dir > 0 && bag;
        let shot = if front { 1159. } else { 1088. };
        check_times(
            r.objects.iter().filter(|o| o.1 == 22007).map(|o| o.0),
            &[shot, shot + 38., shot + 480., shot + 518.],
        );
        let blasts: Vec<_> = r.objects.iter().filter(|o| o.1 == 109083396).collect();
        assert_eq!(blasts.len(), if bag { 12 } else { 0 }, "{:?}", r.objects);
        if bag {
            near(blasts[0].0, if front { 1169. } else { 1463. });
        }
        // Each 22007 makes one collision without a separate damage summary.
        let hits: &[f64] = if !front {
            &[]
        } else if seed == 20261220 {
            &[
                990., 1164., 1175., 1200., 1213., 1213., 1250., 1471., 1646., 1657., 1684., 1698.,
                1698., 1733.,
            ]
        } else {
            &[
                989., 1163., 1174., 1200., 1213., 1214., 1250., 1254., 1470., 1645., 1659., 1683.,
                1697., 1697., 1734., 1738., 1770.,
            ]
        };
        check_times(r.contacts.iter().map(|o| o.0), hits);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn s001_point_blank_swing_can_hit_with_the_muzzle_already_past_the_bag() {
    let mut s = session(1, 0, 1, true);
    tap(&mut s, "A");
    s.advance(195.);
    s.input("right", true);
    s.advance(570.);
    s.input("right", false);
    near(s.world().actor().pose.x, 737.);
    volley(&mut s);
    let r = s.report();
    assert_eq!(r.objects.len(), 4);
    assert!(r.objects.iter().all(|o| o.1 == 22007));
    check_times(r.contacts.iter().map(|o| o.0), &[986., 1464.]);
    near(r.removals[0].0, 1714.);
}

#[test]
fn s002_special_rounds_pause_then_keep_flying_instead_of_splitting() {
    for (switch, dir, bag) in [
        (false, 1, true),
        (true, 1, true),
        (false, -1, true),
        (false, 1, false),
    ] {
        let mut s = session(if switch { 1 } else { 2 }, 0, dir, bag);
        if switch {
            tap(&mut s, "A");
            s.advance(320.);
            assert!(s.select(SkillKey::new(2, 4, 2), 0));
        }
        tap(&mut s, "A");
        s.advance(320.);
        assert!(s.report().objects.is_empty() && s.report().contacts.is_empty());
        volley(&mut s);
        let r = s.report();
        assert_eq!(r.objects.len(), 4);
        assert!(r.objects.iter().all(|o| o.1 == 22007));
        if dir > 0 && bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[989., 1164., 1202., 1465., 1643., 1680.],
            );
            check_times(
                r.removals.iter().map(|o| o.0),
                &[1764., 1805., 2243., 2288.],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
        s.reset();
        assert_eq!(s.world().var("spitfireAmmo"), 0.);
    }
}

#[test]
fn s048_cross_fire_keeps_the_two_support_gunners_but_only_the_center_shot_hits() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(48, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1600.);
        let r = s.report();
        check_times(r.objects.iter().map(|o| o.0), &[25., 25., 119., 126., 127.]);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109054650, 109054650, 26303, 26303, 26303]
        );
        check_times(
            r.contacts.iter().map(|o| o.0),
            if dir > 0 && bag {
                &[120., 122., 181., 238., 302., 360.]
            } else {
                &[]
            },
        );
        near(r.end[0].0, 455.);
        check_times(
            r.removals.iter().map(|o| o.0),
            &[639., 639., 1138., 1138., 1383.],
        );
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
}

#[test]
fn s052_piercing_rounds_pass_through_the_bag_at_the_higher_muzzle_speed() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(52, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(400.);
        let r = s.report();
        near(r.end[0].0, 168.);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
        volley(&mut s);
        let r = s.report();
        assert_eq!(r.objects.len(), 4);
        assert!(r.objects.iter().all(|o| o.1 == 22007));
        if dir > 0 && bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[985., 1168., 1205., 1469., 1643., 1680.],
            );
            check_times(
                r.removals.iter().map(|o| o.0),
                &[1651., 1688., 2126., 2164.],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
}

#[test]
fn ammunition_demos_show_the_two_volleys_and_restart_from_the_reload() {
    for id in [1, 2, 52] {
        let scene = Scenario::new(SkillKey::new(2, 4, id), 0).unwrap();
        let mut s = Session::new(crate::media(), scene).unwrap();
        for _ in 0..2 {
            s.replay();
            let r = s.report();
            assert_eq!(r.begin.iter().map(|o| o.1).collect::<Vec<_>>(), [id, 0, 0]);
            assert_eq!(r.motions.len(), 5);
            assert_eq!(r.objects.len(), if id == 1 { 16 } else { 4 });
            assert_eq!(r.contacts.len(), if id == 1 { 14 } else { 6 });
            assert_eq!(r.removals.len(), r.objects.len());
            assert!(r.missing.is_empty() && r.refused.is_empty());
        }
    }
}

#[test]
fn s053_napalm_separates_the_blast_floor_and_expiry_for_each_variant() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(53, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(5400.);
            let r = s.report();
            let front = dir > 0 && bag;
            let mut hits = vec![];
            if front {
                hits.push(28.);
            }
            if vp == 0 && front || vp == 1 && bag {
                hits.push(555.);
            }
            let floor = if vp == 0 && front {
                15
            } else if vp == 2 && bag {
                10
            } else {
                0
            };
            for i in 0..floor {
                hits.push(555. + i as f64 * 250.5);
            }
            let ids: &[u32] = if vp == 1 {
                &[26304, 26305]
            } else {
                &[26304, 26305, 26306]
            };
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                ids,
                "vp {vp}"
            );
            near(r.end[0].0, 809.);
            check_times(r.contacts.iter().map(|o| o.0), &hits);
            near(r.removals[0].0, 550.);
            near(
                r.removals[1].0,
                if vp == 2 {
                    2050.
                } else if vp == 1 && bag || vp == 0 && front {
                    1500.
                } else {
                    1450.
                },
            );
            if vp != 1 {
                let end = if vp == 0 {
                    if front { 4882. } else { 4113. }
                } else if bag {
                    3560.
                } else {
                    3058.
                };
                near(r.removals[2].0, end);
            }
            if vp == 2 {
                check_times(r.effects.iter().map(|o| o.0), &[550., 551.]);
                check_times(r.releases.iter().map(|o| o.0), &[1338., 1658.]);
            }
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn s056_g14_uses_the_shared_fuse_and_latches_elevation_at_release() {
    for (aim, dir, x, z) in [
        ("up", 1, 894., 197.),
        ("down", 1, 701., 0.),
        ("", 1, 866., 0.),
        ("", -1, 361., 0.),
    ] {
        let mut s = session(56, 0, dir, dir < 0);
        if !aim.is_empty() {
            s.input(aim, true);
        }
        tap(&mut s, "A");
        s.advance(325.);
        if !aim.is_empty() {
            s.input(aim, false);
        }
        s.advance(410.);
        let t = &s.world().objects()[0].track;
        assert!(
            (t.pose.x - x).abs() < 4. && (t.pose.z - z).abs() < 3.,
            "{aim} {:?}",
            t.pose
        );
        assert!(t.stage.motion.ends_with(if z > 0. {
            "grenadenonebombairdodge.ani"
        } else {
            "grenadenonebombfloordodge.ani"
        }));
        s.advance(660.);
        let r = s.report();
        assert!(r.contacts.is_empty() && r.missing.is_empty());
        near(r.removals[0].0, if z > 0. { 1189. } else { 1117. });
    }
}
#[test]
fn s056_g14_cancels_a_musket_swing_before_the_bullets_and_checks_rethrow_time() {
    for lead in [false, true] {
        let mut s = session(56, 0, 1, true);
        if lead {
            tap(&mut s, "X");
            s.advance(125.);
        }
        tap(&mut s, "A");
        s.advance(3200.);
        assert!(!s.input("A", true));
        s.input("A", false);
        s.advance(4500.);
        tap(&mut s, "A");
        s.advance(800.);
        let r = s.report();
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [22219, 22219]
        );
        assert_eq!(r.costs.len(), 2);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if lead {
                &[43., 189., 7890.]
            } else {
                &[65., 7765.]
            },
        );
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
}

fn elemental_grenade(id: u32, object: u32, stem: &str, air_end: f64, ground_end: f64) {
    for (aim, dir, bag) in [
        ("", 1, true),
        ("", -1, true),
        ("", 1, false),
        ("up", 1, false),
        ("down", 1, false),
        ("up", 1, true),
        ("down", 1, true),
    ] {
        let mut s = session(id, 0, dir, bag);
        if aim != "" {
            s.input(aim, true);
        }
        tap(&mut s, "A");
        s.advance(300.);
        if aim != "" {
            s.input(aim, false);
        }
        s.advance(415.);
        let close = dir > 0 && bag;
        let air = close || aim == "up";
        if !close {
            let t = &s.world().objects()[0].track;
            let layer = if air { "air" } else { "floor" };
            assert!(
                t.stage
                    .motion
                    .ends_with(&format!("{stem}bomb{layer}dodge.ani"))
            );
            assert!((t.pose.z - if air { 197. } else { 0. }).abs() < 3.);
        }
        s.advance(900.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, object);
        assert_eq!(r.effects.len(), if id == 58 { 3 } else { 1 });
        assert_eq!(r.releases.len(), r.effects.len());
        near(r.end[0].0, 257.);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if close { &[67.] } else { &[] },
        );
        near(
            r.removals[0].0,
            if close {
                air_end
            } else if air {
                air_end + 560.
            } else {
                ground_end
            },
        );
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
    let mut s = session(id, 0, 1, true);
    tap(&mut s, "A");
    s.advance(3290.);
    assert!(!s.input("A", true));
    s.input("A", false);
    s.advance(4515.);
    let next = if id == 58 {
        assert!(!s.input("A", true));
        s.input("A", false);
        s.advance(4323.);
        12128.
    } else {
        7805.
    };
    tap(&mut s, "A");
    s.advance(950.);
    check_times(s.report().contacts.iter().map(|o| o.0), &[67., next + 67.]);
}
#[test]
fn s057_light_grenade_triggers_once_and_preserves_the_longer_floor_explosion() {
    elemental_grenade(57, 22220, "grenadelight", 630., 1255.);
}

#[test]
fn s058_ice_grenade_draws_both_frost_layers_and_has_its_own_cooldown() {
    elemental_grenade(58, 22221, "grenadeice", 698., 1256.);
}

#[test]
fn s070_black_roses_fire_the_full_barrage_after_the_caster_returns_to_idle() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(70, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(8400.);
        let r = s.report();
        near(r.end[0].0, 539.);
        assert_eq!(r.objects.len(), 111);
        for (id, n, first, last) in [
            (22234, 8, 1856., 6268.),
            (22235, 90, 1697., 6594.),
            (22236, 8, 1856., 6268.),
        ] {
            let at: Vec<_> = r
                .objects
                .iter()
                .filter(|o| o.1 == id)
                .map(|o| o.0)
                .collect();
            assert_eq!(at.len(), n);
            near(at[0], first);
            near(at[n - 1], last);
        }
        let times: Vec<_> = r.contacts.iter().map(|o| o.0).collect();
        // Each of the eight grenades has a contact-only trigger before damage.
        assert_eq!(
            times.len(),
            if !bag {
                0
            } else if dir > 0 {
                106 + 8
            } else {
                98 + 8
            },
            "{times:?}"
        );
        if bag {
            near(times[0], if dir > 0 { 1822. } else { 1699. });
            near(*times.last().unwrap(), if dir > 0 { 6776. } else { 6605. });
        }
        assert_eq!(r.removals.len(), 111);
        near(r.removals.last().unwrap().0, 7621.);
        assert!(
            r.missing.is_empty(),
            "{:?}",
            &r.missing[..r.missing.len().min(5)]
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn s070_the_direction_at_deployment_moves_the_squad_but_walking_after_cast_does_not() {
    for (key, x, y) in [
        ("right", 681., 255.),
        ("left", 642., 255.),
        ("up", 663., 241.),
        ("down", 663., 266.),
    ] {
        let mut s = session(70, 0, 1, true);
        tap(&mut s, "A");
        s.advance(230.);
        s.input(key, true);
        s.advance(640.);
        s.input(key, false);
        for _ in 0..2 {
            let mgr = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(22229))
                .unwrap();
            let p = mgr.track.pose;
            assert!((p.x - x).abs() < 4. && (p.y - y).abs() < 4., "{key} {p:?}");
            s.advance(1100.);
        }
        s.advance(5100.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 114, "{key}");
        assert_eq!(r.removals.len(), 111);
    }
}

#[test]
fn s070_demo_runs_until_the_squad_leaves() {
    let demo = Scenario::new(SkillKey::new(2, 4, 70), 0).unwrap();
    let mut s = Session::new(crate::media(), demo).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(r.contacts.len(), 114);
    assert_eq!(r.removals.len(), 111);
    assert!(
        r.missing.is_empty() && s.world().objects().is_empty() && s.world().effects().is_empty()
    );
}

#[test]
fn s077_c4_disk_is_a_trigger_and_only_the_attached_charge_detonates() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(77, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(1700.);
            let r = s.report();
            near(r.end[0].0, 156.);
            if dir > 0 && bag {
                check_times(r.objects.iter().map(|o| o.0), &[94., 106.]);
                assert_eq!(r.objects[1].1, 22283);
                if vp != 1 {
                    assert_eq!(r.contacts.len(), 1);
                    assert_eq!(r.removals.len(), 1);
                    s.advance(9600.);
                }
                let r = s.report();
                check_times(
                    r.contacts.iter().map(|o| o.0),
                    &[102., if vp == 1 { 115. } else { 10431. }],
                );
                check_times(
                    r.removals.iter().map(|o| o.0),
                    &[102., if vp == 1 { 675. } else { 10995. }],
                );
            } else {
                assert!(r.contacts.is_empty());
                assert_eq!(r.objects.len(), 1);
                near(r.removals[0].0, 175.);
            }
            assert!(s.report().missing.is_empty(), "{:?}", s.report().missing);
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn s077_second_press_is_a_free_remote_action_and_only_vp2_allows_a_new_throw() {
    for vp in 0..=2 {
        let mut s = session(77, vp, 1, true);
        tap(&mut s, "A");
        s.advance(1850.);
        if vp == 1 {
            assert!(!s.input("A", true));
            continue;
        }
        tap(&mut s, "A");
        s.advance(1850.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1);
        assert_eq!(r.objects.len(), 2);
        assert_eq!(r.contacts.len(), 2);
        near(r.end[1].0, 2061.);
        assert!(
            r.motions
                .last()
                .unwrap()
                .1
                .ends_with("c4remoteexp_body.ani")
        );
        assert_eq!(s.input("A", true), vp == 2);
        s.input("A", false);
        s.advance(700.);
        let r = s.report();
        assert_eq!(r.objects.len(), if vp == 2 { 4 } else { 2 });
        assert_eq!(r.contacts.len(), if vp == 2 { 3 } else { 2 });
        assert!(s.world().cooldown(77) > 0.);
    }
}
#[test]
fn s077_disc_can_cancel_the_swing_and_the_throw_does_not_queue_an_early_x() {
    for vp in 0..=2 {
        let mut s = session(77, vp, 1, true);
        tap(&mut s, "X");
        s.advance(122.);
        tap(&mut s, "A");
        s.advance(550.);
        let r = s.report();
        assert_eq!(r.objects.len(), 2);
        assert_eq!(r.contacts.len(), if vp == 1 { 3 } else { 2 });
        s.reset();
        tap(&mut s, "A");
        s.advance(107.);
        tap(&mut s, "X");
        s.advance(138.);
        tap(&mut s, "X");
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.objects.len(), 4);
        assert!(r.refused.is_empty());
    }
}

#[test]
fn s103_gravity_grenade_keeps_the_field_until_each_variants_own_finish() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(103, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(1220.);
            if vp == 2 {
                let t = &s.world().objects()[0].track;
                assert!(t.strike().unwrap().contact_only);
                assert!(!s.input("A", true));
                s.input("A", false);
            }
            s.advance(7500.);
            let r = s.report();
            near(r.end[0].0, 198.);
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, 26353);
            let (n, finish, end) = match vp {
                0 => (30, 3818., 4429.),
                1 => (15, 2321., 2932.),
                _ => (1, 6937., 8137.),
            };
            let mut times = vec![];
            if bag && dir > 0 {
                times.extend((0..n).map(|i| 817. + i as f64 * 100.));
                times.push(finish);
            }
            check_times(r.contacts.iter().map(|o| o.0), &times);
            near(r.removals[0].0, end);
            assert_eq!(r.effects.len(), 5);
            assert_eq!(r.effects.len(), r.releases.len());
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

#[test]
fn s109_sniper_targets_the_bag_in_either_direction_and_only_vp2_has_camouflage() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(109, vp, dir, bag);
            if vp == 1 && !bag {
                assert!(!s.input("A", true));
                assert!(s.report().costs.is_empty());
                continue;
            }
            tap(&mut s, "A");
            s.advance(1600.);
            let r = s.report();
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, if vp == 1 { 109082145 } else { 26307 });
            near(r.end[0].0, if vp == 1 { 328. } else { 555. });
            let times: &[f64] = if vp == 1 {
                &[293.]
            } else if dir > 0 && bag {
                &[8., 189.]
            } else {
                &[]
            };
            check_times(r.contacts.iter().map(|o| o.0), times);
            near(r.removals[0].0, if vp == 1 { 1094. } else { 658. });
            assert_eq!(
                r.effects
                    .iter()
                    .any(|e| e.1.ends_with("bustershootvpcamouflage_00.ani")),
                vp == 2
            );
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn s109_vp1_joins_the_windup_instead_of_cancelling_the_two_musket_bullets() {
    for vp in 0..=2 {
        let mut s = session(109, vp, 1, true);
        tap(&mut s, "X");
        s.advance(105.);
        tap(&mut s, "A");
        s.advance(1500.);
        let r = s.report();
        assert_eq!(r.objects.len(), if vp == 1 { 3 } else { 1 });
        check_times(
            r.contacts.iter().map(|o| o.0),
            if vp == 1 {
                &[32., 212., 254., 399.]
            } else {
                &[41., 113., 294.]
            },
        );
    }
}

#[test]
fn s115_ten_round_salvo_has_two_flight_times_and_only_vp1_tracks_the_bag() {
    for vp in 0..=1 {
        for (dir, bag, up) in [
            (1, true, false),
            (-1, true, false),
            (1, false, false),
            (1, true, true),
        ] {
            let mut s = session(115, vp, dir, bag);
            if up {
                s.input("up", true);
            }
            tap(&mut s, "A");
            s.advance(255.);
            if up {
                s.input("up", false);
            }
            s.advance(4600.);
            let r = s.report();
            near(r.end[0].0, 479.);
            assert_eq!(r.objects.len(), 21 + vp as usize);
            for id in [25670, 25674] {
                assert_eq!(r.objects.iter().filter(|o| o.1 == id).count(), 10);
            }
            let expected: Vec<_> = if !bag {
                vec![]
            } else if vp == 1 {
                (0..10).map(|i| 695. + i as f64 * 201.).collect()
            } else if up {
                vec![1299., 1902., 2103.]
            } else {
                (0..10).map(|i| 1298. + i as f64 * 201.).collect()
            };
            check_times(r.contacts.iter().map(|o| o.0), &expected);
            if bag && !up {
                near(
                    r.removals.last().unwrap().0,
                    if vp == 0 { 4128. } else { 3512. },
                );
            }
            assert_eq!(r.removals.len(), r.objects.len());
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}
#[test]
fn s115_vp2_uses_one_side_blast_and_two_relays_even_when_turning_after_cast() {
    for (dir, bag, steer) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(115, 2, dir, bag);
        tap(&mut s, "A");
        s.advance(180.);
        if steer {
            s.input("left", true);
        }
        s.advance(800.);
        if steer {
            s.input("left", false);
        }
        s.advance(2100.);
        let r = s.report();
        let front = dir > 0 && bag;
        assert_eq!(r.objects.len(), if front { 3 } else { 1 });
        assert_eq!(r.objects[0].1, 109130428);
        near(r.end[0].0, 483.);
        check_times(
            r.contacts.iter().map(|o| o.0),
            if front { &[508., 572., 633.] } else { &[] },
        );
        near(r.releases[0].0, 2218.);
        near(r.removals.last().unwrap().0, 2360.);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
    }
}

#[test]
fn s116_super_nova_keeps_the_landed_bomb_and_scorch_mark_independent_of_the_actor() {
    for (dir, bag, walk) in [
        (1, true, false),
        (-1, true, false),
        (1, false, false),
        (1, true, true),
    ] {
        let mut s = session(116, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(116.);
        if walk {
            s.input("left", true);
        }
        s.advance(852.);
        if walk {
            s.input("left", false);
        }
        s.advance(4520.);
        let mark = &s.world().objects()[0].track;
        assert_eq!(mark.object, Some(25711));
        assert!(
            (mark.pose.x - if dir > 0 { 917. } else { 310. }).abs() < 3.,
            "{:?}",
            mark.pose
        );
        s.advance(2600.);
        let r = s.report();
        near(r.end[0].0, 675.);
        check_times(r.objects.iter().map(|o| o.0), &[601., 3809.]);
        check_times(r.removals.iter().map(|o| o.0), &[4965., 7697.]);
        let times: &[f64] = if dir > 0 && bag {
            &[
                1277., 2305., 2404., 2509., 2613., 2716., 2817., 2917., 3021., 3120., 3226., 3325.,
                3428., 3530., 3635., 3733.,
            ]
        } else {
            &[]
        };
        check_times(r.contacts.iter().map(|o| o.0), times);
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
    let mut demo = Session::new(
        crate::media(),
        Scenario::new(SkillKey::new(2, 4, 116), 0).unwrap(),
    )
    .unwrap();
    demo.replay();
    assert_eq!(demo.report().removals.len(), 2);
    assert_eq!(demo.report().contacts.len(), 16);
}

#[test]
fn s118_smart_grenade_waits_for_the_host_and_only_reacts_once_per_volley() {
    let mut s = session(118, 0, 1, true);
    tap(&mut s, "A");
    s.advance(15500.);
    assert!(s.report().contacts.is_empty());
    let device = &s.world().objects()[0].track;
    assert!(device.stage.motion.ends_with("g-38argnonattack.ani"));
    near(device.pose.x, 713.);
    near(device.pose.z, 116.);
    s.reset();
    assert!(s.world().objects().is_empty());
    let mut demo = Session::new(
        crate::media(),
        Scenario::new(SkillKey::new(2, 4, 118), 0).unwrap(),
    )
    .unwrap();
    demo.replay();
    let r = demo.report();
    assert_eq!(r.objects.len(), 31, "{:?}", r.objects);
    assert_eq!(r.contacts.len(), 36);
    for id in [25702, 30582, 30576] {
        assert_eq!(r.objects.iter().filter(|o| o.1 == id).count(), 6);
    }
    check_times(
        r.objects.iter().filter(|o| o.1 == 30582).map(|o| o.0),
        &[1266., 1978., 2688., 3399., 4110., 4815.],
    );
    assert_eq!(r.removals.len(), 30);
    assert!(
        r.missing.is_empty() && r.refused.is_empty(),
        "{:?} {:?}",
        r.missing,
        r.refused
    );
}
#[test]
fn s118_vp1_needs_a_host_but_vp2_also_hits_the_rear_bag() {
    for vp in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(118, vp, dir, bag);
            tap(&mut s, "A");
            s.advance(5000.);
            let r = s.report();
            near(r.end[0].0, if vp == 2 { 399. } else { 128. });
            assert_eq!(r.objects.len(), 1);
            if vp == 2 {
                let mut hits: Vec<_> = (0..13).map(|i| 800. + 100. * i as f64).collect();
                hits.push(2359.);
                check_times(
                    r.contacts.iter().map(|o| o.0),
                    if bag { &hits } else { &[] },
                );
                near(r.removals[0].0, 4009.);
            } else if vp == 1 && bag && dir > 0 {
                check_times(r.contacts.iter().map(|o| o.0), &[1846.]);
                near(r.removals[0].0, 2741.);
            } else {
                assert!(r.contacts.is_empty() && r.removals.is_empty());
            }
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}

fn charged(direction: &str, id: u32, vp: u32) -> Session {
    let mut s = session(261, 0, 1, true);
    tap(&mut s, "A");
    s.advance(252.);
    assert!(!s.world().has("overcharge") && s.world().active().is_some());
    s.input(direction, true);
    s.advance(20.);
    s.input(direction, false);
    s.advance(128.);
    assert!(s.world().has("overcharge") && s.world().active().is_none());
    let r = s.report();
    near(r.end[0].0, 258.);
    assert!(r.objects.is_empty() && r.contacts.is_empty());
    assert_eq!(
        s.world().actor().pose.dir,
        if direction == "left" { -1 } else { 1 }
    );
    assert!(s.select(SkillKey::new(2, 4, id), vp));
    tap(&mut s, "A");
    s
}

#[test]
fn s261_overcharge_waits_for_a_direction_and_preserves_buster_camouflage() {
    for (key, tag) in [
        ("right", "ice"),
        ("left", "fire"),
        ("up", "light"),
        ("down", "normal"),
    ] {
        let mut s = charged(key, 109, 2);
        s.advance(300.);
        let r = s.report();
        assert_eq!(
            r.effects
                .iter()
                .filter(|e| e.1.contains(&format!("chargebuster_ready_{tag}")))
                .count(),
            2,
            "{:?}",
            r.effects
        );
        assert!(r.effects.iter().any(|e| e.1.contains("vpcamouflage")));
        assert!(s.world().objects().iter().any(|o| {
            o.track
                .stage
                .motion
                .ends_with(&format!("chargebuster_shot_{tag}.ani"))
        }));
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        s.reset();
        assert!(!s.world().has("overcharge"));
    }
    let mut s = session(261, 0, 1, false);
    tap(&mut s, "A");
    s.advance(4200.);
    assert!(!s.world().has("overcharge") && s.world().active().is_none());
}

#[test]
fn s261_ice_load_changes_only_the_appropriate_shots() {
    let mut s = charged("right", 48, 0);
    s.advance(400.);
    for (name, count) in [("iceshoot01.ani", 1), ("mushoot01.ani", 2)] {
        assert_eq!(
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.stage.motion.ends_with(name))
                .count(),
            count
        );
    }
    assert_eq!(s.report().contacts.len(), 6);
    for vp in 0..3 {
        let mut s = charged("right", 53, vp);
        s.advance(485.);
        let bullet = if vp == 2 { "fire" } else { "ice" };
        assert!(s.world().objects().iter().any(|o| {
            o.track
                .stage
                .motion
                .ends_with(&format!("napalm_bullet_{bullet}01.ani"))
        }));
        s.advance(970.);
        if vp == 0 {
            assert!(
                s.world().objects().iter().any(|o| o
                    .track
                    .stage
                    .motion
                    .ends_with("napalm_floorb_ice01.ani"))
            );
        }
        s.advance(4100.);
        assert_eq!(
            s.report().objects.iter().filter(|o| o.1 == 26306).count(),
            usize::from(vp != 1)
        );
        assert!(s.report().missing.is_empty() && s.world().objects().is_empty());
    }
    let mut s = charged("right", 115, 1);
    s.advance(4000.);
    let r = s.report();
    assert_eq!(r.objects.iter().filter(|o| o.1 == 25672).count(), 10);
    assert_eq!(r.contacts.len(), 10);
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    let mut s = charged("right", 1, 0);
    volley(&mut s);
    assert_eq!(
        s.report()
            .effects
            .iter()
            .filter(|e| e.1.contains("bulletexplosiveiceboom"))
            .count(),
        12
    );
    let mut s = charged("right", 52, 0);
    volley(&mut s);
    check_times(
        s.report()
            .removals
            .iter()
            .filter(|o| o.1 == 22007)
            .map(|o| o.0),
        &[1713., 1752., 2189., 2230.],
    );
}

#[test]
fn s267_claymore_arms_after_recovery_and_retains_the_floor_until_release() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(267, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(155.);
        let r = s.report();
        near(r.end[0].0, 107.);
        assert_eq!(r.objects[0].1, 109054651);
        near(r.objects[0].0, 8.);
        let mine = &s.world().objects()[0].track;
        assert_eq!(mine.pose.x, 613. + 100. * f64::from(dir));
        assert!(r.contacts.is_empty());
        s.advance(920.);
        let r = s.report();
        check_times(
            r.contacts.iter().map(|e| e.0),
            if bag && dir == 1 { &[333.] } else { &[] },
        );
        check_times(r.removals.iter().map(|e| e.0), &[934.]);
        check_times(r.releases.iter().map(|e| e.0), &[991.]);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn s340_eternal_busters_finish_at_the_cast_origin_and_leave_after_the_last_blast() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(340, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(1120.);
        near(s.report().end[0].0, 1092.);
        s.input("left", true);
        s.advance(850.);
        s.input("left", false);
        assert!(s.world().actor().pose.x < 613.);
        let finisher = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109064018))
            .unwrap();
        assert_eq!(finisher.track.pose.x, 613.);
        assert_eq!(finisher.track.pose.dir, dir);
        s.advance(730.);
        let r = s.report();
        check_times(r.objects.iter().map(|e| e.0), &[8., 901., 948., 1900.]);
        check_times(
            r.contacts.iter().map(|e| e.0),
            if bag {
                &[
                    904., 951., 1000., 1000., 1050., 1101., 1101., 1147., 1197., 1201., 1247.,
                    1297., 1350., 1401., 1447., 1497., 1547., 1601., 1651., 1700., 1905.,
                ]
            } else {
                &[]
            },
        );
        check_times(
            r.removals.iter().map(|e| e.0),
            &[1302., 1752., 2110., 2613.],
        );
        assert!(r.missing.is_empty() && s.world().objects().is_empty());
    }
}

#[test]
fn s341_storm_aim_and_confirm_move_the_entire_salvo_and_release_the_reticle() {
    for (dir, arrow, button, at, hold, expected, x, y, bag) in [
        (1, "", "", 1750., 0., 2323., 883., 255., true),
        (-1, "", "", 1750., 0., 2323., 343., 255., true),
        (1, "up", "X", 1750., 0., 2320., 883., 100., true),
        (1, "down", "X", 1750., 0., 2320., 883., 410., true),
        (1, "left", "X", 1750., 0., 2320., 352., 255., true),
        (1, "right", "Z", 1740., 60., 1868., 1213., 255., true),
        (1, "right", "X", 1740., 0., 2320., 1213., 255., false),
        (1, "", "X", 1210., 110., 1336., 883., 255., true),
        (1, "", "A", 1750., 60., 1878., 883., 255., true),
    ] {
        let mut s = session(341, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(610.);
        if !arrow.is_empty() {
            s.input(arrow, true);
            s.advance(665.);
            s.input(arrow, false);
        }
        s.advance(at - s.world().time());
        if !button.is_empty() {
            assert!(s.input(button, true));
            s.advance(hold);
            s.input(button, false);
        }
        s.advance(expected + 1450. - s.world().time());
        let r = s.report();
        near(r.motions[1].0, expected);
        assert_eq!(s.world().objects().len(), 2);
        for o in s.world().objects() {
            let q = o.track.pose;
            assert!(
                (q.x - x).abs() < 7. && (q.y - y).abs() < 4. && q.z == 64.,
                "{arrow} {button} {q:?}"
            );
        }
        s.advance(4200.);
        let r = s.report();
        near(r.end[0].0, expected + 5163.);
        if bag {
            check_times(
                r.contacts.iter().map(|e| e.0 - expected),
                &[
                    1268., 1366., 1466., 1566., 1666., 1766., 1866., 1966., 2066., 2166., 2266.,
                    2366., 3908., 4210., 4335., 4464., 4595.,
                ],
            );
        } else {
            assert!(r.contacts.is_empty());
        }
        assert_eq!(r.releases.len(), 2);
        for e in r.releases {
            near(e.0, expected + 5163.);
        }
        assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn s402_normal_scope_misses_beyond_its_slices_and_can_fire_all_eight_or_manually() {
    for (dir, travel, manual, bag) in [
        (1, 0., false, true),
        (-1, 0., false, true),
        (1, 665., false, true),
        (1, 180., true, true),
        (1, 180., false, false),
    ] {
        let mut s = session(402, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(610.);
        if travel > 0. {
            s.input("right", true);
            s.advance(travel);
            s.input("right", false);
        }
        if manual {
            s.advance(850. - s.world().time());
            s.input("down", true);
            s.advance(208.);
            s.input("down", false);
        }
        let start = if manual { 1550. } else { 1670. };
        for j in 0..if manual { 8 } else { 1 } {
            s.advance(start + 554. * f64::from(j) - s.world().time());
            tap(&mut s, if manual { "X" } else { "A" });
            if j == 0 {
                s.advance(35.);
                let p = s
                    .world()
                    .objects()
                    .iter()
                    .find(|o| o.track.object == Some(109083379))
                    .unwrap()
                    .track
                    .pose;
                assert!((p.x - 613. - travel * 0.55).abs() < 4.);
                assert!((p.y - if manual { 183. } else { 115. }).abs() < 4.);
            }
        }
        s.advance(3500.);
        let r = s.report();
        let shots: Vec<_> = (0..8)
            .map(|i| start + 12. + f64::from(i) * if manual { 554. } else { 258. })
            .collect();
        check_times(
            r.objects.iter().filter(|o| o.1 == 109083379).map(|o| o.0),
            &shots,
        );
        check_times(
            r.contacts.iter().map(|o| o.0),
            if bag && travel < 300. { &shots } else { &[] },
        );
        near(r.end[0].0, shots[7] + 300.);
        assert!(
            r.missing.is_empty() && r.refused.is_empty(),
            "{:?}",
            r.missing
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
#[test]
fn s402_scope_cancels_without_a_shot_and_vp1_ignores_the_repeat_key() {
    for (vp, cancel, end) in [
        (0, false, 20508.),
        (1, false, 4554.),
        (0, true, 584.),
        (1, true, 581.),
    ] {
        let mut s = session(402, vp, 1, true);
        tap(&mut s, "A");
        if cancel {
            s.advance(275.);
            tap(&mut s, "jump");
        } else if vp == 1 {
            s.advance(1670.);
            tap(&mut s, "A");
        }
        s.advance(end + 1200.);
        let r = s.report();
        near(r.end[0].0, end);
        assert_eq!(r.objects.len(), 1);
        near(r.removals[0].0, end + 230.);
        assert!(r.contacts.is_empty() && s.world().effects().is_empty());
    }
}
#[test]
fn s402_scope_single_shot_and_ammunition_relays_are_counted_per_enemy() {
    for (ammo, hits, relays) in [(0, 1, 0), (1, 4, 3), (2, 1, 1), (52, 2, 1)] {
        let mut s = if ammo == 0 {
            session(402, 1, 1, true)
        } else {
            charged("right", ammo, 0)
        };
        if ammo != 0 {
            s.advance(2000.);
            assert!(s.select(SkillKey::new(2, 4, 402), 1));
        }
        let start = s.world().time();
        tap(&mut s, "A");
        s.advance(610.);
        s.input("right", true);
        s.advance(665.);
        s.input("right", false);
        s.advance(465.);
        tap(&mut s, "X");
        s.advance(115.);
        let pos = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(109083379))
            .unwrap()
            .track
            .pose;
        assert!((pos.x - 632.).abs() < 10., "{pos:?}");
        s.advance(1850.);
        let r = s.report();
        assert_eq!(r.contacts.len(), hits, "{ammo} {:?}", r.contacts);
        near(r.contacts[0].0 - start, 1752.);
        near(r.end.last().unwrap().0 - start, 2046.);
        assert_eq!(r.objects.iter().filter(|o| o.1 == 30582).count(), relays);
        assert!(
            s.world().objects().is_empty() && r.missing.is_empty(),
            "{:?}",
            r.missing
        );
    }
}
#[test]
fn s402_flare_is_targeted_on_either_side_and_ticks_after_the_gunner_recovers() {
    for dir in [1, -1] {
        let mut s = session(402, 2, dir, true);
        tap(&mut s, "A");
        s.advance(500.);
        let p = s.world().objects()[0].track.pose;
        assert_eq!([p.x, p.y, p.z], [713., 256., 111.]);
        s.input("right", true);
        s.advance(2400.);
        let r = s.report();
        near(r.end[0].0, 385.);
        check_times(
            r.contacts.iter().map(|o| o.0),
            &[1314., 1351., 1391., 1430.],
        );
        near(r.removals[0].0, 2165.);
        assert!(
            r.missing.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty(),
            "{:?}",
            r.missing
        );
    }
    let mut s = session(402, 2, 1, false);
    assert!(!s.input("A", true));
    assert!(s.report().objects.is_empty());
}

#[test]
fn s402_can_interrupt_the_musket_after_its_first_contact() {
    for vp in 0..3 {
        let mut s = session(402, vp, 1, true);
        tap(&mut s, "X");
        s.advance(123.);
        tap(&mut s, "A");
        s.advance(2200.);
        let r = s.report();
        assert!(!r.objects.iter().any(|o| o.1 == 22007));
        assert_eq!(r.contacts.len(), if vp == 2 { 5 } else { 1 });
        assert!(r.refused.is_empty());
    }
}

#[test]
fn s403_maxwell_field_only_follows_a_hit_and_shrinks_before_retiring() {
    for vp in 0..=1 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut scene = Scenario::new(SkillKey::new(2, 4, 403), vp).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = json!(dir);
            scene.options["targets"] = if bag {
                json!([{"x":736,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            tap(&mut s, "A");
            s.advance(1350.);
            let r = s.report();
            near(r.end[0].0, 699.);
            if !bag || dir < 0 {
                assert!(r.contacts.is_empty() && r.objects.is_empty());
                continue;
            }
            check_times(r.contacts.iter().map(|o| o.0), &[360.]);
            check_times(r.objects.iter().map(|o| o.0), &[530.]);
            let mark = &s.world().objects()[0].track;
            assert_eq!(mark.pose.x, 736.);
            assert!(mark.stage.motion.ends_with("/monsterloopbottom_00.ani"));
            assert_eq!(mark.scale, if vp == 0 { 1. } else { 1.2 });
            let end = if vp == 0 { 9158. } else { 7158. };
            s.advance(end - 100. - s.world().time());
            let scale = s.world().objects()[0].track.scale;
            assert!((scale - 0.5).abs() < 0.08, "{scale}");
            s.advance(250.);
            let r = s.report();
            assert_eq!(r.contacts.len(), 1);
            near(r.removals[0].0, end);
            assert!(r.missing.is_empty() && s.world().objects().is_empty());
        }
    }
}
#[test]
fn s403_maxwell_rounds_fire_once_per_pair_until_depleted_or_expired() {
    for (shots, bonus) in [
        (
            (0..12)
                .map(|n| 1210. + 980. * f64::from(n))
                .collect::<Vec<_>>(),
            10,
        ),
        (vec![1380., 28200., 32300.], 2),
    ] {
        let mut s = session(403, 2, 1, true);
        tap(&mut s, "A");
        for at in &shots {
            s.advance(at - s.world().time());
            tap(&mut s, "X");
        }
        s.advance(1850.);
        let r = s.report();
        near(r.end[0].0, 488.);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 30582).count(),
            bonus,
            "{:?}",
            r.objects
        );
        check_times(
            r.effects
                .iter()
                .filter(|e| e.1.ends_with("maxwellcpbomb01_01.ani"))
                .map(|e| e.0),
            &shots[..bonus].iter().map(|t| t + 226.).collect::<Vec<_>>(),
        );
        assert_eq!(r.contacts.len(), shots.len() * 3 + bonus);
        assert!(r.missing.is_empty() && r.refused.is_empty() && !s.world().has("maxwellRounds"));
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
