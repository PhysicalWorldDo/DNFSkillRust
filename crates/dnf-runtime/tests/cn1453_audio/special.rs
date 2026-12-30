//! CN audio.xml includes nullable slots and separate gauge-state programs.
//! Check the Rust callbacks against the actual ANI swing times. Native PCM
//! is still needed to attest the actor and subgroup gain in a client cast.
use super::*;
use serde_json::json;
use std::collections::BTreeSet;

const SEEDS: [u32; 11] = [0, 2, 7, 89, 233, 511, 768, 1000, 1280, 2132, 20_261_220];

fn perform(media: &Arc<Media>, id: u32, seed: u32, released: bool) -> Session {
    let skill = SkillKey::new(14, 5, id);
    let mut scene = Scenario::new(skill, 0).unwrap();
    scene.inputs.clear();
    scene.options["seed"] = json!(seed);
    let mut session = Session::new(media.clone(), scene).unwrap();
    if released {
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.input("A", false);
        session.advance(2600.);
    }
    assert_eq!(session.world().flag("infighterAggressive"), released);
    assert!(session.press_skill(skill, 0));
    session.input("A", false);
    session.advance(match id {
        307 => 3000.,
        313 => 5000.,
        _ => 2400.,
    });
    assert!(session.report().missing.is_empty());
    session
}

fn voices(s: &Session, id: u32) -> Vec<(&str, &str, f64)> {
    s.events()
        .iter()
        .filter(|e| e.skill.id == id)
        .filter_map(|e| match &e.kind {
            EventKind::Voice { key, actual, .. } => Some((key.as_str(), actual.as_str(), e.time)),
            EventKind::UnresolvedVoice { .. } => panic!("{e:?}"),
            _ => None,
        })
        .collect()
}

