//! A paired scenario must make the same skill requests as the practice bar.
use dnf_catalog::SkillKey;
use dnf_runtime::{Input, Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn paired(id: u32, vp: u32, delay: f64) -> Scenario {
    let mut sc = Scenario::new(SkillKey::new(14, 5, id), vp).unwrap();
    sc.inputs = vec![
        Input::new(0., "lead", true),
        Input::new(39., "lead", false),
        Input::new(delay, "follow", true),
        Input::new(delay + 39., "follow", false),
    ];
    sc.until += delay;
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(Arc::clone(&MEDIA), sc).unwrap()
}

fn begins(s: &Session) -> Vec<(u32, u32, u32)> {
    s.events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Begin { level, variant, .. } => Some((e.skill.id, variant, level)),
            _ => None,
        })
        .collect()
}

#[test]
fn violent_crush_vp1_uses_the_release_clock_only_if_already_charged() {
    // C90, MISS56, PRE99 and PRE98. Precharged 7142 controls use the
    // unmodified W preset. Empty counters must never become HP writes.
    let key = SkillKey::new(14, 5, 309);
    for (precharged, bag, contact, idle) in [
        (false, true, 439.104, 884.528),
        (false, false, 0., 879.02),
        (true, true, 415.799, 858.526),
        (true, false, 0., 855.456),
    ] {
        let mut scene = Scenario::new(key, 1).unwrap();
        scene.inputs.clear();
        if !bag {
            scene.options["targets"] = json!([]);
        }
        let mut s = start(scene);
        if precharged {
            s.advance(36000.);
        }
        assert_eq!(s.world().flag("infighterAggressive"), precharged);
        assert!(s.press_skill(key, 1));
        s.advance(1100.);
        let r = s.report();
        let base = r.begin[0].0;
        let end = r.end[0].0 - base;
        assert!(
            (end - idle).abs() <= 10.,
            "released={precharged} bag={bag} idle={end}"
        );
        assert_eq!(r.contacts.len(), usize::from(bag));
        if bag {
            let hit = r.contacts[0].0 - base;
            assert!(
                (hit - contact).abs() <= 10.,
                "released={precharged} contact={hit}"
            );
        } else {
            assert!(r.hits.is_empty());
        }
        assert!(s.world().flag("infighterAggressive"));
        assert!(!s.world().flag("infighterTensionSpent"));
    }
}

#[test]
fn recorded_pairs_follow_the_real_preset_in_a_single_world() {
    // Native queued-to-queued intervals. C26's VP restoration was absent
    // so it is not part of this set of independent timing references.
    for (id, vp, delay) in [
        (305, 0, 22819.3037),
        (305, 1, 8132.8351),
        (305, 2, 8490.8058),
        (309, 0, 5153.0213),
        (311, 0, 5058.1314),
        (311, 1, 5194.6959),
        (311, 2, 5137.9770),
        (312, 0, 7153.8773),
        (312, 1, 21873.2693),
        (312, 2, 15587.2365),
    ] {
        let sc = paired(id, vp, delay);
        let mut s = start(sc.clone());
        let expected = vec![
            (315, 0, s.world().actor().passives[&315]),
            (id, vp, s.world().actor().passives[&id]),
        ];
        s.play_to(delay - 1.);
        assert_eq!(begins(&s), &expected[..1]);
        assert!(s.world().flag("infighterAggressive"), "{id}/{vp}");
        assert!(s.world().cooldown(315) > 0.);
        let mp = s.world().actor().mp;
        s.play_to(delay + 40.);
        assert_eq!(begins(&s), expected);
        let t = s.world().active().unwrap();
        assert_eq!((t.skill(), t.variant()), (id, vp));
        assert_ne!(t.value("infighterAggressiveCast"), 0.);
        assert!(s.world().actor().mp < mp);
        s.play_to(sc.until);
        assert!(s.report().refused.is_empty());
        assert!(s.report().missing.is_empty());
        assert!(s.world().active().is_none(), "{id}/{vp}");
        s.reset();
        assert!(!s.world().flag("infighterAggressive"));
        assert_eq!(s.world().cooldown(315), 0.);
    }
}

#[test]
fn recorded_non_vp_followers_use_real_tension_and_their_own_motion() {
    // RED225, RED237, REDAIR223 and RED225B. These are times between
    // accepted requests, not additional delays applied to either motion.
    for (id, delay, empty) in [
        (297, 9004.2258, true),
        (298, 9048.6213, false),
        (300, 8413.2743, true),
        (301, 8916.2534, false),
        (307, 8969.9881, false),
        (313, 8488.8155, true),
    ] {
        let mut sc = paired(id, 0, delay);
        if empty {
            sc.options["targets"] = json!([]);
        }
        let mut s = start(sc.clone());
        s.play_to(delay - 1.);
        assert_eq!(begins(&s).len(), 1, "{id}");
        assert!(s.world().flag("infighterAggressive"));
        assert!(s.world().cooldown(315) > 0.);
        s.play_to(delay + 40.);
        let t = s.world().active().unwrap();
        assert_eq!((t.skill(), t.variant()), (id, 0));
        assert_eq!(t.value("infighterAggressiveCast"), 1.);
        if id == 313 {
            assert_eq!(t.marker(0, "skill cutscene"), Some([2.].as_slice()));
        }
        if id == 297 {
            assert!(!s.world().flag("infighterTensionSpent"));
        }
        s.play_to(sc.until);
        assert_eq!(begins(&s).len(), 2);
        assert!(s.report().refused.is_empty());
        assert!(s.report().missing.is_empty());
        assert!(s.world().active().is_none(), "{id}");
        if empty {
            assert!(s.report().hits.is_empty());
        }
    }
}

