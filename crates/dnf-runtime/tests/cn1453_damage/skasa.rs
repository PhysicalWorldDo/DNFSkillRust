use super::*;

fn dragon(id: u32, vp: u32, critical: bool) -> Scenario {
    let mut sc = scene(id, vp);
    sc.options["criticalChance"] = u32::from(critical).into();
    sc.options["targets"] = json!([{
        "body":"skasaTraining", "calibration":"cn7142", "id":"ice",
        "dx":100, "dir":1, "hp":11000
    }]);
    sc
}

fn visible(session: &Session, who: &str) -> Vec<(u32, i64)> {
    session
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                target,
                amount,
                damage_input,
                net,
                ..
            } if target == who => {
                assert!(damage_input.is_some());
                assert_eq!(*net, 0);
                Some((e.skill.id, *amount))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn ice_room_uses_linked_ownership_and_the_two_independently_truncated_lanes() {
    // ICE141x03 shows 9734 before 13310. The latter spends 300, its
    // own breakthrough and the linked 2x coefficient. No net HP on ∞.
    let mut s = start(dragon(305, 2, true));
    s.play_to(1800.);
    assert_eq!(visible(&s, "ice"), [(305, 9734), (300, 13310)]);
    let target = &s.world().targets()[0];
    assert_eq!(target.hp, 11000);
    assert_eq!(target.pose.dir, -1);
    assert_eq!(target.hurt(), [-499., -17., -50., 618., 55., 463.]);
    assert!(target.fixed && target.control_immune && !target.grabbable());
    assert_eq!(target.state, "idle");
    s.reset();
    assert_eq!(s.world().targets()[0].hp, 11000);
}

#[test]
fn combo_follow_ups_preserve_two_owners_and_independent_critical_rolls() {
    // K251, UI9 preset. Compare readable labels against each lane.
    // hS515 +752.4/+760.8 ms and hS100 +758.2/+766.6 ms each
    // show an orange 1092 followed by a yellow 1295.
    for (next, after, labels) in [
        (294, 100., vec![(294, true, 1092), (304, false, 1295)]),
        (294, 515., vec![(294, true, 1092), (304, false, 1295)]),
        (
            301,
            515.,
            vec![
                (301, true, 360),
                (301, true, 540),
                (301, true, 901),
                (304, true, 1944),
            ],
        ),
    ] {
        for critical in [false, true] {
            let mut s = start(dragon(304, 2, critical));
            s.play_to(after);
            assert!(s.press_skill(SkillKey::new(14, 5, next), 0));
            s.input("A", false);
            s.play_to(2200.);
            let actual = visible(&s, "ice");
            assert_eq!(actual.len(), 2 + labels.len(), "{actual:?}");
            for (i, &(id, orange, amount)) in labels.iter().enumerate() {
                assert_eq!(actual[i + 2].0, id);
                if orange == critical {
                    assert_eq!(actual[i + 2].1, amount);
                }
            }
        }
    }
    // K251 hG515 already has 1944 and 361 on screen at +849.2 ms.
    let mut s = start(dragon(304, 2, true));
    s.play_to(515.);
    assert!(s.press_skill(SkillKey::new(14, 5, 298), 0));
    s.input("A", false);
    s.play_to(2200.);
    assert_eq!(
        visible(&s, "ice")[2..],
        [(298, 361), (304, 1944), (298, 361), (298, 361), (298, 361)]
    );
}

#[test]
fn ice_visible_values_replay_both_colours_including_held_out_forms() {
    // Distinct readable labels. A missing or covered label is not a
    // measurement. The randomized live crit order is not asserted here.
    for (id, vp, crit, key, amount) in [
        (302, 0, true, "attack3", 1633),
        (302, 1, true, "attack3", 879), // ICE139x00 independent repeat
        // ICE167x00, x01 away from the wall. Equal-power labels are
        // attributable to the group, not each overlapped instance.
        (302, 2, true, "attack1", 250),
        (302, 2, false, "attack1", 166),
        (302, 2, true, "attack3", 334),
        (302, 2, false, "attack3", 223),
        (303, 0, false, "attack1", 259),
        (303, 1, true, "attack1", 974),
        (303, 2, true, "attack1", 389),  // ICE182x00
        (303, 2, true, "attack2", 2338), // ICE141x01
        (304, 0, true, "attack1", 777),  // ICE174x02
        (304, 0, true, "attack2", 1166),
        (304, 0, true, "attack3", 1944),
        (304, 1, false, "attack3", 1295),
        (304, 2, false, "attack2", 777), // ICE167x02
        (304, 2, true, "attack3", 1944), // ICE141x02
        (305, 1, false, "attack", 6489), // ICE139x01
        (305, 1, true, "attack", 9734),  // ICE182x02
        (308, 0, true, "finish", 2197),
        (308, 1, false, "finish", 1464),
        (308, 1, false, "attack", 219), // ICE182x01
        (308, 1, true, "attack", 329),
        (308, 1, true, "finish", 2197),
        (308, 2, true, "vpAttack1", 548),  // ICE141x04
        (308, 2, false, "vpAttack1", 366), // ICE167x03
        (309, 0, true, "attack2", 5528),
        (309, 1, true, "aggressive", 9215),  // ICE148x00
        (309, 1, false, "aggressive", 6143), // ICE148x03
        (309, 2, true, "attack2", 4607),     // ICE151x00
        (311, 0, true, "attack1", 3024),
        (311, 0, false, "attack3", 5041),
        (311, 1, true, "attack2", 4537), // ICE148x01
        (311, 1, true, "attack3", 10587),
        (311, 1, false, "attack2", 3024), // ICE174x00, x01
        (311, 1, false, "attack3", 7057), // ICE174x00
        (311, 2, true, "attack1", 3024),  // ICE151x01
        (312, 0, false, "attack1", 966),
        (312, 0, true, "attack2", 725),
        (312, 0, false, "attack3", 8217),
        (312, 1, false, "attack1", 966), // ICE148x02
        (312, 1, true, "attack2", 725),
        (312, 1, false, "attack3", 8217),
        (312, 2, true, "attack3", 14503), // ICE151x02 and x03
        (315, 0, true, "attack", 3285),
        (315, 0, false, "attack", 2189), // ICE181x00
        // The opening five writes are hidden on the client. Compare
        // the visible copy and finish without inferring a first label.
        (316, 0, false, "attack2", 12551),
        (316, 0, true, "attack2", 18828), // ICE181x01
        (316, 0, false, "attack3", 1039),
        (316, 0, true, "attack3", 1559),
    ] {
        let mut s = start(dragon(id, vp, crit));
        s.play_to(7500.);
        let rows: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    key: part,
                    amount,
                    net,
                    critical,
                    ..
                } if part == key => {
                    assert_eq!(*net, 0);
                    assert_eq!(*critical, crit);
                    Some(*amount)
                }
                _ => None,
            })
            .collect();
        assert!(
            !rows.is_empty() && rows.iter().all(|x| *x == amount),
            "{id}/{vp} {key} crit={crit} expected {amount}, got {rows:?}"
        );
    }
}

