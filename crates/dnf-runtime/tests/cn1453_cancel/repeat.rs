use super::{Arc, MEDIA, Scenario, Session, json, key};

#[test]
fn pending_hud_windows_coexist_and_keep_their_own_clocks_until_a_real_follow_up() {
    use dnf_skills::infighter_follow_up;
    // K162 Q then R, K163 R then Q. Neither opening overwrites the other.
    for (first, second) in [(308, 311), (311, 308)] {
        let mut s = super::start(first, 2, false, json!({}));
        let remaining = |s: &Session, id| infighter_follow_up(s.world(), id).unwrap().remaining_ms;
        let span = |id| if id == 311 { 8000. } else { 10000. };
        let delay = if first == 311 { 1316.54 } else { 1323.77 };
        assert_eq!(remaining(&s, first), span(first));
        assert!(infighter_follow_up(s.world(), second).is_none());
        s.advance(delay);
        assert!(super::press(&mut s, second, 2));
        assert_eq!(remaining(&s, second), span(second));
        s.advance(1100.);
        for id in [308, 311] {
            // advance() retains any partial step. Compare with the paid
            // frame, independently of that input sampling remainder.
            let elapsed = s.world().now() - s.world().last_cast_start(id).unwrap();
            let pause = if id == 311 { 60. } else { 0. };
            let actual = remaining(&s, id);
            let expected = span(id) - elapsed + pause;
            assert!(
                (actual - expected).abs() < 0.01,
                "{first}->{second} {id}: {actual} vs {expected}"
            );
        }
        assert!(super::press(&mut s, 308, 2));
        assert!(infighter_follow_up(s.world(), 308).is_none());
        assert!(infighter_follow_up(s.world(), 311).is_some());
        s.refresh_cooldowns();
        assert!(infighter_follow_up(s.world(), 311).is_none());
        s.advance(1600.);
        assert!(infighter_follow_up(s.world(), 308).is_none());
    }
}

fn empty(id: u32, variant: u32) -> Session {
    let mut scene = Scenario::new(key(id), variant).unwrap();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(s.press_skill(key(id), variant));
    s
}

fn end(mut s: Session) -> f64 {
    let start = s.world().active().unwrap().start;
    while s.world().active().is_some() {
        assert!(s.world().now() - start < 2800.);
        s.advance(4.);
    }
    assert!(s.report().hits.is_empty());
    s.world().now() - start
}

#[test]
fn tension_adds_attack_speed_to_the_ordinary_hurricane_animation_rate() {
    // K39/CN: from the first visible frame to the first idle pose after
    // one G, plus two independent released takes (short and held).
    let regular = end(empty(302, 0));
    assert!((regular - 1804.14).abs() <= 10., "{regular}");
    for held in [true, false] {
        let mut scene = Scenario::new(key(302), 0).unwrap();
        scene.options["targets"] = json!([]);
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        assert!(super::press(&mut s, 315, 0));
        s.advance(2400.);
        assert!(s.world().flag("infighterAggressive"));
        assert!(s.press_skill(key(302), 0));
        if !held {
            s.advance(57.6);
            s.input("A", false);
        }
        let span = end(s);
        let measured = if held { 1699.98 } else { 1699.97 };
        assert!((span - measured).abs() <= 10., "{span}");
    }
}

fn replay(released: bool, variant: u32, skill: u32, key_x: bool, presses: &[f64]) -> f64 {
    let mut scene = Scenario::new(key(skill), variant).unwrap();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    if released {
        assert!(super::press(&mut s, 315, 0));
        s.advance(2400.);
        assert!(s.world().flag("infighterAggressive"));
    }
    assert!(super::press(&mut s, skill, variant));
    let start = s.world().now();
    let mp = s.world().actor().mp;
    for &offset in presses {
        s.advance(start + offset - s.world().now());
        if key_x {
            s.input("X", true);
            s.input("X", false);
        } else {
            super::press(&mut s, skill, variant);
        }
    }
    assert_eq!(s.world().actor().mp, mp);
    let elapsed_stages = s.world().active().unwrap().start - start;
    elapsed_stages + end(s)
}

