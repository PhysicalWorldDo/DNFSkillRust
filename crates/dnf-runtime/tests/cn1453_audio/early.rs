//! Non-awakening clips with named sound offsets. On a failed grab the
//! attack ANI is absent, so neither of its actor markers may fire.
use super::*;
use serde_json::json;
use std::collections::BTreeSet;

// Adjacent small seeds all land in the first Uppercut slot on draw one.
const SEEDS: [u32; 5] = [0, 256, 768, 1280, 20_261_220];

fn perform(media: &Arc<Media>, id: u32, seed: u32, mode: &str) -> Session {
    let mut scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
    scene.options["seed"] = json!(seed);
    if mode == "empty" {
        scene.options["targets"] = json!([]);
        if id == 294 {
            scene.options["passives"] = json!({"314":0});
        }
    } else {
        scene.options["targets"][0]["mode"] = json!(mode);
    }
    let mut s = Session::new(Arc::clone(media), scene).unwrap();
    s.play_to(1600.);
    assert!(s.report().missing.is_empty() && s.report().refused.is_empty());
    s
}

fn actor_lines(s: &Session) -> Vec<(&str, &str, f64)> {
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Voice { key, actual, .. } if key.contains("_VO_") => {
                Some((key.as_str(), actual.as_str(), e.time))
            }
            _ => None,
        })
        .collect()
}

fn cue_times(s: &Session, group: &str) -> Vec<f64> {
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Voice { key, .. } if key == group => Some(e.time),
            _ => None,
        })
        .collect()
}

