use dnf_script::{MotionScript, ScriptSet, parse_document};
use std::path::PathBuf;

#[test]
fn preserves_disabled_layer_marker_without_activating_it_on_frame_zero() {
    let source = r#"motion "actor" schema 1 {
    frame 0 {
        time 50ms
    }
    layer "disabled" {
        start-frame -1
        clip "blade.ani"
        kind none-effect-add
    }
}"#;
    let block = parse_document(source).unwrap();
    let m = MotionScript::from_block(&block.blocks[0]).expect("source marker -1 is valid");
    assert!(usize::try_from(m.layers[0].start_frame).is_err());
    let bad = parse_document(&source.replace("-1", "-2")).unwrap();
    assert!(MotionScript::from_block(&bad.blocks[0]).is_err());
}

#[test]
#[ignore = "requires the archived v1 six-profession snapshot"]
fn all_local_six_profession_motion_scripts_load() {
    let root = PathBuf::from(std::env::var_os("DNF_LEGACY_SCRIPTS_ROOT").expect("legacy root"));
    let dir = root.join("professions/scripts");
    let set = ScriptSet::load_dir(&dir).expect("valid converted six-profession scripts");
    assert_eq!(set.motions.len(), 10320);
    assert_eq!(
        set.motions.values().map(|m| m.frames.len()).sum::<usize>(),
        171598
    );
    assert_eq!(set.attacks.len(), 534);
    assert_eq!(set.characters.len(), 6);
    assert!(set.character("training.glove").is_some());
    assert!(set.character("training.light").is_some());
    assert_eq!(set.skills.len(), 331);
    assert_eq!(set.objects.len(), 290);
    assert_eq!(set.sounds.len(), 1330);
    assert!(set.skills[&"1:2:1".parse().unwrap()].motions["47"].ends_with("/shouldercharge.ani"));
    assert!(set.skills[&"0:2:1".parse().unwrap()].motions["0"].ends_with("/guard.ani"));
    assert!(
        set.objects[&20028]
            .sounds
            .iter()
            .any(|s| s == "GORECROSS_CROSS")
    );
    for skill in set.skills.values() {
        for path in &skill.clips {
            assert!(set.motion(path).is_some(), "{} missing {path}", skill.key);
        }
    }
}

#[test]
fn job_resources_resolve_observed_paths_and_keep_legacy_keys() {
    let set = ScriptSet::embedded_professions().unwrap();
    assert_eq!(set.motion_ids().count(), 176037);
    assert_eq!(set.skills.len(), 3535);
    assert!(set.character("training.glove").is_some());
    assert!(set.skills.contains_key(&"0:3:103".parse().unwrap()));
    let ids: std::collections::BTreeSet<_> = set.motion_ids().collect();
    for skill in set.skills.values() {
        if skill.key.job == 0 || (skill.key.job, skill.key.branch) == (1, 2) {
            continue;
        }
        let key = skill.key;
        let actor = set
            .character(&format!("training.job{}.{}", key.job, key.branch))
            .unwrap();
        assert_eq!(actor.job, key.job);
        for alias in ["idle", "move", "dash", "rest"] {
            let path = &skill.motions[alias];
            let motion = set
                .motion(path)
                .unwrap_or_else(|| panic!("{key}: missing {path}"));
            assert!(
                motion
                    .frames
                    .iter()
                    .flat_map(|f| &f.images)
                    .any(|image| image.path.eq_ignore_ascii_case(&actor.body_pattern)),
                "{key}: {path}"
            );
        }
        assert!(
            skill
                .motions
                .values()
                .all(|path| ids.contains(path.as_str()))
        );
        assert!(
            skill
                .attacks
                .values()
                .all(|path| set.attack(path).is_some())
        );
    }
    let gunner = &set.skills[&"2:1:3".parse().unwrap()];
    assert!(gunner.motions["34"].ends_with("/setrobot.ani"));
    assert_eq!(gunner.motions["actor:54"], gunner.motions["34"]);
    let charge = set
        .motion(r"Character\Fighter\Animation\Charge.ani")
        .unwrap();
    assert!(!charge.frames.is_empty());
    assert!(std::ptr::eq(charge, set.motion(&charge.id).unwrap()));
}