fn same_mix(s: &Session, actor: &str, effect: &str) {
    let gains = |wanted: &str| {
        s.events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { actual, gain, .. } if actual == wanted => Some(*gain),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let base = gains(effect);
    assert_eq!(base.len(), 1, "{effect}");
    assert_eq!(gains(actor), base, "{actor}");
}

#[test]
fn ardere_keeps_its_body_program_and_the_exact_xml_finish_group() {
    // AIR221 and the independent BAG219 / ICE222 body comparisons
    // support the ordinary actor on the same route as CAST. The green
    // entry comparisons do not isolate actor gain from the other layers.
    let media = Arc::new(Media::embedded().unwrap());
    for red in [false, true] {
        let mut actors = BTreeSet::new();
        for seed in SEEDS {
            let s = perform(&media, 313, seed, red);
            let cues = voices(&s, 313);
            let effect = if red {
                "INFIGHTER_F_AGGRESSIVE_ARDERE_VEHEMENS_"
            } else {
                "INFIGHTER_F_ARDERE_VEHEMENS_"
            };
            let at = |suffix: &str| {
                cues.iter()
                    .find(|r| r.0 == format!("{effect}{suffix}"))
                    .unwrap()
                    .2
            };
            let actor = if red {
                "INFIGHTER_F_VO_TENSION_ARDERE_VEHEMENS_"
            } else {
                "INFIGHTER_F_VO_ARDERE_VEHEMENS_"
            };
            let lines: Vec<_> = cues.iter().filter(|r| r.0.contains("_VO_")).collect();
            let chosen = lines[0].1.chars().last().unwrap();
            let slots: &[u32] = match (red, chosen) {
                (false, 'A') => &[1, 3], // XML explicitly skips slot 2.
                (false, 'B') => &[1, 2, 3],
                (true, 'A' | 'B' | 'C') => &[1, 2],
                _ => panic!("{seed} {red} {lines:?}"),
            };
            assert_eq!(lines.len(), slots.len());
            for (line, slot) in lines.iter().zip(slots) {
                assert_eq!(line.1, format!("{actor}{slot:02}_{chosen}"));
                if !red {
                    same_mix(&s, line.1, "INFIGHTER_F_ARDERE_VEHEMENS_CAST");
                }
            }
            if red {
                assert_eq!(lines[0].2, at("START"));
                assert!(lines[1].2 > at("IMPACT") && lines[1].2 < at("CHARGE"));
            } else {
                assert!(lines[0].2 > at("PUNCH") && lines[0].2 < at("IMPACT_01"));
                if chosen == 'B' {
                    assert_eq!(lines[1].2, at("IMPACT_03"));
                }
                assert_eq!(lines.last().unwrap().2, at("EXP"));
            }
            // The original ATK and audio.xml both use a double I.
            let finish: Vec<_> = cues
                .iter()
                .filter(|r| r.0 == "R_IINFIGHTER_F_ARDERE_VEHEMENS_HIT")
                .collect();
            assert_eq!(finish.len(), usize::from(!red));
            if let Some(hit) = finish.first() {
                assert!(
                    hit.1.starts_with("INFIGHTER_F_BODY_BLOW_HIT_")
                        || hit.1.starts_with("INFIGHTER_F_BRUTAL_COMBINATION_HIT_")
                );
                assert!((hit.2 - at("EXP")).abs() <= 10.);
            }
            actors.insert(chosen);
        }
        assert_eq!(actors.len(), if red { 3 } else { 2 });
    }
}

#[test]
fn imperium_rage_retains_the_actor_for_late_slots_and_stays_silent_without_a_target() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut scene = Scenario::new(SkillKey::new(14, 5, 307), 0).unwrap();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(Arc::clone(&media), scene).unwrap();
    s.play_to(3000.);
    assert_eq!(s.report().refused.as_slice(), &[(0., "noTarget".into())]);
    assert!(voices(&s, 307).is_empty());

    for red in [false, true] {
        let mut programs = BTreeSet::new();
        let expected = if red {
            "RG_INFIGHTER_F_VO_TENSION_IMPERIUM_RAGE_01"
        } else {
            "RG_INFIGHTER_F_VO_IMPERIUM_RAGE_01"
        };
        for seed in SEEDS {
            let s = perform(&media, 307, seed, red);
            let cues = voices(&s, 307);
            let dash = "INFIGHTER_F_IMPERIUM_RAGE_DASH";
            let at = |name: &str| cues.iter().find(|r| r.0 == name).unwrap().2;
            let punches: Vec<_> = cues
                .iter()
                .filter(|r| r.0 == "R_INFIGHTER_F_IMPERIUM_RAGE_PUNCH")
                .collect();
            assert_eq!(punches.len(), 6);
            let lines: Vec<_> = cues.iter().filter(|r| r.0.contains("_VO_")).collect();
            assert_eq!(lines[0].0, expected);
            assert_eq!(lines[0].2, at(dash));
            let program = lines[0].1.chars().last().unwrap();
            // Ordinary B has a silent finish. Released B has a silent
            // open. Never re-roll a missing line or mix both programs.
            let n = (if red { 2 } else { 3 }) - usize::from(program == 'B');
            assert_eq!(lines.len(), n, "{red} {program} {lines:?}");
            for (i, line) in lines.iter().enumerate() {
                assert_eq!(
                    line.0,
                    format!("{}{}", expected.trim_end_matches('1'), i + 1)
                );
                assert!(line.1.ends_with(program));
                same_mix(&s, line.1, dash);
            }
            if red {
                if program == 'A' {
                    // Frame 12 lasts 50 ms plus the stage hand-off.
                    let gap = at("INFIGHTER_F_IMPERIUM_RAGE_CHARGE") - lines[1].2;
                    assert!((gap - 58.).abs() <= 10., "{gap}");
                }
            } else {
                assert_eq!(lines[1].2, punches[3].2);
                if program == 'A' {
                    assert_eq!(lines[2].2, at("INFIGHTER_F_IMPERIUM_RAGE_FINISH"));
                }
            }
            programs.insert(program);
        }
        assert_eq!(programs, BTreeSet::from(['A', 'B']));
    }
}

