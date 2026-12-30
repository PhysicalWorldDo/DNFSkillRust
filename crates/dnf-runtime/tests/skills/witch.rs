//! Witch regressions for the stationary practice bag and empty room.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;
fn session(id: u32, v: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(3, 4, id), v).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}
fn near(at: f64, want: f64) {
    assert!((at - want).abs() < 20., "{at} vs {want}");
}
fn check_times(actual: impl Iterator<Item = f64>, want: &[f64]) {
    let got: Vec<_> = actual.collect();
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (at, &expected) in got.into_iter().zip(want) {
        near(at, expected);
    }
}
#[test]
fn wt087_machines_spin_after_the_rider_recovers_then_explode_and_retire() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(87, v, dir, bag);
            if v != 2 {
                s.play_to(1200.);
                assert_eq!(s.world().active().unwrap().rate, 2.);
                assert_eq!(s.world().objects().len(), 2);
                assert!(s.world().objects().iter().all(|o| o.track.rate == 2.));
                s.play_to(1380.);
                let ice = &s
                    .world()
                    .objects()
                    .iter()
                    .find(|o| o.track.object == Some(26508))
                    .unwrap()
                    .track;
                assert_eq!(ice.stage.motion.contains("loopparticle"), !bag);
            }
            s.play_to(5400.);
            let r = s.report();
            assert!(
                r.refused.is_empty() && r.missing.is_empty(),
                "{:?} {:?}",
                r.refused,
                r.missing
            );
            let j = v as usize;
            near(r.end[0].0, [2950., 2104., 1163.][j]);
            let x = 613. + f64::from(dir) * [95., -93., 177.][j];
            assert!((r.actor[0] - x).abs() < 2., "{v} {} {x}", r.actor[0]);
            check_times(r.objects.iter().map(|o| o.0), &[40., 1032.]);
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [26507, 26508]
            );
            check_times(
                r.removals.iter().map(|o| o.0),
                &[
                    [
                        3889.,
                        3340.,
                        if !bag {
                            1412.
                        } else if r.contacts.len() == 8 {
                            1460.
                        } else {
                            1440.
                        },
                    ][j],
                    [5027., 4475., 2545.][j],
                ],
            );
            assert!(s.world().objects().is_empty());
            if !bag {
                assert!(r.contacts.is_empty());
                continue;
            }
            let hits = r.contacts.iter().map(|c| c.0);
            match v {
                0 => check_times(
                    hits,
                    &[
                        946., 1041., 1180., 1249., 1311., 1439., 1456., 1569., 1662., 1697., 1827.,
                        1868., 1956., 2073., 2087., 2216., 2280., 2344., 2473., 2485., 2602.,
                        2690., 2731., 2861., 2898., 2991., 3106., 3118., 3248., 3378., 3505.,
                        3637., 3905.,
                    ],
                ),
                1 => check_times(
                    hits,
                    &[
                        949., 1042., 1162., 1246., 1263., 1367., 1445., 1470., 1571., 1649., 1671.,
                        1774., 1850., 1874., 1974., 2049., 2074., 2177., 2249., 2278., 2378.,
                        2449., 2477., 2578., 2650., 2678., 2778., 2853., 2882., 2986., 3058.,
                        3087., 3355.,
                    ],
                ),
                _ => {
                    // First overlap has no attack resolution in VP2.
                    assert!((7..=8).contains(&r.contacts.len()), "{:?}", r.contacts);
                    check_times(hits.take(6), &[947., 1036., 1073., 1099., 1110., 1148.]);
                    near(r.contacts.last().unwrap().0, 1423.);
                }
            }
        }
    }
}
#[test]
fn wt087_jump_before_the_ice_or_during_the_spin() {
    for (v, at, exit, x, hits) in [
        (0, 825., 1718., 772., &[1098.][..]),
        (1, 825., 1716., 772., &[1097.][..]),
        (2, 825., 1718., 772., &[1100.][..]),
        (
            0,
            1440.,
            2417.,
            695.,
            &[951., 1039., 1182., 1246., 1312., 1442., 1712.][..],
        ),
    ] {
        let mut s = session(87, v, 1, true);
        s.play_to(at);
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.advance(123.);
        assert!(s.world().actor().pose.z > 190.);
        s.advance(2200.);
        let r = s.report();
        assert!(
            r.refused.is_empty() && r.missing.is_empty(),
            "{:?} {:?}",
            r.refused,
            r.missing
        );
        check_times(r.contacts.iter().map(|c| c.0), hits);
        assert_eq!(r.actor[0], x);
        near(r.end[0].0, exit);
        assert_eq!(r.objects.len(), if at < 1000. { 1 } else { 2 });
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn wt087_late_jump_does_not_cancel_the_vp1_dismount_or_the_vp2_blast() {
    for v in 1..=2 {
        let mut s = session(87, v, 1, true);
        s.play_to(1440.);
        let before = s.report().contacts.len();
        s.input("jump", true);
        s.input("jump", false);
        s.advance(3300.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(s.world().objects().is_empty());
        if v == 1 {
            assert_eq!(r.contacts.len(), 33);
            near(r.contacts.last().unwrap().0, 3355.);
            near(r.end[0].0, 2102.);
        } else {
            assert_eq!(r.contacts.len(), before);
            near(r.contacts.last().unwrap().0, 1423.);
            near(r.end[0].0, 1163.);
            assert!(r.motions.iter().any(|m| m.1.ends_with("/jump.ani")));
        }
    }
}

#[test]
fn wt087_both_passive_demos_wait_for_the_machine_to_finish() {
    for id in [86, 195] {
        let mut s = session(id, 0, 1, true);
        s.replay();
        let r = s.report();
        assert_eq!(r.begin[0].1, 87);
        near(r.end[0].0, 2950.);
        assert_eq!(r.contacts.len(), 33);
        near(r.contacts.last().unwrap().0, 3905.);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn wt087_expanding_explosion_reaches_each_edge_once() {
    let mut scene = Scenario::new(SkillKey::new(3, 4, 87), 0).unwrap();
    scene.options["targets"] = json!([
        {"id":"outer","x":1170,"y":255,"mode":"lock"},
        {"id":"outside","x":1300,"y":255,"mode":"lock"}
    ]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    check_times(r.contacts.iter().map(|o| o.0), &[4063.]);
    assert_eq!(r.contacts[0].1, "outer");
}
