//! K143..146 in the ui2 interval. Check the mixer and owner of the second
//! input without assuming that a native meter peak identifies the source.
use super::{EventKind, FRAMES_PER_MS, Practice, SkillKey, fixture, offline};

#[test]
fn storm_split_followup_replays_its_own_voice_and_cannot_echo_after_timeout() {
    let Some(mut game) = fixture() else { return };
    game.target_type = 4;
    let single = storm(&mut game, None);
    let late = storm(&mut game, Some((10292, 10354, 308, false)));
    let linked = storm(&mut game, Some((9871, 9933, 308, true)));
    assert!(single == late, "late key changed a one-punch mix");
    let split = 9871 * FRAMES_PER_MS;
    assert!(single[..split] == linked[..split]);
    assert!(single[split..] != linked[split..]);
    // K146 uses the same Q, then H (304). The second voice belongs to
    // 304. K142 used an ice dragon. The short QQ below uses a training
    // target as a separate Rust control.
    game.target_type = 0;
    let single = storm(&mut game, None);
    let combo = storm(&mut game, Some((979, 1041, 304, true)));
    let split = storm(&mut game, Some((998, 1044, 308, true)));
    let before = ..979 * FRAMES_PER_MS;
    let after = 1200 * FRAMES_PER_MS..1750 * FRAMES_PER_MS;
    assert!(single[before] == combo[before] && single[before] == split[before]);
    assert!(single[after.clone()] != combo[after.clone()]);
    assert!(split[after.clone()] != combo[after]);
}

fn storm(game: &mut Practice, follow: Option<(usize, usize, u32, bool)>) -> Vec<[f32; 2]> {
    let q = SkillKey::new(14, 5, 308);
    game.enter(q, 2, false).unwrap();
    let resources = game.resources.clone();
    let (engine, mut mix) = offline();
    let mut samples = Vec::new();
    let mut starts = Vec::new();
    let mut voices = Vec::new();
    let mut whooshes = Vec::new();
    let mut combinations = 0;
    let mut denials = 0;
    assert!(game.session.press_skill(q, 2));
    let duration = if game.target_type == 4 { 12100 } else { 3000 };
    for ms in 0..duration {
        if ms > 0 {
            game.session.advance(1.);
        }
        if ms == 64 {
            game.session.input("A", false);
        }
        if let Some((down, up, skill, accepted)) = follow {
            if ms == down {
                assert_eq!(
                    game.session.press_skill(SkillKey::new(14, 5, skill), 2),
                    accepted
                );
            } else if ms == up {
                game.session.input("A", false);
            }
        }
        for e in game.session.events() {
            match &e.kind {
                EventKind::Begin { variant: 2, .. } if e.skill == q => {
                    starts.push((e.cast, e.time))
                }
                EventKind::Voice { key, .. } => match key.as_str() {
                    "R_INFIGHTER_F_VO_STORM_FIST_VP2" => voices.push(e.cast),
                    "R_INFIGHTER_F_STORM_FIST_WHOOSH" => whooshes.push((e.cast, e.time)),
                    "INFIGHTER_F_HEAVENLY_COMBINATION_FINISH" => {
                        assert_eq!(e.skill.id, 304);
                        combinations += 1;
                    }
                    "INFIGHTER_F_STORM_FIST_FINISH" => panic!("normal finish leaked into VP2"),
                    _ => {}
                },
                EventKind::RejectCast { reason: "cooldown" } => denials += 1,
                EventKind::RejectCast { .. } | EventKind::UnresolvedVoice { .. } => panic!("{e:?}"),
                _ => {}
            }
        }
        game.consume(Some(&resources), Some(&engine));
        samples.extend(mix.by_ref().take(FRAMES_PER_MS));
    }
    let second = matches!(follow, Some((_, _, 308, true)));
    assert_eq!(starts.len(), if second { 2 } else { 1 });
    assert_eq!(voices.len(), starts.len());
    assert_eq!(whooshes.len(), starts.len() * 4);
    for (i, &(cast, begin)) in starts.iter().enumerate() {
        assert_eq!(voices[i], cast);
        let swipes = &whooshes[i * 4..i * 4 + 4];
        assert!(swipes.iter().all(|&(owner, _)| owner == cast));
        // VPAttack1 starts on frame 1. VPAttack2 has its first cue on frame 0.
        assert_eq!(swipes[0].1 == begin, i == 1, "{swipes:?}");
    }
    assert_eq!(
        combinations,
        i32::from(matches!(follow, Some((_, _, 304, true))))
    );
    assert_eq!(denials, i32::from(matches!(follow, Some((_, _, _, false)))));
    samples
}
