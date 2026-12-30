//! K08a-YG1100. Two real key-down stamps were 1122.7113 ms apart.
//! Feed the nearest millisecond on the offline consumer's clock.
use super::{EventKind, FRAMES_PER_MS, Practice, SkillKey, fixture, offline};
use serde_json::Value;

pub(super) fn input(game: &mut Practice, ms: usize) {
    match ms {
        1123 => {
            assert_eq!(game.session.world().active().unwrap().skill(), 315);
            assert!(game.session.press_skill(SkillKey::new(14, 5, 302), 0));
        }
        1184 => {
            game.session.input("A", false);
        }
        _ => {}
    }
}

#[test]
fn infighter_audio_early_and_late_empty_handoffs_keep_the_awakening_tail() {
    let Some(mut game) = fixture() else { return };
    game.target_type = 4;
    // K78 YG850 and K80 YG950. The native keyboard runs did not change
    // VP. Test the base Hurricane program, without assigning a VP receipt
    // to either key recording. Keep a Y-only, same-seed negative control.
    let control = empty_link(&mut game, None);
    let early = empty_link(&mut game, Some((850, 918, false)));
    let late = empty_link(&mut game, Some((950, 1013, true)));
    assert!(control == early, "rejected G changed the Y mix");
    assert!(control[..940 * FRAMES_PER_MS] == late[..940 * FRAMES_PER_MS]);
    let tail = 2650 * FRAMES_PER_MS..2850 * FRAMES_PER_MS;
    assert!(control[tail.clone()] != late[tail], "missing G tail");
}

fn empty_link(game: &mut Practice, follow: Option<(usize, usize, bool)>) -> Vec<[f32; 2]> {
    game.enter(SkillKey::new(14, 5, 315), 0, false).unwrap();
    game.session.advance(39_100.);
    // Discard the natural gauge transition. Its audio was covered separately.
    game.consume(None, None);
    assert!(game.session.world().flag("infighterAggressive"));
    let start = game.session.world().now();
    let resources = game.resources.clone();
    let (engine, mut mix) = offline();
    let mut frames = Vec::new();
    let mut voices = Vec::new();
    let mut stops = Vec::new();
    let mut starts = Vec::new();
    assert!(game.session.press_skill(SkillKey::new(14, 5, 315), 0));
    let original = game.session.world().active().unwrap().origin.cast;
    for ms in 0..4200 {
        if ms != 0 {
            game.session.advance(1.);
        }
        if ms == 64 {
            game.session.input("A", false);
        }
        if let Some((down, up, accepted)) = follow {
            if ms == down {
                assert_eq!(game.session.world().active().unwrap().skill(), 315);
                let ok = game.session.press_skill(SkillKey::new(14, 5, 302), 0);
                assert_eq!(ok, accepted);
            } else if ms == up {
                game.session.input("A", false);
            }
        }
        for e in game.session.events() {
            match &e.kind {
                EventKind::Begin { .. } => starts.push(e.skill.id),
                EventKind::Accept { .. } | EventKind::UnresolvedVoice { .. } => panic!("{e:?}"),
                EventKind::Voice { key, .. } => {
                    assert_eq!(e.cast == original, e.skill.id == 315);
                    voices.push((e.time - start, e.entity, key.clone()));
                }
                EventKind::VoiceStop { actual } => {
                    assert_ne!(e.cast, original);
                    stops.push(*actual);
                }
                _ => {}
            }
        }
        game.consume(Some(&resources), Some(&engine));
        frames.extend(mix.by_ref().take(FRAMES_PER_MS));
    }
    let linked = matches!(follow, Some((_, _, true)));
    assert_eq!(starts, if linked { vec![315, 302] } else { vec![315] });
    let count = |tag: &str| voices.iter().filter(|(_, _, k)| k == tag).count();
    assert_eq!(count("R_INFIGHTER_F_ACCEL_DRIVE_SHOT"), 3);
    for tag in [
        "RG_INFIGHTER_F_VO_TENSION_ACCEL_DRIVE_02",
        "INFIGHTER_F_ACCEL_DRIVE_FINISH",
    ] {
        assert_eq!(count(tag), 1);
        let (time, entity, _) = voices.iter().find(|(_, _, k)| k == tag).unwrap();
        // Without a handoff the body owns VO_02. An accepted G moves
        // the remaining Y body cues to a detached track. The finish
        // effect comes from its own object in both cases.
        assert_eq!(*entity != 0, linked || tag.ends_with("_FINISH"));
        assert!((time - 1293.).abs() <= 10., "{time} {tag}");
    }
    assert_eq!(
        count("INFIGHTER_F_HURRICANE_ROLL_FINISH"),
        usize::from(linked)
    );
    assert_eq!(stops.len(), usize::from(linked));
    if linked {
        assert_eq!(stops[0], "INFIGHTER_F_HURRICANE_ROLL_WHIRL");
    }
    assert!(frames.ends_with(&[[0.; 2]; 480]));
    frames
}

