//! K160, K162, K163 and K168. Preserve both cast owners and the actual
//! stereo mix across two VP2 bindings. Peak levels on the client cannot
//! identify an actor, a particular sample, or which effect owns a tail.
use super::{EventKind, FRAMES_PER_MS, Practice, SkillKey, fixture, offline};

#[test]
fn alternating_split_keys_do_not_play_the_other_skills_followup() {
    let Some(mut game) = fixture() else { return };
    game.target_type = 0;
    // Milliseconds from the first physical key, rounded to the nearest tick.
    for pair in [
        [(308, 0, 72), (311, 1324, 1385)],
        [(311, 0, 64), (308, 1317, 1378)],
    ] {
        let once = play(&mut game, &pair[..1], 1);
        let both = play(&mut game, &pair, 2);
        let split = pair[1].1 * FRAMES_PER_MS;
        assert!(once[..split] == both[..split]);
        assert!(once[split..] != both[split..]);
    }
}

#[test]
fn violent_crush_charges_keep_the_impact_even_on_a_silent_actor_draw() {
    let Some(mut game) = fixture() else { return };
    game.target_type = 0;
    // K168: two real W presses. The extra exhausted attempt is a Rust control.
    let presses = [(309, 0, 54), (309, 1691, 1738), (309, 3382, 3429)];
    let once = play(&mut game, &presses[..1], 1);
    let pair = play(&mut game, &presses[..2], 2);
    let denied = play(&mut game, &presses, 2);
    let split = presses[1].1 * FRAMES_PER_MS;
    assert!(once[..split] == pair[..split]);
    assert!(once[split..] != pair[split..]);
    assert!(pair == denied);
}

#[test]
fn rejected_w_plays_the_original_cooldown_line_or_the_xml_null_slot() {
    let Some(mut game) = fixture() else { return };
    let w = SkillKey::new(14, 5, 309);
    game.enter(w, 2, false).unwrap();
    let resources = game.resources.clone();
    let mut lines = Vec::new();
    // K170. Start from a fresh room and let the passive charge naturally.
    // Drain the preceding battle before listening to the refused input.
    for (seed, expected) in [(0, Some("01")), (5555, Some("02")), (20261220, None)] {
        let mut scene = game.session.scene().clone();
        scene.options["seed"] = seed.into();
        game.session = dnf_runtime::Session::new(game.session.media().clone(), scene).unwrap();
        for (at, up) in [(0., 59.5979), (1705.0648, 1751.7676)] {
            game.session
                .advance(8000. + at - game.session.world().now());
            assert!(game.session.press_skill(w, 2));
            game.session.advance(up - at);
            game.session.input("A", false);
        }
        game.session
            .advance(8000. + 24945.5414 - game.session.world().now());
        game.consume(None, None);
        assert!(game.session.world().flag("infighterAggressive"));
        let (engine, mix) = offline();
        assert!(!game.session.press_skill(w, 2));
        let choices: Vec<_> = game
            .session
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { actual, .. } => Some(actual.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            choices,
            expected
                .map(|s| format!("INFIGHTER_F_VO_TENSION_COOLTIME_{s}"))
                .as_slice()
        );
        game.consume(Some(&resources), Some(&engine));
        let frames: Vec<_> = mix.take(2400 * FRAMES_PER_MS).collect();
        assert_eq!(
            frames.iter().flatten().any(|s| s.abs() > 0.001),
            expected.is_some()
        );
        assert!(frames[2200 * FRAMES_PER_MS..].iter().all(|f| *f == [0.; 2]));
        lines.push(frames);
    }
    assert!(lines[0] != lines[1]);
}

fn play(game: &mut Practice, keys: &[(u32, usize, usize)], accepted: usize) -> Vec<[f32; 2]> {
    let skill = |id| SkillKey::new(14, 5, id);
    game.enter(skill(keys[0].0), 2, false).unwrap();
    let resources = game.resources.clone();
    let (engine, mut mix) = offline();
    let mut samples = Vec::new();
    let mut casts = Vec::new();
    let mut actors = Vec::new();
    let mut effects = Vec::new();
    let mut rejected = 0;
    for ms in 0..12100 {
        if ms > 0 {
            game.session.advance(1.);
        }
        for (i, &(id, down, up)) in keys.iter().enumerate() {
            if ms == down {
                assert_eq!(game.session.press_skill(skill(id), 2), i < accepted);
            } else if ms == up {
                game.session.input("A", false);
            }
        }
        for e in game.session.events() {
            match &e.kind {
                EventKind::Begin { variant: 2, .. } => casts.push((e.skill.id, e.cast, e.time)),
                EventKind::Voice { key, .. } => {
                    let id = match key.as_str() {
                        "R_INFIGHTER_F_VO_STORM_FIST_VP2" | "R_INFIGHTER_F_STORM_FIST_WHOOSH" => {
                            308
                        }
                        "R_INFIGHTER_F_VO_VIOLENT_CRUSH_02" | "R_INFIGHTER_F_VIOLENT_CRUSH" => 309,
                        "RG_INFIGHTER_F_VO_BRUTAL_COMBINATION_01"
                        | "R_INFIGHTER_F_BRUTAL_COMBINATION_WHOOSH" => 311,
                        "INFIGHTER_F_STORM_FIST_FINISH"
                        | "INFIGHTER_F_BRUTAL_COMBINATION_FINISH" => panic!("{e:?}"),
                        other if other.contains("_VO_") => panic!("{e:?}"),
                        _ => continue,
                    };
                    assert_eq!(id, e.skill.id);
                    if key.contains("_VO_") {
                        actors.push(e.cast);
                    } else {
                        effects.push((e.cast, e.time));
                    }
                }
                EventKind::RejectCast { reason: "cooldown" } => rejected += 1,
                EventKind::RejectCast { .. } | EventKind::UnresolvedVoice { .. } => panic!("{e:?}"),
                _ => {}
            }
        }
        game.consume(Some(&resources), Some(&engine));
        samples.extend(mix.by_ref().take(FRAMES_PER_MS));
    }
    assert_eq!(casts.len(), accepted);
    assert_eq!(rejected, keys.len() - accepted);
    assert!(casts.windows(2).all(|w| w[0].1 != w[1].1));
    for (i, &(id, cast, start)) in casts.iter().enumerate() {
        assert_eq!(id, keys[i].0);
        let lines = actors.iter().filter(|&&owner| owner == cast).count();
        if id == 309 {
            // The XML group has an explicit 50% null slot. The demo seed
            // draws it on the first W. It must not cancel the impact.
            assert!(lines <= 1);
            if i == 0 {
                assert_eq!(lines, 0);
            }
        } else {
            assert_eq!(lines, 1);
        }
        let cues: Vec<_> = effects
            .iter()
            .filter(|&&(owner, _)| owner == cast)
            .collect();
        let (count, first) = match id {
            308 => (4, 24.),
            309 => (1, 108.),
            311 => (1, 212.),
            _ => unreachable!(),
        };
        assert_eq!(cues.len(), count);
        assert!((cues[0].1 - start - first).abs() <= 10., "{cues:?}");
    }
    assert!(
        samples[4000 * FRAMES_PER_MS..]
            .iter()
            .all(|s| *s == [0.; 2])
    );
    samples
}
