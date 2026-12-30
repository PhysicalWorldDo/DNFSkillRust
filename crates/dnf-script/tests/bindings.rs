use dnf_core::SkillKey;
use dnf_script::{ObjectScript, SkillScript, SoundScript, parse_document};

fn skill(source: &str) -> Result<SkillScript, dnf_script::ParseError> {
    SkillScript::from_block(&parse_document(source)?.blocks[0])
}

#[test]
fn bindings_use_qualified_keys_and_keep_separate_slot_spaces() {
    let source = r#"skill "1:2:1" schema 1 {
        source "fighter/charge.skl"
        motion "11" "throw.ani"
        attack "11" "charge.atk"
        motion "idle" "stay.ani"
        object 20000
        clip "fx/start.ani"
        voice "FT_START"
    }"#;
    let s = skill(source).unwrap();
    assert_eq!(s.key, SkillKey::new(1, 2, 1));
    assert_eq!(s.motions["11"], "throw.ani");
    assert_eq!(s.attacks["11"], "charge.atk");
    assert_eq!(s.voices, ["FT_START"]);
    assert_eq!(s.objects, [20000]);
    assert!(skill(&source.replace("1:2:1", "1:1")).is_err());
    assert!(skill(&source.replace("idle", "11")).is_err());
    assert!(skill(&source.replace("schema 1", "schema 2")).is_err());
    assert!(skill(&source.replace("object 20000", "object -1")).is_err());
    assert!(skill(&source.replace("clip ", "typo ")).is_err());
}

#[test]
fn object_tracks_and_weighted_choices_retain_source_order() {
    let doc = parse_document(
        r#"object "42" schema 1 {
       source "projectile.obj"
       motion "base.ani"
       motion "other.ani"
       attack "hit.atk"
       sound "THROW"
    }
    sound "THROW" schema 1 {
       choice "A" 40
       choice "B" 50
       choice null 10
    }"#,
    )
    .unwrap();
    let obj = ObjectScript::from_block(&doc.blocks[0]).unwrap();
    assert_eq!(obj.id, 42);
    assert_eq!(obj.motions, ["base.ani", "other.ani"]);
    assert_eq!(obj.sounds, ["THROW"]);
    let sound = SoundScript::from_block(&doc.blocks[1]).unwrap();
    assert_eq!(
        sound.choices,
        vec![(Some("A".into()), 40), (Some("B".into()), 50), (None, 10)]
    );
    let invalid =
        parse_document("sound \"BAD\" schema 1 {\nfile \"foo.ogg\"\nmember \"foo\"\n}").unwrap();
    assert!(SoundScript::from_block(&invalid.blocks[0]).is_err());
}

#[test]
fn sound_playback_flags_are_checked_against_their_source() {
    let parse = |fields: &str| {
        let doc = parse_document(&format!("sound \"S\" schema 1 {{\n{fields}\n}}"))?;
        SoundScript::from_block(&doc.blocks[0])
    };
    let cycle = parse("sequential\nchoice \"A\" 50\nchoice \"B\" 50").unwrap();
    assert!(cycle.sequential);
    assert_eq!(cycle.choices.len(), 2);
    let effect = parse("file \"hit.ogg\"\nduplicate-limit 2\nignore-3d").unwrap();
    assert_eq!(effect.duplicate_limit, Some(2));
    assert!(effect.ignore_3d);
    let legacy = parse("voice \"old.ogg\"").unwrap();
    assert!(!legacy.sequential && !legacy.ignore_3d && !legacy.mix_with_effects);
    assert_eq!(legacy.duplicate_limit, None);
    let shared = parse("mix-with-effects\nvoice \"line.ogg\"").unwrap();
    assert!(shared.voice && shared.mix_with_effects);
    let pending = parse("unresolved \"missing XML group\"").unwrap();
    assert_eq!(pending.unresolved.as_deref(), Some("missing XML group"));
    assert!(pending.file.is_none() && pending.choices.is_empty() && pending.members.is_empty());
    for fields in [
        "unresolved \"\"",
        "unresolved \"pending\"\nunresolved \"duplicate\"",
        "unresolved \"pending\"\nvoice \"guess.ogg\"",
        "unresolved \"pending\"\nmember \"A\"",
        "unresolved \"pending\"\nchoice null 100",
        "unresolved \"pending\"\nprogram \"group\"",
        "sequential\nfile \"foo.ogg\"",
        "sequential\nprogram \"group\"\nchoice \"A\" 100",
        "sequential\nsequential\nchoice \"A\" 100",
        "ignore-3d\nmember \"A\"",
        "mix-with-effects\nmember \"A\"",
        "file \"hit.ogg\"\nmix-with-effects",
        "voice \"line.ogg\"\nmix-with-effects 1",
        "voice \"line.ogg\"\nmix-with-effects\nmix-with-effects",
        "file \"hit.ogg\"\nignore-3d 1",
        "file \"hit.ogg\"\nduplicate-limit 0",
        "file \"hit.ogg\"\nduplicate-limit 2ms",
        "file \"hit.ogg\"\nduplicate-limit 2\nduplicate-limit 3",
        "choice \"A\" 100\nduplicate-limit 1",
    ] {
        assert!(parse(fields).is_err(), "accepted {fields}");
    }
}