#[test]
fn release_is_neither_forced_by_the_scenario_nor_inherited_by_other_actions() {
    let mut disabled = paired(305, 2, 3000.);
    disabled.options["passives"] = json!({"315":0});
    let mut s = start(disabled);
    s.play_to(3600.);
    assert_eq!(s.report().refused, [(0., "level".into())]);
    assert_eq!(begins(&s), [(305, 2, 36)]);
    assert!(!s.world().flag("infighterAggressive"));
    assert_eq!(s.report().objects[0].1, 109128437);

    let mut early = start(paired(305, 2, 80.));
    early.play_to(300.);
    assert_eq!(begins(&early).len(), 1);
    assert_eq!(early.world().active().unwrap().skill(), 315);
    assert_eq!(early.world().cooldown(305), 0.);

    let mut unrelated = start(paired(299, 0, 3100.));
    unrelated.play_to(3200.);
    assert!(begins(&unrelated).is_empty());
    assert_eq!(unrelated.world().cooldown(315), 0.);

    let mut ordinary = start(Scenario::new(SkillKey::new(14, 5, 305), 2).unwrap());
    ordinary.play_to(600.);
    assert_eq!(begins(&ordinary), [(305, 2, 36)]);
    assert!(!ordinary.world().flag("infighterAggressive"));
}

#[test]
fn a_preceding_accel_drive_can_activate_hurricane_and_hollow_back_in_an_empty_room() {
    // MISS56x01 and MISS54x00, including the full lead cast. Neither
    // the forearm strike nor the three shockwaves have a target.
    for (id, vp, delay) in [(302, 1, 8022.0211), (303, 0, 7791.0186)] {
        let mut sc = paired(id, vp, delay);
        sc.options["targets"] = json!([]);
        let mut s = start(sc.clone());
        s.play_to(delay + 32.);
        let track = s.world().active().unwrap();
        assert_eq!((track.skill(), track.variant()), (id, vp));
        assert_eq!(track.value("infighterAggressiveCast"), 1.);
        assert_eq!(begins(&s).len(), 2);
        s.play_to(sc.until);
        let r = s.report();
        assert!(r.contacts.is_empty() && r.hits.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.end.len(), 2);
    }
}

#[test]
fn paired_input_matches_manual_presses_for_every_follow_up_selector() {
    for id in [302, 303, 304, 305, 308, 309, 311, 312] {
        for vp in 0..=2 {
            let sc = paired(id, vp, 2600.);
            let mut replay = start(sc.clone());
            replay.play_to(3400.);
            let mut manual = start(sc.clone());
            assert!(manual.press_skill(sc.key.profession().skill(315), 0));
            manual.advance(39.);
            manual.input("A", false);
            manual.advance(2561.);
            assert!(manual.press_skill(sc.key, vp));
            manual.advance(39.);
            manual.input("A", false);
            manual.advance(761.);
            assert_eq!(begins(&replay), begins(&manual));
            assert_eq!(replay.world().actor().mp, manual.world().actor().mp);
            assert_eq!(replay.report().objects, manual.report().objects);
            assert_eq!(replay.report().contacts, manual.report().contacts);
            assert_eq!(replay.report().hits, manual.report().hits);
        }
    }
}

#[test]
fn preset_preserves_release_across_a_failed_dash_and_four_non_spending_skills() {
    // PRE62, PRE62B (same skill not entered 13.2 s later), PRE62C.
    // The preset never switches VP or resets the bag between these inputs.
    // 315/302 state_exit arrived during the visible action in this take.
    // Do not substitute it for the last visible recovery frame. The
    // shockwave in 315 is object-owned and has no actor contact summary.
    let sequence: &[(u32, f64, &[f64], Option<f64>)] = &[
        (303, 0., &[200.778, 433.704], Some(789.323)),
        (315, 4061.642, &[], None),
        (303, 31559.3928, &[187.506, 406.983], Some(754.886)),
        (304, 36258.8885, &[37.276, 366.865, 725.596], Some(1086.458)),
        (
            302,
            41427.4682,
            &[
                137.031, 293.508, 518.689, 671.2, 886.318, 1036.742, 1260.423, 1456.679,
            ],
            None,
        ),
        (
            308,
            46778.6795,
            &[
                26.957, 130.511, 231.470, 332.767, 430.457, 531.778, 632.160, 734.327, 830.256,
                930.919, 1085.847,
            ],
            Some(1367.842),
        ),
    ];
    replay_preset(sequence, Some(13213.7259));
}

