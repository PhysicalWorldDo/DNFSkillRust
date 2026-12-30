use super::*;

#[test]
fn body_armor_follows_each_original_damage_type_even_inside_a_combo() {
    // The last three frames of Blow Shot 02 have no protection. The
    // third attack begins a second armored run, before its hitbox opens.
    for (id, frames, armored) in [(297, 4, 4), (298, 5, 0), (301, 22, 19)] {
        let mut s = start(id, false);
        let mut seen = std::collections::BTreeMap::new();
        for step in 1..=300 {
            s.play_to(f64::from(step) * 4.);
            let Some(t) = s.world().active() else { break };
            let active = match (id, t.index) {
                (297, _) | (301, 0 | 2) => true,
                (301, 1) => t.frame <= 2,
                _ => false,
            };
            assert_eq!(t.stage.armor, active, "{id}: {} #{}", t.index, t.frame);
            seen.insert((t.index, t.frame), t.stage.armor);
        }
        assert_eq!(seen.len(), frames, "{id}");
        assert_eq!(seen.values().filter(|v| **v).count(), armored, "{id}");
    }
}

#[test]
fn bag219_opens_on_the_actual_punch_and_releases_the_next_motion_after_hit_stop() {
    for (id, contacts, idle) in [
        (298, &[0., 124.70][..], 352.21),
        (297, &[96.24], 438.98),
        (301, &[75.53, 275.49, 631.53], 982.29),
    ] {
        let mut s = start(id, true);
        let x = s.world().actor().pose.x;
        s.play_to(1200.);
        // Removing the camera drift from the title in BAG219x01/x03 gives
        // less than two physical pixels of travel on either stationary cast.
        assert_eq!(s.world().actor().pose.x, x);
        check(s, id, contacts, idle);
    }
}

#[test]
fn blow_shot_dust_runs_at_the_feet_on_the_finish_marker_even_after_recovery() {
    // AIR220/AIR238, BAG219 and RED241. The smoke starts with the fist
    // flash but keeps the 60 ms IMG steps through hit stop and recovery.
    for (mut s, at) in [
        (start(301, false), 504.),
        (start(301, true), 631.53),
        (released(301, Some(100.)), 598.30),
    ] {
        let origin = s.world().time();
        let mut seen = [false; 11];
        let mut start = None;
        for ms in (4..=1360).step_by(4) {
            s.play_to(origin + ms as f64);
            let w = s.world();
            for e in w.effects() {
                let t = &e.track;
                if !t.motion.clock.path.ends_with("/atblowshotdust_00.ani") {
                    continue;
                }
                assert_eq!(t.rate, 1.);
                assert_eq!(e.depth, -1);
                let p = w.actor().pose;
                assert_eq!((t.pose.x, t.pose.y, t.pose.z), (p.x, p.y, p.z));
                assert_eq!(*start.get_or_insert(t.start), t.start);
                assert!((t.elapsed - 60. * t.frame as f64).abs() < 60.001);
                seen[t.frame as usize] = true;
            }
        }
        assert!(seen.iter().all(|&x| x), "{seen:?}");
        assert!((start.unwrap() - origin - at).abs() <= 10., "{start:?}");
        assert!(s.report().missing.is_empty());
    }
}

#[test]
fn fake_twist_keeps_front_dust_on_the_floor_and_back_dust_with_the_fist() {
    // The AIR220, BAG219 and RED241 frames separate Dust01 and Dust02 at
    // the feet from the Dust03 child of the effect behind the fist.
    for mut s in [
        start(298, false),
        start(298, true),
        released(298, Some(100.)),
    ] {
        let origin = s.world().time();
        s.play_to(origin + 170.);
        let w = s.world();
        let p = w.actor().pose;
        let mut starts = Vec::new();
        for (suffix, advance, z) in [
            ("atfaketwistfront_10.ani", 0., 0.),
            ("atfaketwistback_01.ani", 60., 80.),
            ("atfaketwistfront_04.ani", 60., 80.),
        ] {
            let mut matches = w
                .effects()
                .iter()
                .filter(|e| e.track.motion.clock.path.ends_with(suffix));
            let fx = &matches.next().unwrap().track;
            assert!(matches.next().is_none());
            assert_eq!(
                (fx.pose.x, fx.pose.y, fx.pose.z),
                (p.x + advance * f64::from(p.dir), p.y, z)
            );
            starts.push(fx.start);
        }
        assert_eq!(starts, [starts[0]; 3]);
        let dust = |s: &Session| {
            s.world().effects().iter().any(|e| {
                e.track
                    .motion
                    .clock
                    .path
                    .ends_with("atfaketwistfront_10.ani")
            })
        };
        s.play_to(origin + 480.);
        assert!(s.world().active().is_none());
        assert!(dust(&s));
        s.play_to(origin + 1040.);
        assert!(!dust(&s));
    }
}