#[test]
fn cn_infighter_sound_options_survive_the_embedded_script_archive() {
    let set = dnf_script::ScriptSet::embedded_professions().unwrap();
    let sounds = &set.sounds;
    let cues: Vec<_> = sounds
        .values()
        .filter(|cue| cue.id.contains("INFIGHTER_F_"))
        .collect();
    // CN 56.8.12.0 has 427 actual OGG entries, 100 random tags, 59
    // PLAYTAGs and two ANI references without a matching XML group.
    assert_eq!(cues.len(), 588);
    assert_eq!(cues.iter().filter(|s| s.file.is_some()).count(), 427);
    assert_eq!(cues.iter().filter(|s| s.unresolved.is_some()).count(), 2);
    assert_eq!(cues.iter().filter(|s| s.program.is_some()).count(), 59);
    assert_eq!(
        sounds["RG_INFIGHTER_F_VO_TENSION_HURRICANE_ROLL_VP2_02"].choices,
        [
            (None, 50),
            (
                Some("INFIGHTER_F_VO_TENSION_HURRICANE_ROLL_VP2_02".into()),
                50
            ),
        ]
    );
    assert_eq!(
        sounds["RG_INFIGHTER_F_VO_HAVENLY_COMBINATION_ATK_03"]
            .program
            .as_deref(),
        Some("RG_INFIGHTER_F_VO_HAVENLY_COMBINATION_ATK_01")
    );
    assert_eq!(cues.iter().filter(|s| s.sequential).count(), 12);
    assert_eq!(
        cues.iter().filter(|s| s.duplicate_limit == Some(2)).count(),
        32
    );
    assert_eq!(cues.iter().filter(|s| s.ignore_3d).count(), 7);
    let shared = cues
        .iter()
        .filter(|s| s.mix_with_effects)
        .collect::<Vec<_>>();
    // Compare identities as well as the count. Two voices trading gain
    // groups would not change the total in the embedded archive.
    let source = include_str!("../../../scripts/jobs/14_atpriest/05_f_infighter/sounds.dnfscript");
    let expected = source
        .split("\nsound \"")
        .skip(1)
        .filter(|block| block.lines().any(|line| line.trim() == "mix-with-effects"))
        .map(|block| block.split_once('"').unwrap().0)
        .collect::<std::collections::BTreeSet<_>>();
    let actual = shared
        .iter()
        .map(|sound| sound.id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(expected.len(), 102);
    assert_eq!(actual, expected);
    assert!(shared.iter().all(|s| s.voice && s.file.is_some()));
    for suffix in ["01_A", "01_B", "02_B"] {
        assert!(sounds[&format!("INFIGHTER_F_VO_HOLLOW_BACK_{suffix}")].mix_with_effects);
    }
    assert!(!sounds["INFIGHTER_F_VO_TENSION_ACCEL_DRIVE_02_A"].mix_with_effects);
    for strike in 1..=3 {
        for clip in 1..=3 {
            let suffix = format!("TENSION_HAVENLY_COMBINATION_{strike}ATK_01_{clip}");
            assert!(sounds[&format!("INFIGHTER_F_VO_{suffix}")].mix_with_effects);
        }
    }
    assert!(!sounds["INFIGHTER_F_VO_STORM_FIST_VP2_01"].mix_with_effects);
    for suffix in ["01_B", "02_A", "02_B"] {
        assert!(sounds[&format!("INFIGHTER_F_VO_HURRICANE_ROLL_{suffix}")].mix_with_effects);
    }
    for skill in ["HOLLOW_BACK", "HURRICANE_ROLL", "STORM_FIST"] {
        for take in ["01", "02"] {
            assert!(sounds[&format!("INFIGHTER_F_VO_TENSION_{skill}_{take}")].mix_with_effects);
        }
    }
    assert!(!sounds["INFIGHTER_F_VO_TENSION_STORM_FIST_VP2_01"].mix_with_effects);
    for clip in 1..=3 {
        assert!(!sounds[&format!("INFIGHTER_F_VO_HURRICANE_ROLL_VP2_01_{clip}")].mix_with_effects);
    }
    for clip in 1..=2 {
        assert!(sounds[&format!("INFIGHTER_F_VO_HURRICANE_ROLL_VP2_02_{clip}")].mix_with_effects);
    }
    for suffix in ["01_A", "01_B", "02_B", "03_A", "03_B"] {
        assert!(sounds[&format!("INFIGHTER_F_VO_BRUTAL_COMBINATION_{suffix}")].mix_with_effects);
    }
    assert!(sounds["INFIGHTER_F_VO_TENSION_BRUTAL_COMBINATION_VP1_01"].mix_with_effects);
    assert!(!sounds["INFIGHTER_F_VO_TENSION_BRUTAL_COMBINATION_03_1"].mix_with_effects);
    assert!(!sounds["INFIGHTER_F_VO_TENSION_BRUTAL_COMBINATION_03_2"].mix_with_effects);
    for suffix in ["01_A", "01_B"] {
        assert!(
            !sounds[&format!("INFIGHTER_F_VO_TENSION_PUGNUS_VOLUNTATIS_{suffix}")].mix_with_effects
        );
    }
    for suffix in ["02_1_A", "02_2_A", "02_B", "03_A", "03_B", "04_A", "04_B"] {
        assert!(
            sounds[&format!("INFIGHTER_F_VO_TENSION_PUGNUS_VOLUNTATIS_{suffix}")].mix_with_effects
        );
    }
    for suffix in ["01_1", "01_2", "02_1", "02_2"] {
        assert!(sounds[&format!("INFIGHTER_F_VO_VIOLENT_CRUSH_{suffix}")].mix_with_effects);
    }
    assert!(!sounds["INFIGHTER_F_VO_TENSION_VIOLENT_CRUSH_01"].mix_with_effects);
    let shots = &sounds["R_INFIGHTER_F_ACCEL_DRIVE_SHOT"];
    assert!(shots.sequential);
    assert_eq!(
        shots.choices,
        [
            (Some("INFIGHTER_F_ACCEL_DRIVE_SHOT_01".into()), 34),
            (Some("INFIGHTER_F_ACCEL_DRIVE_SHOT_02".into()), 33),
            (Some("INFIGHTER_F_ACCEL_DRIVE_SHOT_03".into()), 33),
        ]
    );
    assert!(!sounds["R_INFIGHTER_F_HURRICANE_ROLL_WHOOSH"].sequential);
    assert!(sounds["INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH_IMPACT"].ignore_3d);
    assert_eq!(
        sounds["INFIGHTER_F_PUNCH_HIT_M_01"].duplicate_limit,
        Some(2)
    );
    assert_eq!(sounds["INFIGHTER_F_PUNCH_HIT_M_03"].duplicate_limit, None);
}