#[test]
fn fake_twist_and_spirit_callbacks_follow_their_own_swing_and_the_entry_gauge() {
    let media = Arc::new(Media::embedded().unwrap());
    for (id, stem) in [(298, "FAKE_TWIST"), (299, "BODY_SPIRIT_BECOME_ONE")] {
        for red in [false, true] {
            let mut choices = BTreeSet::new();
            for seed in SEEDS {
                let s = perform(&media, id, seed, red);
                let cues = voices(&s, id);
                let effect = format!("R_INFIGHTER_F_{stem}");
                let actor = format!(
                    "R_INFIGHTER_F_VO_{}{stem}",
                    if red { "TENSION_" } else { "" }
                );
                let swing = cues.iter().find(|r| r.0 == effect).unwrap();
                let at = swing.2;
                let lines: Vec<_> = cues.iter().filter(|r| r.0.contains("_VO_")).collect();
                match lines.as_slice() {
                    [] if id == 298 => choices.insert(None),
                    [(group, actual, start)] => {
                        assert_eq!(*group, actor);
                        assert_eq!(*start, at);
                        // AIR220 and RED237 favor the swing route.
                        // SPIRIT230 and SPIRIT234 support the same
                        // relationship for both buff programs.
                        same_mix(&s, actual, swing.1);
                        choices.insert(Some(actual.to_string()))
                    }
                    _ => panic!("{id} {red} {cues:?}"),
                };
                if id == 299 {
                    assert_eq!(cues.len(), 3);
                    assert!(cues.contains(&("BUFF_ICON_SET", "BUFF_ICON_SET", at)));
                    same_mix(&s, "BUFF_ICON_SET", swing.1);
                    // Both buff bodies use frame 3 after 40+40+280 ms.
                    let cast = s
                        .events()
                        .iter()
                        .find(|e| e.skill.id == id && matches!(e.kind, EventKind::Begin { .. }))
                        .unwrap();
                    assert!((at - cast.time - 360.).abs() <= 10.);
                    assert!(
                        s.events()
                            .iter()
                            .filter(|e| e.skill.id == id)
                            .all(|e| !matches!(e.kind, EventKind::Write { .. }))
                    );
                }
            }
            assert_eq!(
                choices.len(),
                2 + usize::from(id == 298),
                "{id} {red} {choices:?}"
            );
        }
    }
}

#[test]
fn divine_crush_exempts_only_the_awakened_hammer_from_the_release_burst() {
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 297);
    for rank in [0, 1] {
        for targets in [json!([]), json!([{"dx":100,"mode":"lock"}])] {
            let mut scene = Scenario::new(key, 0).unwrap();
            scene.inputs.clear();
            scene.options["passives"] = json!({"314":rank});
            scene.options["targets"] = targets;
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
            s.input("A", false);
            s.advance(4100.);
            assert!(s.world().flag("infighterAggressive"));
            s.drain_events();
            let start = s.world().now();
            assert!(s.press_skill(key, 0));
            s.input("A", false);
            s.advance(620.);
            let burst = usize::from(rank == 0);
            let cues = voices(&s, 297);
            for suffix in [
                "attensionskillusefront_03.ani",
                "attensionskilluseback_00.ani",
            ] {
                let count = s
                    .events()
                    .iter()
                    .filter(|e| {
                        matches!(&e.kind,
                    EventKind::FxCreate { path } if path.ends_with(suffix))
                    })
                    .count();
                assert_eq!(count, burst, "{rank} {suffix}");
            }
            assert_eq!(
                cues.iter()
                    .filter(|r| r.0 == "R_INFIGHTER_F_TENSION_CAST")
                    .count(),
                burst
            );
            assert!(
                s.events()
                    .iter()
                    .any(|e| matches!(&e.kind, EventKind::Motion {path, ..}
                if path.ends_with("atdivinecrushaggresive_body.ani")))
            );
            let swing = cues
                .iter()
                .find(|r| r.0 == "R_INFIGHTER_F_AGGRESIVE_DIVEIN_CRUSH")
                .unwrap();
            let line = cues
                .iter()
                .find(|r| r.0 == "R_INFIGHTER_F_VO_TENSION_DIVINE_CRUSH")
                .unwrap();
            assert_eq!(swing.2, line.2);
            assert!((swing.2 - start - 84.).abs() <= 10.);
            same_mix(&s, line.1, swing.1);
        }
    }
    // Ordinary DIVINE_CRUSH uses two lines and an explicit 40% null.
    let mut slots = BTreeSet::new();
    for seed in SEEDS {
        let s = perform(&media, 297, seed, false);
        let cues = voices(&s, 297);
        let swing = cues
            .iter()
            .find(|r| r.0 == "R_INFIGHTER_F_DIVEIN_CRUSH")
            .unwrap();
        let line = cues.iter().find(|r| r.0 == "R_INFIGHTER_F_VO_DIVINE_CRUSH");
        if let Some(line) = line {
            assert_eq!(line.2, swing.2);
            same_mix(&s, line.1, swing.1);
        }
        assert!(cues.iter().all(|r| !r.0.contains("TENSION")));
        slots.insert(line.map(|r| r.1.to_string()));
    }
    assert_eq!(slots.len(), 3);
}

