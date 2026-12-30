use super::*;

fn one_two(distances: &[f64], dir: i32) -> Session {
    let mut case = scene(286, 0);
    case.options["dir"] = dir.into();
    case.options["targets"] = json!(
        distances
            .iter()
            .enumerate()
            .map(|(i, d)| json!({"id":i.to_string(),"dx":d,"mode":"lock"}))
            .collect::<Vec<_>>()
    );
    case.until = 1250.;
    play(case)
}

#[test]
fn one_two_waves_require_their_own_punch_and_follow_the_source_clock() {
    for dir in [1, -1] {
        let air = one_two(&[], dir);
        // AIR192, FAR194 and FAR195 show only Line.img, no separate rings.
        for (miss, at) in [
            (air, 419.9354),
            (one_two(&[227.], dir), 425.381),
            (one_two(&[253.], dir), 415.3708),
        ] {
            assert!(strikes(&miss).is_empty());
            assert!(miss.report().objects.is_empty());
            let end = miss.report().end[0].0;
            assert!((end - at).abs() <= 10., "{dir} {end} expected {at}");
        }
        for (d, expected) in [
            (100., [53.3897, 225.0807, 505.5471]),
            (209., [49.348, 224.117, 503.608]),
        ] {
            let s = one_two(&[d], dir);
            let report = s.report();
            let hits = strikes(&s);
            assert_eq!(hits.len(), 2, "{dir} {d} {hits:?}");
            assert_eq!((hits[0].1, hits[1].1), (0, 0));
            for (observed, source) in [hits[0].0, hits[1].0, report.end[0].0]
                .into_iter()
                .zip(expected)
            {
                assert!(
                    (observed - source).abs() <= 10.,
                    "{dir} {d} {observed} expected {source}; {hits:?}"
                );
            }
            assert_eq!(
                report
                    .objects
                    .iter()
                    .map(|entry| entry.1)
                    .collect::<Vec<_>>(),
                [109128448, 109128447]
            );
            for (j, oid) in [109128448, 109128447].into_iter().enumerate() {
                let birth = s
                    .events()
                    .iter()
                    .find(|e| matches!(e.kind,EventKind::Register{object,..}if object==oid))
                    .unwrap();
                let death = s
                    .events()
                    .iter()
                    .find(|e| matches!(e.kind,EventKind::Remove{object}if object==oid))
                    .unwrap();
                assert!(birth.time > hits[j].0);
                assert_eq!(birth.entity, death.entity);
                assert!((death.time - birth.time - 300.).abs() <= 10.);
            }
        }
        // At this separation only the longer second body box connects.
        let late = one_two(&[219.], dir);
        assert_eq!(
            strikes(&late).iter().map(|hit| hit.2).collect::<Vec<_>>(),
            ["attack2"]
        );
        assert_eq!(
            late.report()
                .objects
                .iter()
                .map(|entry| entry.1)
                .collect::<Vec<_>>(),
            [109128447]
        );
    }
}

#[test]
fn one_two_reaches_a_second_target_with_the_wave_without_charging_each_hit_twice() {
    let s = one_two(&[100., 240., 266.], 1);
    let mut rows = vec![];
    for e in s.events() {
        if let EventKind::Write {
            target,
            key,
            damage_input,
            ..
        } = &e.kind
        {
            assert!(damage_input.is_some());
            rows.push((target.as_str(), key.as_str(), e.entity != 0));
        }
    }
    assert_eq!(
        rows,
        [
            ("0", "attack1", false),
            ("1", "attack1", true),
            ("0", "attack2", false),
            ("1", "attack2", true)
        ]
    );
}

#[test]
fn actor_attack_slots_use_their_own_parts_and_do_not_damage_on_miss() {
    for (id, expected) in [
        (286, vec![("attack1", 2132), ("attack2", 3199)]),
        (287, vec![("attack", 282)]),
        (288, vec![]),
        (290, vec![("attack", 2059); 3]),
        (
            292,
            vec![("attack1", 1005), ("attack2", 1508), ("attack3", 2514)],
        ),
        (293, vec![("attack", 7666)]),
        (294, vec![("attack", 12628)]),
        (295, vec![("attack1", 2553), ("attack2", 3829)]),
        (297, vec![("attack", 21909)]),
        (298, vec![("attack", 3614); 4]),
        (299, vec![]),
        (300, vec![("attack1", 4388), ("attack2", 39494)]),
        (
            301,
            vec![("attack1", 3806), ("attack2", 5709), ("attack3", 9516)],
        ),
        // 307 has 1 + 2 + 3 repeated punches and one finish, even when
        // the action counter reports several overlaps on the final blow.
        (
            307,
            vec![
                ("attack1", 6751),
                ("attack2", 10127),
                ("attack2", 10127),
                ("attack3", 13503),
                ("attack3", 13503),
                ("attack3", 13503),
                ("finish", 67519),
            ],
        ),
    ] {
        let mut case = controlled(id, 0);
        case.options["intension"] = 0.into();
        case.options["targets"][0]["mode"] = "bag".into();
        case.options["targets"][0]["hp"] = 1000000.into();
        let s = play(case.clone());
        let hits = strikes(&s);
        assert_eq!(
            hits.iter().map(|hit| (hit.2, hit.3)).collect::<Vec<_>>(),
            expected,
            "{id}: {hits:?}"
        );
        let charged: i64 = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write { net, amount, .. } => {
                    assert!(*net > 0);
                    assert_eq!(net, amount);
                    Some(*net)
                }
                _ => None,
            })
            .sum();
        let victim = &s.world().targets()[0];
        assert_eq!(victim.start_hp - victim.hp, charged, "{id}");
        case.options["targets"][0]["x"] = 1470.into();
        case.options["targets"][0]["y"] = 340.into();
        if id == 307 {
            // AIR220x05: the 550-unit lock-on is required before the
            // 880-unit finish. A distant secondary target can still be hit.
            for x in [0, 1470] {
                let mut isolated = case.clone();
                // Both extremes are clamped by the practice-room walls.
                // Centre the caster between them before testing either edge.
                isolated.options["x"] = 784.into();
                isolated.options["targets"][0]["x"] = x.into();
                let mut miss = start(isolated);
                miss.play_to(3500.);
                assert_eq!(miss.report().refused, [(0., "noTarget".into())]);
                assert!(strikes(&miss).is_empty());
            }
            let mut far = case.options["targets"][0].clone();
            far["id"] = "far".into();
            case.options["targets"] = json!([
                {"id":"near", "x":713, "y":255, "mode":"lock"},
                far
            ]);
            let s = play(case);
            let hit: Vec<_> = s
                .events()
                .iter()
                .filter_map(|event| match &event.kind {
                    EventKind::Write {
                        target,
                        key,
                        damage_input: Some(input),
                        ..
                    } if target == "far" => Some((key.as_str(), input.attack + 100)),
                    _ => None,
                })
                .collect();
            assert_eq!(hit, [("finish", 67519)]);
            continue;
        }
        let miss = play(case);
        assert!(strikes(&miss).is_empty(), "{id} missed");
    }
}