#[test]
fn air220_no_false_steps_or_hit_stop_while_missing() {
    // The separated misses have no contacts. AIR220x00 (Divine Crush)
    // reported one even after the bag was removed, so it is not a miss.
    // AIR221x00 repeated the hammer away from the room decorations.
    for (id, idle) in [(297, 392.53), (298, 291.47), (301, 789.0)] {
        let mut s = start(id, false);
        let x = s.world().actor().pose.x;
        s.play_to(1200.);
        assert_eq!(s.world().actor().pose.x, x);
        check(s, id, &[], idle);
    }
}

#[test]
fn imperium_rage_checks_the_target_before_entering_or_spending_resources() {
    let key = SkillKey::new(14, 5, 307);
    for (targets, accepted) in [
        (json!([]), false),
        (json!([{"dx":100,"mode":"immune"}]), false),
        (json!([{"dx":550}]), true),
        (json!([{"dx":551}]), false),
        (json!([{"dx":550,"dy":1}]), false),
        (json!([{"dx":-400}]), true),
        (json!([{"dx":-200,"mode":"immune"},{"dx":200}]), true),
    ] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        scene.options["passives"] = json!({"314":0});
        scene.options["targets"] = targets.clone();
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        let mp = s.world().actor().mp;
        assert_eq!(
            dnf_skills::infighter_missing_target(s.world(), key),
            !accepted,
            "{targets}"
        );
        assert_eq!(s.press_skill(key, 0), accepted, "{targets}");
        if !accepted {
            assert_eq!(s.world().actor().mp, mp);
            assert_eq!(s.world().cooldown(307), 0.);
            assert!(s.world().active().is_none());
            assert_eq!(s.report().refused, [(0., "noTarget".into())]);
        }
    }
}

#[test]
fn rage_protection_follows_the_body_and_does_not_pass_to_the_cancel_target() {
    // The 7142 skill entry explicitly lists invulnerability and tracking.
    // BAG219x04 and RED231x01 keep the white edge through recovery.
    let mut s = start(307, true);
    let hp = s.world().actor().hp;
    for (index, at) in [20., 280., 420., 800., 980., 1280., 2100., 2700.]
        .into_iter()
        .enumerate()
    {
        s.play_to(at);
        let t = s.world().active().unwrap();
        assert_eq!(t.index, index.min(6));
        assert!(t.stage.invincible, "lost protection on stage {index}");
        s.input("damage", true);
        assert_eq!(s.world().actor().hp, hp);
    }
    s.play_to(2840.);
    assert!(s.world().active().is_none());
    assert!(!s.world().has("invincible"));
    assert_eq!(s.report().contacts.len(), 7);

    let mut s = released(307, Some(100.));
    let combo = SkillKey::new(14, 5, 292);
    s.advance(2030.);
    assert!(!s.press_skill(combo, 0));
    s.input("A", false);
    assert!(s.world().active().unwrap().stage.invincible);
    s.advance(420.);
    assert!(s.press_skill(combo, 0));
    let t = s.world().active().unwrap();
    assert_eq!(t.skill(), 292);
    assert!(!t.stage.invincible);
    assert!(!s.world().has("invincible"));
}

#[test]
fn rage_crisscrosses_a_single_target_and_ends_with_one_finish() {
    let mut s = start(307, true);
    let mut stages = Vec::new();
    for i in 1..=760 {
        s.play_to(i as f64 * 4.);
        let Some(t) = s.world().active() else { break };
        if t.index == stages.len() {
            stages.push((i * 4, t.index, t.pose.x, t.pose.dir));
        }
    }
    let r = s.report();
    assert_eq!(stages.len(), 7);
    for (slot, side, facing) in [(1, -50., 1), (3, 50., -1), (5, -50., 1), (6, -50., 1)] {
        let (_, _, x, dir) = stages[slot];
        assert_eq!((x - s.world().targets()[0].pose.x, dir), (side, facing));
    }
    // A single floating number at the end of BAG219 and ICE222 despite
    // two counter increments. The older sample left the action early.
    let receipts = [
        (
            [107.88, 570.86, 739.76, 1213.07, 1384.70, 1540.11, 2170.13],
            2767.31,
        ),
        (
            [115.76, 568.47, 745.96, 1217.36, 1386.06, 1541.69, 2166.10],
            2767.25,
        ),
    ];
    assert_eq!(r.contacts.len(), 7);
    assert_eq!(r.end.len(), 1);
    for (hits, idle) in receipts {
        for ((at, _), expected) in r.contacts.iter().zip(hits) {
            assert!((at - expected).abs() <= 10., "{at} / {expected}");
        }
        assert!((r.end[0].0 - idle).abs() <= 10.);
    }
}