fn check_actor_gain(s: &Session, prefix: &str, effect: &str, expected: usize) {
    let gains = |start: &str| {
        s.events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { actual, gain, .. } if actual.starts_with(start) => Some(*gain),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let fx = gains(effect);
    assert_eq!(fx.len(), 1);
    assert_eq!(gains(prefix), vec![fx[0]; expected]);
}

#[test]
fn named_punch_offsets_share_the_ani_frame_even_on_a_miss() {
    let media = Arc::new(Media::embedded().unwrap());
    for (id, actor, swing) in [
        (287, "R_INFIGHTER_F_VO_UPPERCUT", "R_INFIGHTER_F_PUNCH_02"),
        (
            290,
            "R_INFIGHTER_F_VO_SCREW_STRAIGHT",
            "R_INFIGHTER_F_SCREW_STRAIGHT",
        ),
        (294, "R_INFIGHTER_F_VO_BODY_BLOW", "R_INFIGHTER_F_BODY_BLOW"),
    ] {
        for mode in ["lock", "empty"] {
            let mut draws = BTreeSet::new();
            for seed in SEEDS {
                let s = perform(&media, id, seed, mode);
                let lines = actor_lines(&s);
                let swings = cue_times(&s, swing);
                assert_eq!(swings.len(), 1, "{id} {mode}");
                if id == 290 {
                    // AIR192, K197 and K200 clean misses with both lines.
                    check_actor_gain(
                        &s,
                        "INFIGHTER_F_VO_SCREW_STRAIGHT_",
                        "INFIGHTER_F_SCREW_STRAIGHT_",
                        1,
                    );
                }
                match lines.as_slice() {
                    // The empty XML item has weight 50 for Uppercut.
                    [] if id == 287 => draws.insert(None),
                    [(key, actual, at)] => {
                        assert_eq!(*key, actor);
                        assert_eq!(swings, [*at]);
                        draws.insert(Some(actual.to_string()))
                    }
                    _ => panic!("{id} {mode} {lines:?}"),
                };
            }
            assert_eq!(draws.len(), 2 + usize::from(id == 287), "{id} {mode}");
        }
    }
}

#[test]
fn grabbed_actor_program_keeps_its_silent_second_slot_and_omits_both_on_failure() {
    let media = Arc::new(Media::embedded().unwrap());
    for mode in ["ungrabbable", "empty"] {
        let s = perform(&media, 291, 0, mode);
        assert!(actor_lines(&s).is_empty());
        assert_eq!(sound_keys(&s), ["INFIGHTER_F_GRAB_BLOW_GRAB"]);
    }
    let mut programs = BTreeSet::new();
    for seed in SEEDS {
        let s = perform(&media, 291, seed, "mobile");
        let lines = actor_lines(&s);
        match lines.as_slice() {
            [(_, "INFIGHTER_F_VO_GRAB_BLOW_01_A", _)] => {
                programs.insert('A');
            }
            [
                (_, "INFIGHTER_F_VO_GRAB_BLOW_01_B", _),
                ("RG_INFIGHTER_F_VO_GRAB_BLOW_02", "INFIGHTER_F_VO_GRAB_BLOW_02_B", t),
            ] => {
                programs.insert('B');
                assert_eq!(cue_times(&s, "INFIGHTER_F_GRAB_BLOW_THROW"), [*t]);
            }
            _ => panic!("seed {seed}, unexpected GrabBlow lines {lines:?}"),
        }
        assert_eq!(lines[0].0, "RG_INFIGHTER_F_VO_GRAB_BLOW_01");
        assert!(lines[0].2 < cue_times(&s, "INFIGHTER_F_GRAB_BLOW_UPPER")[0]);
        assert_eq!(cue_times(&s, "INFIGHTER_F_GRAB_BLOW_THROW").len(), 1);
    }
    assert_eq!(programs, BTreeSet::from(['A', 'B']));
}

#[test]
fn gorgeous_combination_pairs_the_finish_with_its_own_actor() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut programs = BTreeSet::new();
    for seed in SEEDS {
        for mode in ["lock", "empty"] {
            let s = perform(&media, 292, seed, mode);
            let lines = actor_lines(&s);
            assert_eq!(lines.len(), 2, "seed {seed}, {mode}");
            // K204: tap and forward favour A, held input also covers B.
            // Both actor lines use the same route even with no contact.
            check_actor_gain(
                &s,
                "INFIGHTER_F_VO_GORGEOUS_COMBINATION_",
                "INFIGHTER_F_GORGEOUS_COMBINATION_PUNCH",
                2,
            );
            assert_eq!(lines[0].0, "RG_INFIGHTER_F_VO_GORGEOUS_COMBINATION_01");
            assert_eq!(lines[1].0, "RG_INFIGHTER_F_VO_GORGEOUS_COMBINATION_02");
            let which = lines[0].1.chars().last().unwrap();
            assert!(lines[1].1.ends_with(which));
            programs.insert(which);
            assert!(lines[0].2 < cue_times(&s, "INFIGHTER_F_GORGEOUS_COMBINATION_PUNCH")[0]);
            let swings = cue_times(&s, "R_INFIGHTER_F_GORGEOUS_COMBINATION_SWING");
            assert_eq!(swings.len(), 2);
            assert_eq!(lines[1].2, swings[1]);
        }
    }
    assert_eq!(programs, BTreeSet::from(['A', 'B']));
}

#[test]
fn no_body_blow_voice_or_swing_when_the_awakened_shortcut_is_disabled() {
    // K197-bodyS stays unavailable. K198 with the bag shows the cooldown
    // and plays the same attack tested by named_punch_offsets above.
    let media = Arc::new(Media::embedded().unwrap());
    for targets in [
        json!([]),
        json!([{"dx":401}]),
        json!([{"dx":65,"mode":"immune"}]),
    ] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 294), 0).unwrap();
        scene.options["targets"] = targets;
        let mut s = Session::new(Arc::clone(&media), scene).unwrap();
        let mp = s.world().actor().mp;
        s.play_to(580.);
        assert_eq!(s.report().refused.as_slice(), &[(0., "noTarget".into())]);
        assert!(s.report().begin.is_empty() && s.report().contacts.is_empty());
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(294), 0.);
        assert!(actor_lines(&s).is_empty());
        assert!(cue_times(&s, "R_INFIGHTER_F_BODY_BLOW").is_empty());
    }
}