#[test]
fn beginner_hits_match_both_ice_runs_without_using_contact_counts_as_damage() {
    // ICE201x01..07 and ICE202x00..03,05..07. Index the writes in
    // appearance order. Resolve both colour lanes separately, since the
    // critical roll varies between takes. ICE201x06's two summaries
    // each count two contacts, but show only two labels in total.
    for (id, observed) in [
        (286, vec![vec![(false, 172), (true, 390)]; 2]),
        (287, vec![vec![(true, 12)], vec![(false, 7)]]),
        (
            290,
            vec![
                vec![(true, 247), (false, 165), (false, 165)],
                vec![(true, 247); 3],
            ],
        ),
        (
            292,
            vec![
                vec![(true, 17), (true, 27), (false, 29)],
                vec![(false, 11), (true, 27), (true, 44)],
            ],
        ),
        (293, vec![vec![(false, 558)], vec![(true, 838)]]),
        (294, vec![vec![(true, 1311)]; 2]),
        (
            295,
            vec![
                vec![(false, 176), (false, 265)],
                vec![(true, 265), (true, 397)],
            ],
        ),
    ] {
        for critical in [false, true] {
            let mut s = start(dragon(id, 0, critical));
            s.play_to(1800.);
            let labels = visible(&s, "ice");
            for take in &observed {
                assert_eq!(labels.len(), take.len(), "{id}: {labels:?}");
                for (i, &(orange, amount)) in take.iter().enumerate() {
                    if orange == critical {
                        assert_eq!(labels[i], (id, amount), "{id} hit {i}, orange {orange}");
                    }
                }
            }
        }
    }
}

