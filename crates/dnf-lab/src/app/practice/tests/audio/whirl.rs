//! K94..97. Isolate the long loop from the independent final punch in
//! the real practice consumer. These are gameplay-clock assertions. The
//! native peak meter alone cannot date a stop to a particular millisecond.
use super::{EventKind, FRAMES_PER_MS, Practice, SkillKey, fixture, offline};

#[test]
fn hurricane_jump_releases_the_wind_early_but_direction_changes_do_not() {
    let Some(mut game) = fixture() else { return };
    let skill = SkillKey::new(14, 5, 302);
    let resources = game.resources.clone();
    game.target_type = 4;
    for (charged, release, key, down, up) in [
        (true, 57, "jump", 626, 688),
        (true, 56, "right", 319, 1324),
        (false, 49, "left", 312, 1318),
        (false, 51, "up", 314, 928),
    ] {
        game.enter(skill, 0, false).unwrap();
        if charged {
            game.session.advance(39_100.);
            game.consume(None, None);
        }
        assert_eq!(game.session.world().flag("infighterAggressive"), charged);
        let (engine, mut mix) = offline();
        let start = game.session.world().now();
        assert!(game.session.press_skill(skill, 0));
        let cast = game.session.world().active().unwrap().origin.cast;
        let mut voices = Vec::new();
        let mut stops = Vec::new();
        let mut frames = Vec::new();
        for ms in 0..3200 {
            if ms > 0 {
                game.session.advance(1.);
            }
            if ms == release {
                game.session.input("A", false);
            } else if ms == down || ms == up {
                game.session.input(key, ms == down);
            }
            for e in game.session.events() {
                match &e.kind {
                    EventKind::Voice { actual, .. } => {
                        assert_eq!(e.cast, cast);
                        voices.push((actual.clone(), e.time - start));
                    }
                    EventKind::VoiceStop { actual } => {
                        assert_eq!(e.cast, cast);
                        assert_eq!(*actual, "INFIGHTER_F_HURRICANE_ROLL_WHIRL");
                        stops.push(e.time - start);
                    }
                    EventKind::Accept { .. } => panic!("unexpected hit for {key}"),
                    _ => {}
                }
            }
            game.consume(Some(&resources), Some(&engine));
            frames.extend(mix.by_ref().take(FRAMES_PER_MS));
        }
        let [stop] = stops.as_slice() else {
            panic!("expected one WHIRL stop, got {stops:?}");
        };
        let one = |suffix: &str| {
            let mut matches = voices.iter().filter(|(tag, _)| tag.ends_with(suffix));
            let time = matches.next().expect("missing cue").1;
            assert!(matches.next().is_none());
            time
        };
        let wind = one("_WHIRL");
        let finish = one("_FINISH");
        let cut = key == "jump";
        let expected = if cut {
            down as f64
        } else if charged {
            1208.
        } else {
            1280.
        };
        assert!(
            wind < *stop && (*stop - expected).abs() <= 10.,
            "{key}: {stops:?}"
        );
        assert!((finish - stop - if charged { 96. } else { 100. }).abs() <= 10.);
        let audible = |from: usize, to: usize| {
            frames[from * FRAMES_PER_MS..to * FRAMES_PER_MS]
                .iter()
                .flatten()
                .any(|s| s.abs() > 0.0001)
        };
        assert!(audible(1050, 1180));
        assert_eq!(audible(2050, 2300), !cut);
        assert!(!audible(2750, 3200));
    }
}

#[test]
fn hurricane_two_charges_play_twice_and_a_cooldown_input_leaves_the_tail_alone() {
    let Some(mut game) = fixture() else { return };
    // K138: two real G presses, 1637.0407 ms apart. A third attempt at
    // the same interval is a Rust negative control only.
    for targets in [0, 4] {
        game.target_type = targets;
        let once = charge_mix(&mut game, 1);
        let twice = charge_mix(&mut game, 2);
        let denied = charge_mix(&mut game, 3);
        let before = ..1637 * FRAMES_PER_MS;
        let second = 2000 * FRAMES_PER_MS..2600 * FRAMES_PER_MS;
        assert!(once[before] == twice[before]);
        assert!(once[second.clone()] != twice[second], "missing second G");
        assert!(twice == denied, "rejected G changed the mix");
    }
}

fn charge_mix(game: &mut Practice, attempts: usize) -> Vec<[f32; 2]> {
    let key = SkillKey::new(14, 5, 302);
    game.enter(key, 1, false).unwrap();
    let resources = game.resources.clone();
    let (engine, mut mix) = offline();
    let mut samples = Vec::new();
    let mut starts = Vec::new();
    let mut winds = Vec::new();
    let mut stops = Vec::new();
    let mut finishes = Vec::new();
    let mut rejections = 0;
    for ms in 0..5100 {
        if ms > 0 {
            game.session.advance(1.);
        }
        for (i, (down, up)) in [(0, 48), (1637, 1684), (3274, 3321)]
            .into_iter()
            .take(attempts)
            .enumerate()
        {
            if ms == down {
                assert_eq!(game.session.press_skill(key, 1), i < 2);
            } else if ms == up {
                game.session.input("A", false);
            }
        }
        for e in game.session.events() {
            match &e.kind {
                EventKind::Begin { variant: 1, .. } if e.skill == key => starts.push(e.cast),
                EventKind::Voice { actual, .. } if actual.ends_with("HURRICANE_ROLL_WHIRL") => {
                    winds.push(e.cast);
                }
                EventKind::VoiceStop { actual } if actual.ends_with("HURRICANE_ROLL_WHIRL") => {
                    stops.push(e.cast);
                }
                EventKind::Voice { actual, .. } if actual.ends_with("HURRICANE_ROLL_FINISH") => {
                    finishes.push(e.cast);
                }
                EventKind::RejectCast { reason: "cooldown" } => rejections += 1,
                EventKind::RejectCast { .. } | EventKind::UnresolvedVoice { .. } => panic!("{e:?}"),
                _ => {}
            }
        }
        game.consume(Some(&resources), Some(&engine));
        samples.extend(mix.by_ref().take(FRAMES_PER_MS));
    }
    assert_eq!(starts.len(), attempts.min(2));
    assert!(starts.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(rejections, attempts.saturating_sub(2));
    assert_eq!(winds, starts);
    assert_eq!(stops, starts);
    assert_eq!(finishes, starts);
    samples
}