pub(super) fn check(requests: &[Value], starts: &[(f64, u32)]) {
    let [(_, 315), (handoff, 302)] = starts else {
        panic!("unexpected casts {starts:?}")
    };
    let events: Vec<_> = requests
        .iter()
        .filter(|r| r["started"] == true && r["event"]["skill"]["id"] == 315)
        .map(|r| &r["event"])
        .collect();
    let shots: Vec<_> = events
        .iter()
        .filter(|e| e["key"] == "R_INFIGHTER_F_ACCEL_DRIVE_SHOT")
        .collect();
    assert_eq!(shots.len(), 3);
    let cast = &shots[0]["cast"];
    for (i, e) in shots.iter().enumerate() {
        assert_eq!(
            e["actual"],
            format!("INFIGHTER_F_ACCEL_DRIVE_SHOT_0{}", i + 1)
        );
        assert_eq!(&e["cast"], cast);
        assert!(e["time"].as_f64().unwrap() < *handoff);
    }
    let once = |tag: &str| {
        let found: Vec<_> = events.iter().filter(|e| e["key"] == tag).collect();
        assert_eq!(found.len(), 1, "{tag}");
        let e = found[0];
        assert_eq!(&e["cast"], cast);
        assert_ne!(e["entity"], 0);
        assert!(e["time"].as_f64().unwrap() > *handoff);
        e
    };
    // The ACT overrides the blank first frame. Its frame 1 starts FINISH
    // and opens the hitbox while the separate voice object keeps its ANI.
    let finish = once("INFIGHTER_F_ACCEL_DRIVE_FINISH");
    let voice = once("RG_INFIGHTER_F_VO_TENSION_ACCEL_DRIVE_02");
    let finish_ms = finish["time"].as_f64().unwrap();
    assert_ne!(finish["entity"], voice["entity"]);
    // Both owners now share the body's frame-19 marker. The object
    // chooses its own sound and contact cadence after registration.
    assert!((finish_ms - voice["time"].as_f64().unwrap()).abs() <= 10.);
    let hits: Vec<_> = events
        .iter()
        .filter(|e| e["key"] == "R_INFIGHTER_F_PUNCH_HIT_XL")
        .collect();
    assert_eq!(hits.len(), 3);
    for (i, hit) in hits.iter().enumerate() {
        assert_eq!(hit["entity"], finish["entity"]);
        assert_eq!(&hit["cast"], cast);
        let elapsed = hit["time"].as_f64().unwrap() - finish_ms;
        assert!((elapsed - 100. * i as f64).abs() <= 10., "{elapsed}");
    }
    assert!(requests.iter().any(|r| {
        r["started"] == true
            && r["event"]["skill"]["id"] == 302
            && r["event"]["time"].as_f64().unwrap() < finish_ms
    }));
}