#[test]
fn another_preset_reverses_the_order_of_the_four_attacks_with_a_live_target() {
    // PRE65B, process 38872, after a fresh entry into 7142. Anchor the
    // second sample to the successful 315, not to its first screen flash.
    replay_preset(
        &[
            (315, 0., &[], Some(2030.373)),
            (
                302,
                8326.6174,
                &[
                    138.604, 295.597, 517.24, 668.115, 886.283, 1038.639, 1254.581, 1454.080,
                ],
                Some(1900.013),
            ),
            (
                308,
                13910.4605,
                &[
                    26.940, 125.078, 227.422, 327.468, 428.282, 529.239, 631.372, 734.587, 834.094,
                    931.524, 1096.488,
                ],
                Some(1373.977),
            ),
            (304, 20632.2597, &[33.639, 363.810, 729.812], Some(1085.676)),
            (303, 27677.2798, &[184.328, 403.328], Some(744.165)),
        ],
        None,
    );
}

fn replay_preset(sequence: &[(u32, f64, &[f64], Option<f64>)], mut rejected: Option<f64>) {
    let mut scene = Scenario::new(SkillKey::new(14, 5, 303), 0).unwrap();
    scene.inputs.clear();
    let mut s = start(scene);
    let mut released = false;
    for &(id, at, expected, idle) in sequence {
        if let Some(check) = rejected
            && check < at
        {
            rejected = None;
            s.advance(check - s.world().time());
            let mp = s.world().actor().mp;
            assert!(s.world().cooldown(303) > 0.);
            assert!(!s.press_skill(SkillKey::new(14, 5, 303), 0));
            assert_eq!(s.world().actor().mp, mp);
        }
        s.advance(at - s.world().time());
        assert_eq!(s.world().flag("infighterAggressive"), released);
        released |= id == 315;
        let from = s.world().actor().pose;
        let before = s.report();
        assert!(s.press_skill(SkillKey::new(14, 5, id), 0));
        s.advance(3000.);
        let report = s.report();
        let base = report.begin[before.begin.len()].0;
        assert_eq!(report.end.len(), before.end.len() + 1);
        assert!(report.missing.is_empty());
        if let Some(idle) = idle {
            let end = report.end[before.end.len()].0 - base;
            assert!((end - idle).abs() <= 10., "{id} idle {end} vs {idle}");
        }
        if id != 315 {
            let contacts = &report.contacts[before.contacts.len()..];
            assert_eq!(contacts.len(), expected.len(), "{id}");
            for ((time, _), value) in contacts.iter().zip(expected) {
                let dt = time - base;
                assert!((dt - value).abs() <= 10., "{id} contact {dt} vs {value}");
            }
        }
        // PRE62C crosses left and PRE65B crosses right.
        if id == 303 {
            let pose = s.world().actor().pose;
            assert_eq!(
                (pose.x, pose.dir),
                (from.x + 240. * f64::from(from.dir), -from.dir)
            );
        }
        assert!(!s.world().flag("infighterTensionSpent"));
    }
    assert!(s.world().flag("infighterAggressive"));
    assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
}

#[test]
fn third_awakening_keeps_one_cinematic_clock_across_both_release_paths() {
    let mut clocks = Vec::new();
    // C16: enter with 36 displayed. B01 and MISS51: green buff
    // before the cut-in. The cut-in hides the buff in all three takes.
    for (released, bag, idle) in [
        (false, true, 6680.1),
        (true, true, 6685.3),
        (true, false, 6688.5),
    ] {
        let key = SkillKey::new(14, 5, 316);
        let mut sc = Scenario::new(key, 0).unwrap();
        sc.inputs.clear();
        if !bag {
            sc.options["targets"] = json!([]);
        }
        let mut s = start(sc);
        if released {
            assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
        }
        s.advance(3100.);
        assert_eq!(s.world().flag("infighterAggressive"), released);
        if !released {
            assert_eq!(s.world().var("infighterTension"), 3600.);
        }
        let before = s.report();
        let start = s.world().now();
        assert!(s.press_skill(key, 0));
        s.advance(500.);
        assert_eq!(s.world().flag("infighterAggressive"), released);
        s.advance(560.);
        assert!(s.world().flag("infighterAggressive"));
        s.advance(6400.);
        let r = s.report();
        let elapsed = r.end[before.end.len()].0 - start;
        assert!(
            (elapsed - idle).abs() <= 10.,
            "release={released} bag={bag} recovery {elapsed} vs {idle}"
        );
        let objects: Vec<_> = r.objects[before.objects.len()..]
            .iter()
            .map(|(t, o)| ((t - start).round() as i64, *o))
            .collect();
        assert_eq!(
            objects.iter().map(|x| x.1).collect::<Vec<_>>(),
            [109137540, 109137634, 109137635]
        );
        let body: Vec<_> = r.motions[before.motions.len()..]
            .iter()
            .map(|(t, p, _)| ((t - start).round() as i64, p.clone()))
            .collect();
        assert_eq!(r.hits.len() - before.hits.len(), if bag { 11 } else { 0 });
        clocks.push((objects, body));
    }
    assert_eq!(clocks[0], clocks[1]);
    assert_eq!(clocks[0], clocks[2]);
}