#[test]
fn fake_twist_uses_no_hit_sound_for_the_leading_feint() {
    // BAG219 and ICE222 count the fake contact at t=0. Only
    // faketwist.atk names a hit sound. faketwistfake.atk has none.
    let media = Arc::new(Media::embedded().unwrap());
    for red in [false, true] {
        let s = perform(&media, 298, 0, red);
        let cues = voices(&s, 298);
        let swing = cues
            .iter()
            .find(|r| r.0 == "R_INFIGHTER_F_FAKE_TWIST")
            .unwrap();
        let hits: Vec<_> = cues.iter().filter(|r| r.0.contains("_HIT_")).collect();
        assert_eq!(hits.len(), 1, "{red} {cues:?}");
        assert_eq!(hits[0].0, "R_INFIGHTER_F_PUNCH_HIT_S");
        assert!((hits[0].2 - swing.2).abs() <= 10.);
        assert!(cues.iter().all(|r| r.2 >= swing.2), "{red} {cues:?}");
    }
}

#[test]
fn body_spirit_icon_only_sounds_on_the_manual_application_frame() {
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 299);
    let count = |s: &Session| {
        s.events()
            .iter()
            .filter(|e| matches!(&e.kind, EventKind::Voice { key, .. } if key == "BUFF_ICON_SET"))
            .count()
    };
    for prepared in [false, true] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        scene.options["prepared"] = json!(prepared);
        let mut s = Session::new(Arc::clone(&media), scene).unwrap();
        s.advance(500.);
        assert_eq!(s.world().has("bodySpiritBecomeOne"), prepared);
        assert_eq!(count(&s), 0);
        assert!(s.press_skill(key, 0));
        s.input("A", false);
        s.advance(340.);
        assert_eq!(count(&s), 0);
        s.advance(40.);
        assert!(s.world().has("bodySpiritBecomeOne"));
        assert_eq!(count(&s), 1);
        s.advance(1200.);
        assert_eq!(count(&s), 1);
        s.drain_events();
        s.reset();
        s.advance(500.);
        assert_eq!(s.world().has("bodySpiritBecomeOne"), prepared);
        assert_eq!(count(&s), 0);
    }
}

#[test]
fn body_spirit_denial_cannot_replay_the_buff_or_claim_a_hit() {
    // K229-spirit: the buff is still on cooldown, with about 1.9s left.
    // Its strongest match is COOLTIME_02. The XML can also draw silence.
    let media = Arc::new(Media::embedded().unwrap());
    let mut choices = BTreeSet::new();
    for seed in SEEDS {
        let mut s = perform(&media, 299, seed, false);
        s.advance(700.);
        assert!(s.world().cooldown(299) > 0.);
        let before = s.world().actor().mp;
        s.drain_events();
        assert!(!s.press_skill(SkillKey::new(14, 5, 299), 0));
        assert_eq!(s.world().actor().mp, before);
        assert!(
            s.events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::RejectCast { reason: "cooldown" }))
        );
        s.input("A", false);
        s.advance(900.);
        let cues = voices(&s, 299);
        match cues.as_slice() {
            [] => choices.insert(None),
            [("R_INFIGHTER_F_VO_COOLTIME", line, _)] => choices.insert(Some(line.to_string())),
            _ => panic!("{seed} {cues:?}"),
        };
        assert!(
            s.events()
                .iter()
                .all(|e| !matches!(e.kind, EventKind::Begin { .. } | EventKind::Write { .. }))
        );
    }
    assert!(choices.contains(&None));
    assert!(choices.iter().flatten().any(|s| s.ends_with("_02")));
}