#[test]
fn skasa_visible_amounts_separate_direct_hits_from_the_ardere_object() {
    // ICE222x00..05, ICE238x00..01 and ICE239x00 are independent of the
    // calibration takes. Check distinct readable labels on their own
    // colour lanes, including both colours for overlapping repetitions.
    // REDICE235x01 and REDICE236x00 are entered with 315 already active.
    for (id, released, count, observed) in [
        (297, false, 1, vec![("attack", 1463, 0)]),
        (298, false, 4, vec![("attack", 240, 361)]),
        (
            300,
            false,
            2,
            vec![("attack1", 442, 0), ("attack2", 0, 5989)],
        ),
        (300, true, 1, vec![("aggressive", 0, 6655)]),
        (
            301,
            false,
            3,
            vec![
                ("attack1", 0, 360),
                ("attack2", 0, 540),
                ("attack3", 600, 0),
            ],
        ),
        (
            307,
            false,
            7,
            vec![
                ("attack1", 0, 488),
                ("attack2", 0, 732),
                ("attack3", 651, 976),
                ("finish", 3255, 0),
            ],
        ),
        (
            313,
            false,
            24,
            vec![
                ("attack1", 135, 203),
                ("attack2", 453, 680),
                ("attack3", 636, 954),
                ("attack4", 726, 1090),
                ("attack5", 4544, 6817),
            ],
        ),
        (
            313,
            true,
            15,
            vec![
                ("AggressiveAttack1", 272, 0),
                ("AggressiveAttack2", 272, 408),
                ("AggressiveAttack3", 0, 954),
                ("AggressiveAttack4", 0, 1090),
                ("AggressiveAttack5", 0, 272),
                ("AggressiveAttack6", 4544, 0),
            ],
        ),
    ] {
        for crit in [false, true] {
            let mut sc = dragon(id, 0, crit);
            sc.inputs.clear();
            let mut s = start(sc);
            if released {
                assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
                s.input("A", false);
                s.advance(4100.);
                assert!(s.world().flag("infighterAggressive"));
                s.drain_events();
            }
            let owner = s.scene().key;
            assert!(s.press_skill(owner, 0));
            s.input("A", false);
            s.advance(5400.);
            let labels = visible(&s, "ice");
            assert_eq!(labels.len(), count, "{id} released={released} {labels:?}");
            let mut seen = Vec::new();
            for e in s.events() {
                let EventKind::Write {
                    key,
                    critical,
                    amount,
                    ..
                } = &e.kind
                else {
                    continue;
                };
                assert_eq!(owner, e.skill);
                assert_eq!(*critical, crit);
                let (_, yellow, orange) = observed.iter().find(|row| row.0 == key).unwrap();
                let expected = if crit { orange } else { yellow };
                // Zero marks an unread colour, never a zero-damage event.
                if *expected != 0 {
                    assert_eq!(amount, expected, "{id} {key} critical={crit}");
                }
                if id == 313 {
                    assert_eq!(
                        e.entity != 0,
                        matches!(key.as_str(), "attack1" | "AggressiveAttack2")
                    );
                }
                if seen.last() != Some(&key.as_str()) {
                    seen.push(key.as_str());
                }
            }
            assert_eq!(seen, observed.iter().map(|row| row.0).collect::<Vec<_>>());
        }
    }
}

