use dnf_core::SkillKey;
use dnf_script::{MotionScript, ScriptSet, SkillScript, parse_document};
use std::collections::BTreeSet;
use std::fs;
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

// Read the directory independently of the embedded index. The branch has
// shared bindings, UI motions and totem loops outside its skill folders.
fn check_infighter_assets(set: &ScriptSet, ids: &BTreeSet<&str>) {
    let mut paths = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/jobs/14_atpriest/05_f_infighter"),
    ];
    let mut motions = BTreeSet::new();
    let mut bound = BTreeSet::new();
    while let Some(dir) = paths.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let file = entry.path();
            if entry.file_type().unwrap().is_dir() {
                paths.push(file);
                continue;
            }
            if !file.extension().is_some_and(|s| s == "dnfscript") {
                continue;
            }
            let text = fs::read_to_string(&file).unwrap();
            let (namespace, body) = text.split_once('\n').unwrap();
            assert_eq!(
                namespace.trim_end(),
                "namespace extension",
                "{}",
                file.display()
            );
            for block in parse_document(body).unwrap().blocks {
                match block.kind.as_str() {
                    "motion" => {
                        let path = block.header[0].as_str().unwrap();
                        assert!(ids.contains(path), "missing {path}");
                        assert!(motions.insert(path.to_owned()), "duplicate {path}");
                    }
                    "profession" => {
                        for f in block.fields.iter().filter(|f| f.key == "bind") {
                            let key: SkillKey = f.values[0].as_str().unwrap().parse().unwrap();
                            let source: SkillKey = f.values[1].as_str().unwrap().parse().unwrap();
                            assert!(bound.insert(key), "duplicate {key}");
                            assert_eq!(set.skills[&key].source, set.skills[&source].source);
                        }
                    }
                    "skill" => {
                        let src = SkillScript::from_block(&block).unwrap();
                        let loaded = &set.skills[&src.key];
                        assert_eq!(loaded.source, src.source);
                        assert_eq!(loaded.clips, src.clips);
                        assert_eq!(loaded.objects, src.objects);
                        for clip in &src.clips {
                            assert!(ids.contains(clip.as_str()), "{} missing {clip}", src.key);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let skills: BTreeSet<_> = set
        .skills
        .keys()
        .copied()
        .filter(|k| (k.job, k.branch) == (14, 5))
        .collect();
    assert_eq!(skills, bound);
    assert_eq!(ids.len() - motions.len(), 176037);
    assert_eq!(set.skills.len() - skills.len(), 3535);
}

#[test]
fn job_resources_resolve_observed_paths_and_keep_legacy_keys() {
    let set = ScriptSet::embedded_professions().unwrap();
    assert!(set.character("training.glove").is_some());
    assert!(set.skills.contains_key(&"0:3:103".parse().unwrap()));
    let ids: BTreeSet<_> = set.motion_ids().collect();
    check_infighter_assets(&set, &ids);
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