fn released(id: u32, dx: Option<f64>) -> Session {
    let key = SkillKey::new(14, 5, id);
    let mut scene = Scenario::new(key, 0).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = dx.map_or_else(|| json!([]), |x| json!([{"dx":x,"mode":"lock"}]));
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    s.advance(36000.);
    assert!(s.world().flag("infighterAggressive"));
    assert!(s.press_skill(key, 0));
    s
}

#[test]
fn the_rage_crack_starts_at_the_feet_but_shares_the_finish_marker() {
    // BAG219x04 (right) and RED231x01 (left) place the crack at <1 unit
    // from the feet after applying the original floor ANI's own offset.
    for dir in [1, -1] {
        let key = SkillKey::new(14, 5, 307);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["x"] = 720.into();
        scene.options["targets"] = json!([{"mode":"lock","x":720 + 100 * dir}]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        s.play_to(2212.);
        let hit = s.report().contacts[6].0;
        let a = s.world().actor().pose;
        assert_eq!(a.dir, dir);
        for ms in [2212., 2600., 2940.] {
            s.play_to(ms);
            let mut floors = s.world().effects().iter().filter(|e| {
                e.track
                    .motion
                    .clock
                    .path
                    .ends_with("atimperiumrage04floor_00.ani")
            });
            let floor = floors.next().unwrap();
            assert!(floors.next().is_none());
            let t = &floor.track;
            assert_eq!(t.start, hit);
            assert_eq!(floor.depth, -1);
            assert_eq!(
                (t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
                (a.x, a.y, 0., dir)
            );
        }
        s.play_to(3500.);
        assert!(s.world().effects().iter().all(|e| {
            !e.track
                .motion
                .clock
                .path
                .ends_with("atimperiumrage04floor_00.ani")
        }));
    }
}

#[test]
fn released_rage_retains_the_original_seven_punches_and_finishing_pause() {
    let mut s = released(307, Some(100.));
    s.advance(3200.);
    let r = s.report();
    let origin = r.begin[0].0;
    // RED225B and RED231, both after an independent Accel Drive cast.
    assert_eq!(r.contacts.len(), 7);
    for (ref_hits, idle) in [
        (
            [103.93, 562.92, 734.78, 1196.05, 1368.54, 1521.31, 2146.41],
            2750.27,
        ),
        (
            [
                112.556, 564.24, 742.968, 1205.208, 1379.761, 1529.201, 2156.067,
            ],
            2759.064,
        ),
    ] {
        for ((t, _), expected) in r.contacts.iter().zip(ref_hits) {
            assert!((t - origin - expected).abs() <= 10., "{t} / {expected}");
        }
        assert!((r.end[0].0 - origin - idle).abs() <= 10.);
    }
}

#[test]
fn released_hammer_uses_the_larger_shockwave_without_spending_the_first_buffer() {
    for dist in [None, Some(100.), Some(350.)] {
        let mut s = released(297, dist);
        s.advance(750.);
        let r = s.report();
        let base = r.begin[0].0;
        assert_eq!(r.contacts.len(), usize::from(dist.is_some()));
        let tail = r.end[0].0 - base;
        if dist.is_some() {
            // REDBAG224x01 and RED231x00, compared to the same f2 shockwave.
            for (hit, idle) in [(93.50, 412.20), (81.20, 411.54)] {
                assert!((r.contacts[0].0 - base - hit).abs() <= 10.);
                assert!((tail - idle).abs() <= 10.);
            }
        } else {
            assert!((tail - 367.042).abs() <= 10.); // RED225x00
        }
        assert!(!s.world().flag("infighterTensionSpent"));
    }
}

#[test]
fn release_at_entry_adds_to_the_existing_fake_twist_and_blow_shot_rate() {
    // RED237 and RED241, each preceded by a fresh Accel Drive cast.
    // The first 301 state_exit (725.82 ms) arrives while the third fist
    // is still out. WGC shows the first idle pose at 944.602 / 943.678.
    for (id, expected, recovery) in [
        (298, &[0., 129.79][..], &[337.56][..]),
        (298, &[5.28, 129.32], &[340.17]),
        (301, &[71.03, 263.25, 606.95], &[944.602]),
        (301, &[64.868, 257.897, 598.304], &[937.122, 943.678]),
    ] {
        let mut s = released(id, Some(100.));
        s.advance(1200.);
        let r = s.report();
        let base = r.begin[0].0;
        assert_eq!(r.contacts.len(), expected.len());
        for ((at, _), native) in r.contacts.iter().zip(expected) {
            assert!(
                (at - base - native).abs() <= 10.,
                "{id}: {} / {native}",
                at - base
            );
        }
        assert_eq!(r.end.len(), 1);
        for native in recovery {
            assert!((r.end[0].0 - base - native).abs() <= 10.);
        }
    }
}