#[test]
fn side_knuckle_follows_the_five_ki213_key_sequences_and_ice_labels() {
    use dnf_runtime::Input;

    // KI213, key-down/-up times relative to the first recorded key. Each
    // row is one uninterrupted cast. Recheck each label on its observed
    // colour lane instead of assuming a seed for the client's crit rolls.
    for ([first, release, again, last], observed) in [
        (
            [0., 40.4959, 115.0093, 179.4121],
            vec![(false, 176), (false, 265)],
        ),
        (
            [0., 43.2918, 208.0063, 274.625],
            vec![(false, 176), (true, 397), (false, 441)],
        ),
        (
            [0., 41.222, 224.0077, 288.8436],
            vec![(true, 265), (false, 265), (true, 663)],
        ),
        (
            [0., 42.4526, 260.0076, 319.6202],
            vec![(false, 176), (true, 397), (true, 663)],
        ),
        // hFwdLate starts with Right, then H after 8 ms.
        (
            [8.0036, 50.0106, 234.0075, 289.3649],
            vec![(true, 265), (true, 397), (true, 663)],
        ),
    ] {
        for critical in [false, true] {
            let mut sc = dragon(295, 0, critical);
            sc.inputs = vec![
                Input::new(first, "A", true),
                Input::new(release, "A", false),
                Input::new(again, "A", true),
                Input::new(last, "A", false),
            ];
            if first > 0. {
                sc.inputs.insert(0, Input::new(0., "right", true));
                sc.inputs.push(Input::new(378.0064, "right", false));
            }
            let mut s = start(sc);
            s.play_to(1200.);
            let labels = visible(&s, "ice");
            assert_eq!(s.report().begin.len(), 1);
            assert_eq!(labels.len(), observed.len(), "{again} ms: {labels:?}");
            for (i, &(orange, amount)) in observed.iter().enumerate() {
                if orange == critical {
                    assert_eq!(labels[i], (295, amount), "{again} ms, hit {i}");
                }
            }
        }
    }
}

#[test]
fn grab_blow_contact_only_pays_three_hits_when_the_victim_can_be_pulled() {
    // ICE201x00 and ICE202x04 each have a try-grab contact but no
    // floating label. GOB201x00 and GOB202x00 also have one initial
    // summary. Their three distinct labels each show 1 on infinite HP.
    let mut ice = start(dragon(291, 0, false));
    ice.play_to(1600.);
    assert_eq!(ice.report().contacts.len(), 1);
    assert!(visible(&ice, "ice").is_empty());
    let mut sc = scene(291, 0);
    sc.options["targets"] = json!([{"id":"grab","body":"mechanicalGoblin","dx":100}]);
    let mut s = start(sc);
    s.play_to(1600.);
    assert_eq!(visible(&s, "grab"), [(291, 1); 3]);
    let victim = &s.world().targets()[0];
    assert_eq!(victim.hp, victim.start_hp);
}

#[test]
fn basic_training_uses_the_same_target_lanes_with_k132_punch_inputs() {
    // K132-23016-four: eight physical X taps form six punches. The first
    // orange 3 is partly behind the next 5. Replay the two possible crit
    // outcomes separately and read only the corresponding live colour.
    let labels = [
        (true, 3),
        (true, 5),
        (true, 6),
        (false, 5),
        (false, 2),
        (true, 5),
    ];
    for critical in [false, true] {
        let mut s = start(dragon(304, 0, critical));
        let mut prev = 0.;
        for (at, up) in [
            (0., 65.3413),
            (157.3574, 234.763),
            (327.566, 405.4392),
            (498.3036, 574.8181),
            (670.2756, 747.9481),
            (839.991, 917.4393),
            (1011.6066, 1088.4087),
            (1181.3647, 1257.9121),
        ] {
            s.advance(at - prev);
            s.input("X", true);
            s.advance(up - at);
            s.input("X", false);
            prev = up;
        }
        s.advance(1000.);
        let hits = visible(&s, "ice");
        assert_eq!(hits.len(), labels.len());
        for ((owner, amount), (orange, observed)) in hits.into_iter().zip(labels) {
            assert_eq!(owner, 174);
            if orange == critical {
                assert_eq!(amount, observed);
            }
        }
    }
}

