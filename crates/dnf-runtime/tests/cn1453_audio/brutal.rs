//! Split R uses three different ANI clips. Each cast can request only
//! its own line. XML leaves one slot on the second line explicitly empty.
//! The meter cannot certify the actor roll, starting cursor or clip gain.
use super::{Arc, EventKind, Media, Scenario, Session, SkillKey};
use serde_json::json;
use std::collections::BTreeSet;

const SKILL: SkillKey = SkillKey::new(14, 5, 311);

fn start(media: &Arc<Media>, seed: u32, vp: u32, ice: bool) -> Session {
    let mut scene = Scenario::new(SKILL, vp).unwrap();
    scene.inputs.clear();
    scene.options["seed"] = json!(seed);
    if ice {
        scene.options["targets"] = json!([{
            "body":"skasaTraining", "calibration":"cn7142", "id":"ice",
            "dx":100, "dir":1, "hp":11000
        }]);
    }
    Session::new(media.clone(), scene).unwrap()
}

fn press(session: &mut Session, vp: u32, down: f64, up: f64) -> bool {
    session.advance(down - session.world().now());
    let accepted = session.press_skill(SKILL, vp);
    session.advance(up - down);
    session.input("A", false);
    accepted
}

fn takes(session: &Session) -> Vec<&str> {
    session
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Voice { actual, .. } => {
                actual.strip_prefix("INFIGHTER_F_VO_BRUTAL_COMBINATION_")
            }
            EventKind::UnresolvedVoice { .. } | EventKind::Missing { .. } => panic!("{e:?}"),
            _ => None,
        })
        .collect()
}

#[test]
fn single_program_keeps_the_silent_middle_slot_and_the_final_actor() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut seen = BTreeSet::new();
    // Adjacent small seeds draw the same first actor. Include the demo seed.
    for seed in [0, 2, 7, 233, 1000, 20261220] {
        let mut session = start(&media, seed, 0, false);
        assert!(press(&mut session, 0, 0., 58.));
        session.advance(1750.);
        let actor = match takes(&session).as_slice() {
            ["01_A", "03_A"] => "A",
            ["01_B", "02_B", "03_B"] => "B",
            other => panic!("seed {seed}: {other:?}"),
        };
        seen.insert(actor);
    }
    assert_eq!(seen, BTreeSet::from(["A", "B"]));
}

#[test]
fn each_split_attack_owns_its_sweep_and_only_the_third_has_a_finisher() {
    // K152: despite the RR label the physical log contains three pairs.
    let media = Arc::new(Media::embedded().unwrap());
    let mut middle = BTreeSet::new();
    for seed in 0..16 {
        let mut session = start(&media, seed, 2, true);
        for (down, up) in [(0., 57.9247), (1281.2429, 1326.654), (2560.2039, 2606.4974)] {
            assert!(press(&mut session, 2, down, up));
        }
        session.advance(1500.);
        let lines = takes(&session);
        let mut starts = Vec::new();
        let mut effects = Vec::new();
        for event in session.events() {
            match &event.kind {
                EventKind::Begin { variant: 2, .. } if event.skill == SKILL => {
                    starts.push((event.cast, event.time))
                }
                EventKind::Voice { key, actual, .. } => {
                    if let Some(seq) = actual.strip_prefix("INFIGHTER_F_BRUTAL_COMBINATION_WHOOSH_")
                    {
                        effects.push((seq, event.cast, event.time));
                    } else if key == "INFIGHTER_F_BRUTAL_COMBINATION_FINISH" {
                        effects.push(("finish", event.cast, event.time));
                    } else if let Some(suffix) =
                        key.strip_prefix("RG_INFIGHTER_F_VO_BRUTAL_COMBINATION_")
                    {
                        assert_eq!(starts[suffix.parse::<usize>().unwrap() - 1].0, event.cast);
                    }
                }
                _ => {}
            }
        }
        assert_eq!((starts.len(), effects.len()), (3, 3));
        for (i, (tag, at)) in [("01", 212.), ("02", 108.), ("finish", 144.)]
            .into_iter()
            .enumerate()
        {
            let (actual, owner, time) = effects[i];
            assert_eq!((actual, owner), (tag, starts[i].0));
            assert!(
                (time - starts[i].1 - at).abs() <= 10.,
                "{effects:?} {starts:?}"
            );
        }
        assert!(matches!(lines.first(), Some(&"01_A" | &"01_B")));
        assert!(matches!(lines.last(), Some(&"03_A" | &"03_B")));
        assert!(matches!(lines.as_slice(), [_, _] | [_, "02_B", _]));
        middle.insert(lines.len());
    }
    assert_eq!(middle, BTreeSet::from([2, 3]));
}

#[test]
fn waiting_between_punches_never_fires_the_next_voice_on_a_timer() {
    let media = Arc::new(Media::embedded().unwrap());
    for inputs in [
        // K153B, K154 and K156. The last complete chain takes >13 seconds.
        vec![(0., 58.4648)],
        vec![(0., 65.2515), (7835.3655, 7897.4035)],
        vec![
            (0., 57.2409),
            (7336.9577, 7398.1749),
            (13912.8233, 13974.78),
        ],
    ] {
        let mut session = start(&media, 20261220, 2, false);
        for &(down, up) in &inputs {
            assert!(press(&mut session, 2, down, up));
        }
        session.advance(10500.);
        let mut markers = Vec::new();
        for e in session.events() {
            if let EventKind::Voice { key, .. } = &e.kind
                && matches!(
                    key.as_str(),
                    "R_INFIGHTER_F_BRUTAL_COMBINATION_WHOOSH"
                        | "INFIGHTER_F_BRUTAL_COMBINATION_FINISH"
                )
            {
                markers.push((e.time, key.ends_with("_FINISH")));
            }
        }
        assert_eq!(markers.len(), inputs.len());
        for (i, &(time, finisher)) in markers.iter().enumerate() {
            let relative = time - inputs[i].0;
            assert_eq!(finisher, i == 2);
            assert!(
                (relative - [212., 108., 144.][i]).abs() <= 10.,
                "{markers:?}"
            );
        }
        assert_eq!(
            takes(&session).iter().any(|v| v.starts_with("03_")),
            inputs.len() == 3
        );
    }
}

#[test]
fn expired_second_input_cannot_play_a_sweep_or_steal_the_next_sequence_step() {
    // K155 Rlate. The real second key had only background-level peaks.
    // The reset below separates missed-trigger and cursor-advance errors.
    let media = Arc::new(Media::embedded().unwrap());
    let mut session = start(&media, 20261220, 2, false);
    assert!(press(&mut session, 2, 0., 56.595));
    session.advance(1500.);
    let sweeps = |s: &Session| {
        s.events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { actual, .. } => actual
                    .strip_prefix("INFIGHTER_F_BRUTAL_COMBINATION_WHOOSH_")
                    .map(str::to_owned),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(sweeps(&session), ["01"]);
    session.drain_events();
    assert!(!press(&mut session, 2, 8258.8296, 8320.5833));
    session.advance(1500.);
    assert!(!session.events().iter().any(|e| matches!(
        e.kind,
        EventKind::Voice { .. } | EventKind::VoiceStop { .. } | EventKind::UnresolvedVoice { .. }
    )));
    session.refresh_cooldowns();
    assert!(press(&mut session, 2, 10000., 10060.));
    session.advance(1000.);
    assert_eq!(sweeps(&session), ["02"]);
}