#[test]
fn hurricane_presses_must_reach_the_loop_and_only_speed_up_remaining_punches() {
    // K47-Gpress2/3/4, K40/K41 multiG and K48/K50-Glate*.
    // K52 repeated the probes between the original sampled loop frames.
    let groups: &[(bool, &[f64], f64)] = &[
        (false, &[134.42], 1804.14),
        (false, &[132.61, 257.34], 1399.98),
        (true, &[128.13, 254.28, 379.76], 1304.11),
        (
            false,
            &[
                119.01, 227.97, 348.65, 455.83, 564.04, 687.41, 795.23, 903.87, 1026.75, 1134.07,
            ],
            1391.64,
        ),
        (
            true,
            &[
                120.79, 228.67, 336.56, 445.4, 567.12, 675.88, 784.46, 906.84, 1015.61, 1125.19,
            ],
            1295.80,
        ),
        (true, &[306.57], 1329.14),
        (true, &[467.59], 1387.48),
        (true, &[500.84], 1408.32),
        (true, &[545.29], 1504.14),
        (true, &[617.90], 1529.15),
        (true, &[662.51], 1549.97),
        (true, &[710.47], 1620.83),
        (true, &[732.56], 1624.98),
        (true, &[802.70], 1625.00),
        (true, &[867.05], 1645.82),
        (true, &[1073.74], 1670.81),
    ];
    let mut diffs = vec![];
    for &(released, presses, measured) in groups {
        let actual = replay(released, 0, 302, false, presses);
        if (actual - measured).abs() > 10. {
            diffs.push((released, presses[presses.len() - 1], actual, measured));
        }
        assert_eq!(actual, replay(released, 0, 302, true, presses));
    }
    assert!(diffs.is_empty(), "{diffs:?}");
}

#[test]
fn hurricane_vp2_removes_acceleration_while_vp1_keeps_the_loop() {
    for key_x in [true, false] {
        let quick = replay(false, 1, 302, key_x, &[288.]);
        assert!(quick < end(empty(302, 1)));
        let vp2 = replay(false, 2, 302, key_x, &[128., 288., 388.]);
        assert_eq!(vp2, end(empty(302, 2)));
    }
}

fn storm_finish(released: bool, variant: u32, key_x: bool, presses: &[f64]) -> f64 {
    let mut scene = Scenario::new(key(308), variant).unwrap();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    if released {
        assert!(super::press(&mut s, 315, 0));
        s.advance(2400.);
        assert!(s.world().flag("infighterAggressive"));
    }
    assert!(super::press(&mut s, 308, variant));
    let start = s.world().now();
    let mp = s.world().actor().mp;
    for &at in presses {
        s.advance(start + at - s.world().now());
        if key_x {
            s.input("X", true);
            s.input("X", false);
        } else {
            super::press(&mut s, 308, variant);
        }
    }
    s.advance(1440.);
    assert_eq!(s.world().actor().mp, mp);
    assert!(s.report().hits.is_empty());
    let mut effects = s.events().iter().filter_map(|e| match &e.kind {
        dnf_sim::world::EventKind::FxCreate { path }
            if path.ends_with("atstormfistfinisheffectfront_05.ani") =>
        {
            Some(e.time - start)
        }
        _ => None,
    });
    let first = effects.next().expect("storm fist finisher");
    assert!(effects.next().is_none());
    first
}

#[test]
fn storm_fist_uses_the_first_follow_up_in_the_barrage_and_keeps_its_finisher() {
    // K13/14/16/39/40/41: single, held and rapid Q. K47/48:
    // compare the first strike of the finish effect to its body onset.
    let cases: &[(bool, &[f64], f64)] = &[
        (false, &[], 962.50),
        (false, &[], 966.66),
        (false, &[], 958.32),
        (
            false,
            &[
                113.32, 221.18, 329.02, 437.91, 547.01, 654.93, 763.15, 872.49, 979.08, 1087.02,
            ],
            837.48,
        ),
        (
            false,
            &[
                114.35, 221.30, 330.24, 438.98, 547.97, 659.17, 786.83, 905.41, 1013.78, 1121.75,
            ],
            837.49,
        ),
        (false, &[136.22], 849.99),
        (true, &[], 929.16),
        (true, &[], 924.99),
        (true, &[], 929.13),
        (true, &[141.14, 264.67], 799.99),
        (true, &[320.54], 858.33),
        // K54-Qlate450, independent of the K47/48 samples above.
        (true, &[455.86], 895.81),
        (true, &[611.93], 904.16),
        (true, &[867.05], 920.82),
    ];
    let mut diffs = vec![];
    for &(released, buttons, measured) in cases {
        let observed = storm_finish(released, 0, false, buttons);
        if (observed - measured).abs() > 10. {
            diffs.push((released, buttons.first(), observed, measured));
        }
        if !buttons.is_empty() {
            assert_eq!(observed, storm_finish(released, 0, true, buttons));
        }
    }
    assert!(diffs.is_empty(), "{diffs:?}");
    let normal = storm_finish(false, 1, false, &[]);
    let fast = storm_finish(false, 1, false, &[136.22]);
    assert!(fast < normal);
    assert_eq!(
        fast,
        storm_finish(false, 1, true, &[136.22, 247., 351., 532.])
    );
}