#[test]
fn brutal_combination_replays_the_three_independent_k152_strikes() {
    // Actual R-key intervals, measured from the first press. These labels
    // are held out from the fit, including both follow-up attacks.
    let mut s = start(dragon(311, 2, true));
    let k = s.scene().key;
    s.play_to(1281.2429);
    assert_eq!(visible(&s, "ice"), [(311, 3024)]);
    assert!(s.press_skill(k, 2));
    s.input("A", false);
    s.advance(2560.2039 - 1281.2429);
    assert_eq!(visible(&s, "ice"), [(311, 3024), (311, 4537)]);
    assert!(s.press_skill(k, 2));
    s.input("A", false);
    s.advance(1700.);
    assert_eq!(visible(&s, "ice"), [(311, 3024), (311, 4537), (311, 7561)]);
}

#[test]
fn calibration_is_per_target_and_obeys_passive_levels_and_breakthrough() {
    let mut sc = dragon(312, 0, false);
    sc.options["targets"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"reference","mode":"lock"}));
    let mut s = start(sc.clone());
    s.play_to(1800.);
    assert_eq!(visible(&s, "ice").last(), Some(&(312, 8217)));
    assert_eq!(visible(&s, "reference"), [(312, 1); 3]);
    for key in ["284", "296", "306", "310", "314"] {
        let mut changed = sc.clone();
        changed.options["passives"][key] = 0.into();
        let mut s = start(changed);
        s.play_to(1800.);
        let amount = visible(&s, "ice").last().unwrap().1;
        assert!((1..8217).contains(&amount), "{key}: {amount}");
    }
    sc.options["intension"] = 0.into();
    let mut bare = start(sc.clone());
    bare.play_to(1800.);
    let regular = visible(&bare, "ice").last().unwrap().1;
    assert!((regular as f64 * 1.55 - 8217.).abs() <= 3.);
    sc.options["prepared"] = false.into();
    let mut no_buff = start(sc);
    no_buff.play_to(1800.);
    assert!((visible(&no_buff, "ice").last().unwrap().1 as f64 * 1.4 - regular as f64).abs() <= 3.);
}

#[test]
fn calibration_cannot_silently_override_stats_or_a_different_target() {
    for fragment in [
        json!({"targets":[{"calibration":"cn7142"}]}),
        json!({"targets":[{"body":"skasaTraining","calibration":"bogus"}]}),
        json!({"targets":[{"body":"skasaTraining","calibration":"cn7142","defence":0.05}]}),
        json!({"stats":{"physical":321}}),
    ] {
        let mut sc = dragon(304, 0, false);
        sc.options
            .as_object_mut()
            .unwrap()
            .extend(fragment.as_object().unwrap().clone());
        assert!(Session::new(MEDIA.clone(), sc).is_err());
    }
    let mut sc = dragon(304, 0, false);
    sc.options["targets"][0]["calibration"] = serde_json::Value::Null;
    sc.options["stats"] = json!({"physical":321});
    let mut s = start(sc);
    s.play_to(1800.);
    assert_eq!(visible(&s, "ice"), [(304, 1); 3]);
    let mut sc = Scenario::new(SkillKey::new(1, 2, 123), 0).unwrap();
    sc.options["targets"] = dragon(304, 0, false).options["targets"].clone();
    assert!(Session::new(MEDIA.clone(), sc).is_err());
}