#[test]
fn mass_pistol_shot_requires_a_confirmed_first_punch_or_an_armed_release() {
    // K229: normal, held, forward, back and up all stop after line 1 on a
    // miss. REDAIR223 plays a shot even with no impact. BAG219 includes
    // two contacts in the same finishing frame but only one actor.
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 300);
    for red in [false, true] {
        for count in 0..=2 {
            let mut scene = Scenario::new(key, 0).unwrap();
            scene.inputs.clear();
            scene.options["targets"] = match count {
                0 => json!([]),
                1 => json!([{"dx":100,"mode":"lock"}]),
                _ => json!([{"dx":100,"mode":"lock"},{"dx":275,"mode":"lock"}]),
            };
            let mut s = Session::new(media.clone(), scene).unwrap();
            if red {
                assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
                s.input("A", false);
                s.advance(4100.);
                s.drain_events();
            }
            let start = s.world().now();
            assert!(s.press_skill(key, 0));
            s.input("A", false);
            s.advance(1350.);
            let cues = voices(&s, 300);
            let stem = if red {
                "AGGRESSIVE_MASS_PISTOL"
            } else {
                "MASS_PISTOL"
            };
            let cast = format!("INFIGHTER_F_{stem}_CAST");
            let shot = format!("R_INFIGHTER_F_{stem}_SHOT");
            let lines: Vec<_> = cues.iter().filter(|r| r.0.contains("_VO_")).collect();
            let shots: Vec<_> = cues.iter().filter(|r| r.0 == shot).collect();
            assert_eq!(shots.len(), usize::from(red || count > 0));
            assert_eq!(lines.len(), 1 + usize::from(!red && count > 0));
            assert_eq!(
                cues.iter()
                    .filter(|r| r.0 == "R_INFIGHTER_F_TENSION_CAST")
                    .count(),
                usize::from(red)
            );
            for line in &lines {
                same_mix(&s, line.1, &cast);
            }
            if red {
                assert_eq!(lines[0].0, "R_INFIGHTER_F_VO_TENSION_MASS_PISTOL");
            } else {
                assert_eq!(lines[0].0, "RG_INFIGHTER_F_VO_MASS_PISTOL_01");
                assert!((lines[0].2 - start - 128.).abs() <= 10.);
                if count > 0 {
                    assert_eq!(lines[1].0, "RG_INFIGHTER_F_VO_MASS_PISTOL_02");
                    assert_eq!(lines[0].1.chars().last(), lines[1].1.chars().last());
                }
            }
            if let Some(shot) = shots.first() {
                assert_eq!(shot.2, lines.last().unwrap().2);
                let expected = if red { 333. } else { 590. };
                assert!(
                    (shot.2 - start - expected).abs() <= 10.,
                    "{red} {count} {cues:?}"
                );
            }
        }
    }
}

#[test]
fn blow_shot_keeps_the_selected_actor_through_a_silent_first_line() {
    let media = Arc::new(Media::embedded().unwrap());
    for red in [false, true] {
        let mut programs = BTreeSet::new();
        for seed in SEEDS {
            let s = perform(&media, 301, seed, red);
            let cues = voices(&s, 301);
            let punches: Vec<_> = cues
                .iter()
                .filter(|r| r.0 == "R_INFIGHTER_F_BLOW_SHOT")
                .collect();
            let end = "INFIGHTER_F_BLOW_SHOT_FINISH";
            let finish = cues.iter().find(|r| r.0 == end).unwrap().2;
            // The source requires sequential selection but its initial
            // cursor cannot be identified reliably by peak correlation.
            assert_eq!(punches.len(), 2);
            assert_ne!(punches[0].1, punches[1].1);
            let first = punches[0].2;
            assert!(first < punches[1].2 && punches[1].2 < finish);
            let prefix = if red {
                "RG_INFIGHTER_F_VO_TENSION_BLOW_SHOT_"
            } else {
                "RG_INFIGHTER_F_VO_BLOW_SHOT_"
            };
            let lines: Vec<_> = cues.iter().filter(|r| r.0.contains("_VO_")).collect();
            let last = lines.last().unwrap();
            assert_eq!(last.0, format!("{prefix}02"));
            assert_eq!(last.2, finish);
            // AIR238 selects the shared A program, RED237 and RED241
            // favor C. XML puts B in the same CHARACTER subgroup.
            for line in &lines {
                same_mix(&s, line.1, end);
            }
            let program = last.1.chars().last().unwrap();
            if program == 'B' {
                assert_eq!(lines.len(), 1);
            } else {
                assert!(program == 'A' || red && program == 'C');
                assert_eq!(lines.len(), 2);
                assert_eq!(lines[0].0, format!("{prefix}01"));
                assert_eq!(lines[0].2, first);
                assert!(lines[0].1.ends_with(program));
            }
            programs.insert(program);
        }
        assert_eq!(
            programs.len(),
            if red { 3 } else { 2 },
            "{red} {programs:?}"
        );
    }
}