#[test]
fn brutal_combination_counts_active_punch_time_and_reopens_on_the_second_press() {
    // K153B / K155 recorded the indicator on a single bag. The first
    // punch freezes the countdown on contact. K154 accepted, K155 refused.
    for (delay, allowed) in [(7835.3655, true), (8258.8296, false)] {
        let mut s = super::start(311, 2, false, json!({}));
        let paid = s.world().actor().mp;
        let cooldown = s.world().ready_at(311);
        s.advance(1000.);
        let until = s.world().buffs()["brutalCombinationSecond"].until;
        for observed in [8098.2274 - 31.6822, 8099.0818 - 36.701] {
            assert!((until - observed).abs() <= 10., "{until} vs {observed}");
        }
        s.advance(delay - 1000.);
        assert_eq!(super::press(&mut s, 311, 2), allowed);
        assert_eq!(s.world().actor().mp, paid);
        assert_eq!(s.world().ready_at(311), cooldown);
        assert!(!s.world().has("brutalCombinationSecond"));
    }

    // K156. Each successful segment opens its own interval. A late
    // second press can put the third strike well beyond the first window.
    let mut s = super::start(311, 2, false, json!({}));
    let paid = s.world().actor().mp;
    s.advance(7336.9577);
    assert!(super::press(&mut s, 311, 2));
    let second = s.world().now();
    s.advance(13912.8233 - 7336.9577);
    let expiry = s.world().buffs()["brutalCombinationFinish"].until;
    assert_eq!(expiry - second, 8000.);
    assert!(super::press(&mut s, 311, 2));
    assert_eq!(s.world().actor().mp, paid);
    assert!(!s.world().has("brutalCombinationFinish"));
    assert!(!s.world().has("brutalCombinationSecond"));
}

#[test]
fn storm_follow_up_expires_from_the_first_punch_even_if_recovery_was_later() {
    // K143 / K144: empty 7142. K145 accepted input at 9870.7867 ms.
    // K144 rejected 10292.3482 ms with 16.7 s of the 27 s cooldown left.
    for (at, accepted) in [(9870.7867, true), (10292.3482, false)] {
        let mut s = empty(308, 2);
        s.input("A", false);
        s.advance(1050.);
        let expiry = s.world().buffs()["stormFistSecond"].until;
        assert!((expiry - (10035.2117 - 35.3584)).abs() <= 10.);
        assert!((expiry - (10039.2046 - 47.6921)).abs() <= 10.);
        s.advance(at - 1050.);
        let paid = s.world().actor().mp;
        let ready = s.world().ready_at(308);
        assert_eq!(ready, Some(27000.));
        assert_eq!(s.world().has("stormFistSecond"), accepted);
        assert_eq!(super::press(&mut s, 308, 2), accepted);
        assert!(!s.world().has("stormFistSecond"));
        assert_eq!(s.world().actor().mp, paid);
        assert_eq!(s.world().ready_at(308), ready);
        if accepted {
            assert_eq!(s.world().active().unwrap().stage.name, "stormFistSecond");
        } else {
            assert!(s.world().active().is_none());
            assert!((s.world().cooldown(308) - 16700.).abs() <= 10.);
        }
    }
}

#[test]
fn holding_q_is_one_press_and_the_split_vp_queues_without_accelerating() {
    let held = end(empty(308, 0));
    assert_eq!(held, replay(false, 0, 308, false, &[]));
    let first = end(empty(308, 2));
    for queue in [false, true] {
        let mut s = empty(308, 2);
        let paid = s.world().actor().mp;
        s.input("A", false);
        s.advance(140.);
        if queue {
            assert!(super::press(&mut s, 308, 2));
        } else {
            s.input("X", true);
            s.input("X", false);
        }
        s.advance(first - 144.);
        let track = s.world().active().unwrap();
        assert_eq!(track.start, 0.);
        s.advance(4.);
        if queue {
            assert_eq!(s.world().active().unwrap().start, first);
            assert!(!s.world().has("stormFistSecond"));
        } else {
            assert!(s.world().active().is_none());
            assert!(s.world().has("stormFistSecond"));
        }
        assert_eq!(s.world().actor().mp, paid);
    }
}