#[test]
fn weaving_waits_for_the_second_pose_and_uses_its_own_sound_sequence() {
    // K199-wPre088/126/174/245/311/359 separate the two input boundaries.
    // A second cluster of meter peaks supports a second motion. The exact
    // sequence step below follows the two independent XML groups.
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 288);
    let stationary = "INFIGHTER_F_WEAVING_01_1";
    let moving = "INFIGHTER_F_WEAVING_02_1";
    for (at, first_x, next_x, next) in [
        (86., false, false, None),
        (130., false, false, Some("INFIGHTER_F_WEAVING_01_2")),
        (187., false, false, Some("INFIGHTER_F_WEAVING_01_2")),
        (241., false, false, Some("INFIGHTER_F_WEAVING_01_2")),
        (328., false, false, Some("INFIGHTER_F_WEAVING_01_2")),
        (365., false, false, None),
        // wPushForward, wPushShort and wPushTwice switch or retain
        // horizontal movement at the NextWeaving marker.
        (187., false, true, Some(moving)),
        (204., true, false, Some(stationary)),
        (187., true, true, Some("INFIGHTER_F_WEAVING_02_2")),
    ] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["targets"] = json!([]);
        scene.options["stepMs"] = json!(4);
        let mut s = Session::new(Arc::clone(&media), scene).unwrap();
        assert!(s.select(key, 0));
        s.input("right", first_x);
        assert!(s.press_skill(key, 0));
        s.input("A", false);
        s.advance(at);
        s.input("right", next_x);
        assert_eq!(s.press_skill(key, 0), next.is_some(), "at {at}");
        s.input("A", false);
        s.advance(770. - at);
        let lines = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { key, actual, .. }
                    if key.starts_with("R_INFIGHTER_F_WEAVING_") =>
                {
                    Some((e.time, actual.as_str()))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            lines.len(),
            1 + usize::from(next.is_some()),
            "{at}: {lines:?}"
        );
        assert_eq!(lines[0], (0., if first_x { moving } else { stationary }));
        if let Some(tag) = next {
            assert_eq!(lines[1].1, tag);
            let handoff = if first_x { 240. } else { 300. };
            assert!(
                (lines[1].0 - at.max(handoff)).abs() <= 10.,
                "{at}: {lines:?}"
            );
        }
        assert!(s.report().contacts.is_empty());
    }
}

#[test]
fn weaving_and_gorgeous_combination_drop_only_unplayed_cues_on_handoff() {
    // K204/K205 swipeD: D then A cuts off the third attack. In cancelD
    // the keys are reversed and the finish is still present.
    let media = Arc::new(Media::embedded().unwrap());
    let weave = SkillKey::new(14, 5, 288);
    let combination = SkillKey::new(14, 5, 292);
    for (first, second, hit, at) in [
        (combination, weave, false, 245.),
        (combination, weave, true, 239.),
        (weave, combination, false, 94.),
        (weave, combination, true, 86.),
    ] {
        let mut scene = Scenario::new(first, 0).unwrap();
        scene.options["stepMs"] = json!(4);
        if !hit {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(Arc::clone(&media), scene).unwrap();
        assert!(s.press_skill(first, 0));
        s.input("A", false);
        s.advance(at);
        let clock = s.world().now();
        assert!((clock - at).abs() <= 4.);
        assert!(s.press_skill(second, 0));
        s.input("A", false);
        s.advance(920.);
        let full = first == weave;
        let onset = if full { clock } else { 0. };
        let weaving = if full { 0. } else { clock };
        assert_eq!(cue_times(&s, "R_INFIGHTER_F_WEAVING_01"), [weaving]);
        let lines = actor_lines(&s);
        let sweeps = cue_times(&s, "R_INFIGHTER_F_GORGEOUS_COMBINATION_SWING");
        assert_eq!(sweeps.len(), 1 + usize::from(full));
        assert_eq!(lines.len(), sweeps.len());
        assert_eq!(lines[0].0, "RG_INFIGHTER_F_VO_GORGEOUS_COMBINATION_01");
        assert_eq!(lines[0].2, onset);
        if full {
            assert_eq!(lines[1].0, "RG_INFIGHTER_F_VO_GORGEOUS_COMBINATION_02");
            assert_eq!(lines[1].2, sweeps[1]);
        } else {
            assert!(sweeps[0] < clock);
        }
        let hits = cue_times(&s, "R_INFIGHTER_F_GORGEOUS_COMBINATION_SWING_HIT");
        assert_eq!(hits.len(), if hit { 1 + sweeps.len() } else { 0 });
    }
}