#[test]
fn screw_straight_waits_for_hit_stop_before_its_two_fifty_ms_follow_ups() {
    let mut case = controlled(290, 0);
    let mut first = case.options["targets"][0].clone();
    first["mode"] = "bag".into();
    let mut dead = first.clone();
    dead["hp"] = 1.into();
    case.options["targets"] = json!([first, dead]);
    let s = play(case);
    assert_eq!(s.report().contacts.len(), 2);
    let hits = strikes(&s);
    assert_eq!(hits.len(), 4);
    assert_eq!(hits[0].0, hits[1].0);
    // ICE201x03 and ICE202x01 showed the first two digits 79.15 and
    // 83.32 ms apart, then another 50.01 and 50.00 ms. Compare intervals
    // only. The first visible frame does not timestamp the HP write.
    for (first, second) in [(79.15, 50.01), (83.32, 50.)] {
        assert!((hits[2].0 - hits[0].0 - first).abs() <= 10., "{hits:?}");
        assert!((hits[3].0 - hits[2].0 - second).abs() <= 10., "{hits:?}");
    }
    assert_eq!(s.world().targets()[1].hp, 0);
}

#[test]
fn fake_twist_starts_its_four_payments_at_the_straight_and_pauses_only_once() {
    // ICE222x01: the feint is a separate contact at time zero. The
    // straight at 130.67 ms leads the labels at 149.49, 228.65 and
    // 282.81 ms. Overlap obscures the fourth onset. ICE238x00 shows
    // all four onsets at 152.15, 239.64, 285.45 and 335.47 ms.
    let s = play(scene(298, 0));
    let hits = strikes(&s);
    assert_eq!(s.report().contacts.len(), 2);
    assert_eq!(hits.len(), 4);
    assert!((hits[0].0 - 130.67).abs() <= 10., "{hits:?}");
    for intervals in [&[79.16, 54.16][..], &[87.49, 45.81, 50.02]] {
        for (pair, elapsed) in hits.windows(2).zip(intervals) {
            assert!((pair[1].0 - pair[0].0 - elapsed).abs() <= 10., "{hits:?}");
        }
    }
}

#[test]
fn basic_training_applies_to_holy_combo_but_never_to_the_tooltip() {
    for (rank, factor) in [(0, 1000.), (1, 1500.), (2, 1587.)] {
        let mut case = controlled(292, 0);
        case.options["passives"]["174"] = rank.into();
        let s = play(case);
        assert_eq!(
            s.infighter_panel_attack(SkillKey::new(14, 5, 292), 0, "attack1"),
            Some((670, 1))
        );
        assert_eq!(
            strikes(&s).iter().map(|hit| hit.3).collect::<Vec<_>>(),
            [0.2_f32, 0.3, 0.5].map(|weight| (3352. * weight * factor / 1000.) as i64)
        );
    }
}

#[test]
fn side_knuckle_requires_the_follow_up_input_for_its_third_weight() {
    let mut case = controlled(295, 0);
    case.inputs.push(dnf_runtime::Input::new(220., "A", true));
    case.inputs.push(dnf_runtime::Input::new(241., "A", false));
    let s = play(case);
    let hits = strikes(&s);
    assert_eq!(hits.len(), 3);
    assert_eq!((hits[2].2, hits[2].3), ("attack3", 6383));
}

#[test]
fn grab_blow_pays_for_the_pull_and_two_strikes_only_after_a_successful_grab() {
    let mut case = controlled(291, 0);
    case.options["targets"][0]["mode"] = "mobile".into();
    case.until = 1600.;
    let s = play(case.clone());
    let hits = strikes(&s);
    assert_eq!(
        hits.iter().map(|hit| (hit.2, hit.3)).collect::<Vec<_>>(),
        [("attack1", 1872), ("attack2", 2809), ("attack3", 4682)]
    );
    assert!(hits.windows(2).all(|p| p[0].0 < p[1].0));
    assert_eq!(s.report().contacts.len(), 3);
    let hp = &s.world().targets()[0];
    assert!(hp.hp < hp.start_hp);
    for mode in ["immune", "ungrabbable", "lock"] {
        case.options["targets"][0]["mode"] = mode.into();
        let failed = play(case.clone());
        assert!(strikes(&failed).is_empty(), "{mode}");
    }
}
