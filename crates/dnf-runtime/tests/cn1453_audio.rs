use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::{media::Library, world::EventKind};
use std::sync::Arc;

#[path = "cn1453_audio/brutal.rs"]
mod brutal;
#[path = "cn1453_audio/cooldown.rs"]
mod cooldown;
#[path = "cn1453_audio/early.rs"]
mod early;
#[path = "cn1453_audio/pugnus.rs"]
mod pugnus;
#[path = "cn1453_audio/special.rs"]
mod special;

fn play(media: &Arc<Media>, id: u32, variant: u32) -> Session {
    let mut session = Session::new(
        Arc::clone(media),
        Scenario::new(SkillKey::new(14, 5, id), variant).unwrap(),
    )
    .unwrap();
    session.play_to(session.scene().until);
    assert!(session.report().missing.is_empty());
    session
}

#[test]
fn infighter_accel_drive_orders_and_restarts_its_three_shots() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut session = play(&media, 315, 0);
    let check = |session: &Session| {
        let shots = session
            .events()
            .iter()
            .filter_map(|event| match &event.kind {
                EventKind::Voice { key, actual, .. } if key == "R_INFIGHTER_F_ACCEL_DRIVE_SHOT" => {
                    actual.strip_prefix("INFIGHTER_F_ACCEL_DRIVE_SHOT_")
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(shots, ["01", "02", "03"], "{:?}", session.report().voices);
    };
    check(&session);
    assert!(session.events().iter().any(|event| {
        matches!(&event.kind, EventKind::Voice { key, duplicate_limit: Some(2), .. }
            if key == "R_INFIGHTER_F_PUNCH_HIT_XL")
    }));
    session.reset();
    session.play_to(session.scene().until);
    check(&session);
}

#[test]
fn infighter_cue_cycles_ignore_weights_without_changing_ordinary_weighted_groups() {
    let media = Media::embedded().unwrap();
    let cue = |name, roll| media.sound(name, roll).unwrap().keys;
    for (index, expected) in [1, 2, 3, 1, 2].into_iter().enumerate() {
        assert_eq!(
            cue("R_INFIGHTER_F_ACCEL_DRIVE_SHOT", index as u32),
            [format!("INFIGHTER_F_ACCEL_DRIVE_SHOT_{expected:02}")]
        );
    }
    assert_eq!(cue("R_INFIGHTER_F_TENSION", 19), ["INFIGHTER_F_TENSION_01"]);
    assert_eq!(cue("R_INFIGHTER_F_TENSION", 20), ["INFIGHTER_F_TENSION_02"]);
    assert!(cue("R_INFIGHTER_F_VO_VIOLENT_CRUSH_02", 50).is_empty());
}

#[test]
fn violent_crush_voice_shares_the_strike_gain_and_the_effect_cursor_survives_a_vp_change() {
    // MISS68 x00 -> x01. VP2 uses only the second body. R_..._02
    // includes a 50% silent choice, so never require it on every cast.
    // This checks the Rust cursor policy. Native VP restore resets gauge
    // state and the meter cannot establish whether it resets the cursor.
    let key = SkillKey::new(14, 5, 309);
    let mut scene = Scenario::new(key, 2).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = serde_json::json!([]);
    let mut s = Session::new(Arc::new(Media::embedded().unwrap()), scene).unwrap();
    assert!(s.press_skill(key, 2));
    s.advance(15_004.);
    s.refresh_cooldowns();
    assert!(s.press_skill(key, 0));
    s.advance(1700.);
    let mut hits = Vec::new();
    let mut voices = Vec::new();
    for e in s.events() {
        if let EventKind::Voice {
            key, actual, gain, ..
        } = &e.kind
        {
            if key == "R_INFIGHTER_F_VIOLENT_CRUSH" {
                hits.push((actual.as_str(), e.time, *gain));
            } else if key.starts_with("R_INFIGHTER_F_VO_VIOLENT_CRUSH_") {
                voices.push((key.as_str(), e.time, *gain));
            }
        }
    }
    assert_eq!(
        hits.iter().map(|h| h.0).collect::<Vec<_>>(),
        [
            "INFIGHTER_F_VIOLENT_CRUSH_01",
            "INFIGHTER_F_VIOLENT_CRUSH_02",
            "INFIGHTER_F_VIOLENT_CRUSH_01"
        ]
    );
    assert!(voices.contains(&("R_INFIGHTER_F_VO_VIOLENT_CRUSH_01", hits[1].1, hits[1].2)));
    for (_, at, gain) in voices {
        assert!(hits.iter().any(|h| h.1 == at && h.2 == gain));
    }
}

#[test]
fn infighter_screen_impacts_keep_their_original_stereo_image() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 1).unwrap();
    scene.options["x"] = 970.into();
    let mut session = Session::new(media, scene).unwrap();
    session.play_to(session.scene().until);
    let impact = "INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH_IMPACT";
    let pans = session
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Voice { actual, pan, .. } => Some((actual.as_str(), *pan)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(pans.contains(&(impact, 0.)), "{pans:?}");
    assert!(
        pans.iter().any(|(key, pan)| *key != impact && *pan != 0.),
        "{pans:?}"
    );
}

#[test]
fn violent_crush_vp1_reports_unmapped_ani_groups_without_playing_guessed_files() {
    let media = Arc::new(Media::embedded().unwrap());
    for vp in 0..=2 {
        let s = play(&media, 309, vp);
        let report = s.report();
        let saved = serde_json::to_value(&report).unwrap();
        if vp != 1 {
            assert!(report.unresolved_voices.is_empty());
            assert!(saved.get("unresolved_voices").is_none());
            continue;
        }
        let unbound = &report.unresolved_voices;
        assert_eq!(unbound.len(), 2);
        assert!(unbound[0].0 < unbound[1].0);
        for (index, companion) in [
            "INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH_READY",
            "INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH_IMPACT",
        ]
        .into_iter()
        .enumerate()
        {
            let (time, key, tag, reason) = &unbound[index];
            let leaf = format!("INFIGHTER_F_VO_TENSION_VIOLENT_CRUSH_VP1_{:02}", index + 1);
            assert_eq!(*key, format!("RG_{leaf}"));
            assert_eq!(tag, key);
            assert!(reason.contains("audio.xml"));
            assert_eq!(saved["unresolved_voices"][index][1], *key);
            assert!(media.sound(&leaf, 0).unwrap().file.is_some());
            assert!(!report.voices.iter().any(|(_, actual)| actual == &leaf));
            assert!(
                report
                    .voices
                    .iter()
                    .any(|(t, actual)| t == time && actual == companion)
            );
        }
    }
}

fn sound_keys(s: &Session) -> Vec<&str> {
    s.events()
        .iter()
        .filter_map(|event| match &event.kind {
            EventKind::Voice { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn infighter_character_voice_gain_follows_only_opted_in_clip_routes() {
    let media = Arc::new(Media::embedded().unwrap());
    for tag in [
        "PW_BLESSCOURAGE",
        "PW_BLOOMING_FLAME_01",
        "PW_ROSARY_SHOOTING_01",
    ] {
        let cue = media.sound(tag, 0).unwrap();
        assert!(cue.voice && !cue.mix_with_effects, "{tag}");
    }
    for (skill, vp, voice_prefix, effect) in [
        (302, 0, "VO_HURRICANE_ROLL_", "HURRICANE_ROLL_FINISH"),
        (302, 1, "VO_HURRICANE_ROLL_", "HURRICANE_ROLL_FINISH"),
        (303, 0, "VO_HOLLOW_BACK_", "HOLLOW_BACK_READY"),
        (303, 1, "VO_HOLLOW_BACK_", "HOLLOW_BACK_READY"),
        (303, 2, "VO_HOLLOW_BACK_", "HOLLOW_BACK_READY"),
        (
            304,
            0,
            "VO_HAVENLY_COMBINATION_ATK_",
            "HEAVENLY_COMBINATION_FINISH",
        ),
        (305, 2, "VO_GIGANTIC_CANNON_", "GIGANTIC_CANNON_READY"),
        (308, 0, "VO_STORM_FIST_", "STORM_FIST_FINISH"),
        (308, 1, "VO_STORM_FIST_", "STORM_FIST_FINISH"),
        (311, 0, "VO_BRUTAL_COMBINATION_", "BRUTAL_COMBINATION_JUMP"),
        (
            311,
            1,
            "VO_BRUTAL_COMBINATION_",
            "BRUTAL_COMBINATION_WHOOSH_",
        ),
        (311, 2, "VO_BRUTAL_COMBINATION_", "BRUTAL_COMBINATION_JUMP"),
        (312, 0, "VO_FATAL_IMPACT_", "FATAL_IMPACT_DOWN"),
        (312, 1, "VO_FATAL_IMPACT_", "FATAL_IMPACT_DOWN"),
        (312, 2, "VO_FATAL_IMPACT_", "FATAL_IMPACT_UP_L"),
        (315, 0, "VO_TENSION_ACCEL_DRIVE_01_", "ACCEL_DRIVE_CAST"),
    ] {
        let s = play(&media, skill, vp);
        let gains = |prefix: &str| {
            let prefix = format!("INFIGHTER_F_{prefix}");
            s.events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Voice { actual, gain, .. } if actual.starts_with(&prefix) => {
                        Some(*gain)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let voices = gains(voice_prefix);
        assert!(!voices.is_empty(), "{skill}/{vp}");
        let reference = gains(effect);
        assert_eq!(reference.len(), 1);
        assert!(voices.iter().all(|g| *g == reference[0]), "{skill}/{vp}");
        if skill == 315 {
            assert_eq!(gains("VO_TENSION_ACCEL_DRIVE_02_"), [0.32]);
            assert_eq!(gains("PUNCH_HIT_XL_"), [0.10; 3]);
        }
    }
    let s = play(&media, 316, 0);
    let mut lines = Vec::new();
    let mut program = None;
    for event in s.events() {
        let EventKind::Voice { actual, gain, .. } = &event.kind else {
            continue;
        };
        if let Some(take) = actual.strip_prefix("INFIGHTER_F_VO_TENSION_PUGNUS_VOLUNTATIS_") {
            let (line, _) = take.split_once('_').unwrap();
            let branch = take.rsplit('_').next().unwrap();
            assert_eq!(*program.get_or_insert(branch), branch);
            lines.push((line, *gain));
        }
    }
    // Separate the opening from the three interior voice windows. The
    // FINISH effect masks line 04 if the last two windows are combined.
    assert_eq!(
        lines,
        [("01", 0.32), ("02", 0.18), ("03", 0.18), ("04", 0.18)]
    );
}

#[test]
fn infighter_offset_markers_play_alongside_the_body_ani_without_leaking_to_other_variants() {
    let media = Arc::new(Media::embedded().unwrap());
    for vp in 0..=2 {
        let hurricane = play(&media, 302, vp);
        let keys = sound_keys(&hurricane);
        if vp == 2 {
            assert!(
                keys.contains(&"R_INFIGHTER_F_VO_HURRICANE_ROLL_VP2_01"),
                "{keys:?}"
            );
            assert!(
                keys.contains(&"R_INFIGHTER_F_VO_HURRICANE_ROLL_VP2_02"),
                "{keys:?}"
            );
            let mut last_whoosh = None;
            let mut finish = None;
            for event in hurricane.events() {
                if let EventKind::Voice { key, gain, .. } = &event.kind {
                    match key.as_str() {
                        "R_INFIGHTER_F_HURRICANE_ROLL_WHOOSH" => {
                            last_whoosh = Some((event.time, *gain));
                        }
                        "R_INFIGHTER_F_VO_HURRICANE_ROLL_VP2_02" => {
                            finish = Some((event.time, *gain));
                        }
                        _ => {}
                    }
                }
            }
            assert_eq!(finish.unwrap(), last_whoosh.unwrap());
            assert!(!keys.contains(&"INFIGHTER_F_HURRICANE_ROLL_WHIRL"));
        } else {
            assert!(
                keys.contains(&"INFIGHTER_F_HURRICANE_ROLL_WHIRL"),
                "{keys:?}"
            );
            assert!(
                keys.contains(&"RG_INFIGHTER_F_VO_HURRICANE_ROLL_02"),
                "{keys:?}"
            );
            assert!(!keys.iter().any(|k| k.contains("HURRICANE_ROLL_VP2")));
        }

        let dash = play(&media, 303, vp);
        let keys = sound_keys(&dash);
        assert!(
            keys.contains(&"RG_INFIGHTER_F_VO_HOLLOW_BACK_01"),
            "{keys:?}"
        );
        assert!(!keys.iter().any(|k| k.contains("HURRICANE")));

        let storm = play(&media, 308, vp);
        let keys = sound_keys(&storm);
        if vp == 2 {
            assert!(
                keys.contains(&"R_INFIGHTER_F_VO_STORM_FIST_VP2"),
                "{keys:?}"
            );
            assert!(!keys.contains(&"RG_INFIGHTER_F_VO_STORM_FIST_01"));
        } else {
            assert!(
                keys.contains(&"RG_INFIGHTER_F_VO_STORM_FIST_01"),
                "{keys:?}"
            );
            assert!(
                keys.contains(&"RG_INFIGHTER_F_VO_STORM_FIST_02"),
                "{keys:?}"
            );
        }

        let fatal = play(&media, 312, vp);
        let keys = sound_keys(&fatal);
        for effect in [
            "INFIGHTER_F_FATAL_IMPACT_DOWN",
            "INFIGHTER_F_FATAL_IMPACT_UP",
        ] {
            assert_eq!(
                keys.iter().filter(|&&k| k == effect).count(),
                usize::from(vp != 2),
                "{keys:?}"
            );
        }
        assert_eq!(keys.contains(&"INFIGHTER_F_FATAL_IMPACT_UP_L"), vp == 2);
    }
}

#[test]
fn infighter_released_hollow_back_starts_one_line_at_dash() {
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 303);
    let released = "R_INFIGHTER_F_VO_TENSION_HOLLOW_BACK";
    for vp in 0..=2 {
        let normal = play(&media, 303, vp);
        assert!(!sound_keys(&normal).contains(&released));
        let mut session = play(&media, 315, 0);
        assert!(session.world().flag("infighterAggressive"));
        assert!(session.press_skill(key, vp));
        session.advance(1900.);
        let mut dash = None;
        let mut voices = Vec::new();
        for event in session.events().iter().filter(|e| e.skill == key) {
            match &event.kind {
                EventKind::Voice { key, .. } if key == "INFIGHTER_F_HOLLOW_BACK_DASH" => {
                    dash = Some(event.time);
                }
                EventKind::Voice { key, gain, .. } if key.contains("_VO_") => {
                    assert_eq!(*gain, 0.18);
                    voices.push((key.as_str(), event.time));
                }
                _ => {}
            }
        }
        assert_eq!(voices, [(released, dash.unwrap())], "VP{vp}");
    }
}

#[test]
fn infighter_released_combo_routes_each_line_to_its_swing_gain() {
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 304);
    for vp in 0..=2 {
        let mut session = play(&media, 315, 0);
        assert!(session.world().flag("infighterAggressive"));
        assert!(session.press_skill(key, vp));
        session.advance(1700.);
        let mut swings = Vec::new();
        let mut lines = Vec::new();
        for event in session.events().iter().filter(|e| e.skill == key) {
            let EventKind::Voice {
                key, actual, gain, ..
            } = &event.kind
            else {
                continue;
            };
            if key.contains("_VO_") {
                let slot = lines.len() + 1;
                let group = format!("INFIGHTER_F_VO_TENSION_HAVENLY_COMBINATION_{slot}ATK");
                assert_eq!(key, &format!("R_{group}"));
                assert!(actual.starts_with(&format!("{group}_01_")));
                lines.push((event.time, *gain));
            } else if matches!(
                key.as_str(),
                "R_INFIGHTER_F_HEAVENLY_COMBINATION_WHOOSH"
                    | "INFIGHTER_F_HEAVENLY_COMBINATION_FINISH"
            ) {
                swings.push((event.time, *gain));
            }
        }
        assert_eq!(lines.len(), 3);
        assert_eq!(lines, swings, "VP{vp}");
    }
}

#[test]
fn infighter_heavenly_combo_keeps_one_voice_program_for_all_three_strikes() {
    let media = Arc::new(Media::embedded().unwrap());
    for vp in 0..=2 {
        let s = play(&media, 304, vp);
        let voice: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { actual, .. } => {
                    actual.strip_prefix("INFIGHTER_F_VO_HAVENLY_COMBINATION_ATK_")
                }
                _ => None,
            })
            .collect();
        assert!(
            voice == ["01_A", "02_A", "03_A"] || voice == ["01_B", "02_B", "03_B"],
            "vp {vp}: {voice:?}"
        );
    }
}

#[test]
fn hurricane_stops_only_its_own_live_wind_on_uppercut_or_escape() {
    let media = Arc::new(Media::embedded().unwrap());
    let key = SkillKey::new(14, 5, 302);
    let wind = "INFIGHTER_F_HURRICANE_ROLL_WHIRL";
    for (vp, at, escape) in [
        (0, None, false),
        (1, None, false),
        (2, None, false),
        (0, Some(615.), true),
        (0, Some(615.), false),
        (0, Some(40.), false),
    ] {
        let mut s = Session::new(Arc::clone(&media), Scenario::new(key, vp).unwrap()).unwrap();
        assert!(s.press_skill(key, vp));
        s.input("A", false);
        if let Some(ms) = at {
            s.advance(ms);
            if escape {
                s.input("down", true);
            }
            assert!(s.input("jump", true));
            s.input("jump", false);
            s.input("down", false);
        }
        s.advance(2600.);
        let report = s.report();
        let start = s
            .events()
            .iter()
            .find(|e| matches!(&e.kind, EventKind::Voice { actual, .. } if actual == wind));
        if vp == 2 || at == Some(40.) {
            assert!(start.is_none());
            assert!(report.voice_stops.is_empty());
            assert!(
                serde_json::to_value(report)
                    .unwrap()
                    .get("voice_stops")
                    .is_none()
            );
            continue;
        }
        let begin = start.unwrap();
        let [(stop, cast, actual)] = &report.voice_stops[..] else {
            panic!("VP{vp} {at:?} {escape} {:?}", report.voice_stops);
        };
        assert_eq!(*cast, begin.cast);
        assert_eq!(actual, wind);
        assert!(*stop > begin.time);
        if let Some(ms) = at {
            assert!((*stop - ms).abs() <= 10.);
        }
        let uppercut = report
            .motions
            .iter()
            .find(|(_, path, _)| path.contains("athurricanerollfinish_body"));
        if escape {
            assert!(uppercut.is_none());
        } else {
            assert_eq!(*stop, uppercut.unwrap().0);
            assert!(
                report
                    .voices
                    .iter()
                    .any(|(t, tag)| { tag == "INFIGHTER_F_HURRICANE_ROLL_FINISH" && *t > *stop })
            );
        }
    }
}

#[test]
fn infighter_released_flurries_keep_one_long_voice_and_their_finish_effect() {
    let media = Arc::new(Media::embedded().unwrap());
    for (id, name) in [(302, "HURRICANE_ROLL"), (308, "STORM_FIST")] {
        let key = SkillKey::new(14, 5, id);
        let long = format!("R_INFIGHTER_F_VO_TENSION_{name}");
        let finish = format!("INFIGHTER_F_{name}_FINISH");
        for vp in 0..=2 {
            let normal = play(&media, id, vp);
            assert!(!sound_keys(&normal).contains(&long.as_str()));
            let mut s = play(&media, 315, 0);
            assert!(s.world().flag("infighterAggressive"));
            assert!(s.press_skill(key, vp));
            s.advance(3000.);
            let mut voices = Vec::new();
            let mut started = None;
            let mut impact = None;
            for event in s.events().iter().filter(|e| e.skill == key) {
                match &event.kind {
                    EventKind::Begin { .. } => started = Some(event.time),
                    EventKind::Voice { key, gain, .. } if key.contains("_VO_") => {
                        assert_eq!(*gain, if vp == 2 { 0.32 } else { 0.18 });
                        voices.push((key.as_str(), event.time));
                    }
                    EventKind::Voice { key, .. } if key == &finish => impact = Some(event.time),
                    _ => {}
                }
            }
            assert_eq!(voices.len(), 1, "{id}/{vp}: {voices:?}");
            if vp == 2 {
                assert!(voices[0].0.contains(&format!("_VO_TENSION_{name}_VP2")));
            } else {
                assert_eq!(voices[0], (long.as_str(), started.unwrap()));
                assert!(impact.unwrap() > voices[0].1);
            }
        }
    }
}

#[test]
fn infighter_release_and_follow_up_sounds_belong_to_their_front_effects() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 1).unwrap();
    scene.options["targets"] = serde_json::json!([]);
    let mut s = Session::new(media.clone(), scene).unwrap();
    s.play_to(1500.);
    assert!(s.press_skill(SkillKey::new(14, 5, 305), 0));
    s.advance(2400.);
    let verify = |tag: &str, clip: &str, at: f64| {
        let events = s.events();
        let starts = events
            .iter()
            .filter(|e| {
                matches!(
                    &e.kind, EventKind::FxCreate { path } if path.ends_with(clip)
                )
            })
            .collect::<Vec<_>>();
        let sounds = events
            .iter()
            .filter(|e| {
                matches!(
                    &e.kind, EventKind::Voice { key, .. } if key == tag
                )
            })
            .collect::<Vec<_>>();
        assert_eq!((starts.len(), sounds.len()), (1, 1), "{tag}");
        assert_ne!(starts[0].entity, 0);
        assert_eq!(starts[0].entity, sounds[0].entity);
        assert_eq!(starts[0].time, sounds[0].time);
        assert!((starts[0].time - at).abs() <= 10.);
    };
    verify(
        "R_INFIGHTER_F_TENSION",
        "attensionfullchargefront_08.ani",
        433.4281,
    );
    verify(
        "R_INFIGHTER_F_TENSION_CAST",
        "attensionskillusefront_03.ani",
        1500.,
    );
    assert!(s.report().missing.is_empty());
}

#[test]
fn idle_release_spend_expiry_and_refill_play_only_their_own_transition_sounds() {
    // K70 idle -> onlyR on a live target. The two captures share a PID
    // and a QPC clock. Align the input to the first release, not to an
    // assumed initial gauge or to the recorded peak meter's output delay.
    let key = SkillKey::new(14, 5, 311);
    let mut scene = Scenario::new(key, 1).unwrap();
    scene.inputs.clear();
    let mut s = Session::new(Arc::new(Media::embedded().unwrap()), scene).unwrap();
    s.advance(35_100.);
    let first = s.world().var("infighterReleaseStart");
    assert!(first > 0. && s.world().flag("infighterAggressive"));
    let press_after_release = 47_179.0468 - 31_916.163 + 24.46;
    s.advance(first + press_after_release - s.world().now());
    let press = s.world().now();
    assert!(s.press_skill(key, 1));
    s.advance(6200.);
    let end = s.world().var("infighterReleaseEnd");
    assert!(!s.world().flag("infighterAggressive"));
    let report = s.report();
    assert_eq!(report.contacts.len(), 2);
    let idle = report.end.last().unwrap().0;
    assert!((idle - press - (995.20 - 24.46)).abs() <= 10.);
    assert!((end - idle - (6003.4321 - 995.20)).abs() <= 10.);
    // K70 has no distinct spike at expiry or at the following one-second
    // pulses. Only check phase ownership here. The exact long-run period
    // between native releases is a separate clock measurement.
    s.advance(36_000.);
    let second = s.world().var("infighterReleaseStart");
    assert!(second > end && s.world().flag("infighterAggressive"));
    let transitions = s
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Voice { key, .. }
                if key.starts_with("R_INFIGHTER_F_TENSION") || e.time < press || e.time >= idle =>
            {
                Some((e.time, key.as_str()))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        transitions,
        [
            (first, "R_INFIGHTER_F_TENSION"),
            (press, "R_INFIGHTER_F_TENSION_CAST"),
            (second, "R_INFIGHTER_F_TENSION"),
        ]
    );
    assert!(s.report().missing.is_empty());
}

#[test]
fn infighter_cast_sound_requires_a_previously_released_gauge_and_an_eligible_skill() {
    let media = Arc::new(Media::embedded().unwrap());
    let cast = "R_INFIGHTER_F_TENSION_CAST";
    assert!(!sound_keys(&play(&media, 309, 1)).contains(&cast));
    for (id, want) in [(309, 1), (304, 0)] {
        let mut s = play(&media, 315, 0);
        assert!(!sound_keys(&s).contains(&cast));
        assert!(s.world().flag("infighterAggressive"));
        assert!(s.press_skill(SkillKey::new(14, 5, id), 0));
        s.advance(2400.);
        let keys = sound_keys(&s);
        assert_eq!(
            keys.iter().filter(|&&k| k == cast).count(),
            want,
            "{keys:?}"
        );
        if id == 304 {
            for i in 1..=3 {
                let tag = format!("R_INFIGHTER_F_VO_TENSION_HAVENLY_COMBINATION_{i}ATK");
                assert!(keys.contains(&tag.as_str()), "{keys:?}");
            }
        }
    }
}
