//! Headless regression for migrating the two script namespaces.
//! Set DNF_LEGACY_SCRIPTS_ROOT to the archived 115us directory for a full comparison.
use dnf_catalog::{SkillKey, six_profession_catalog};
use dnf_runtime::{Media, Scenario, Session};
use dnf_script::{ScriptKind, ScriptSet};
use dnf_skills::registry::registered;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{Debug, Display},
    path::PathBuf,
    sync::Arc,
};

#[test]
fn embedded_scene_and_trials_need_no_external_scripts() {
    let scene = ScriptSet::embedded_scene().unwrap();
    assert!(scene.character("berserker.training.heavy").is_some());
    let room = scene.room("poongjin.training.center").unwrap();
    for actor in &room.animations {
        assert!(scene.motion(&actor.motion).is_some(), "{}", actor.motion);
    }
    let media = Arc::new(Media::embedded().unwrap());
    for key in [SkillKey::new(0, 3, 103), SkillKey::new(2, 1, 338)] {
        let mut session = Session::new(media.clone(), Scenario::new(key, 0).unwrap()).unwrap();
        session.replay();
        let report = session.report();
        assert!(!report.begin.is_empty(), "{key} did not start");
        assert!(report.refused.is_empty(), "{key} {:?}", report.refused);
    }
}

// The binding types use ordered maps and vectors and have no source-file spans
// or cache state. Compare their full contents, including shared slots and cues.
fn bindings<K: Ord + Display, T: Debug>(label: &str, old: &BTreeMap<K, T>, new: &BTreeMap<K, T>) {
    assert_eq!(old.len(), new.len(), "{label}");
    for (key, value) in old {
        let actual = new
            .get(key)
            .unwrap_or_else(|| panic!("{label} missing {key}"));
        assert!(
            format!("{value:?}") == format!("{actual:?}"),
            "{label} {key}"
        );
    }
}

fn metadata(namespace: &str, old: &ScriptSet, new: &ScriptSet) {
    use ScriptKind::*;
    for kind in [Motion, Attack, Character, Room, Skill, Object, Sound, Layer] {
        let count = old.count(kind);
        assert_eq!(count, new.count(kind), "{namespace} {kind:?}");
        eprintln!("{namespace} {kind:?} {count}");
    }
    let ids = old.motion_ids().collect::<BTreeSet<_>>();
    assert_eq!(
        ids.len(),
        old.count(Motion),
        "{namespace} duplicate legacy motion"
    );
    let embedded = new.motion_ids().collect::<BTreeSet<_>>();
    assert_eq!(
        embedded.len(),
        new.count(Motion),
        "{namespace} duplicate embedded motion"
    );
    if let Some(id) = ids.symmetric_difference(&embedded).next() {
        panic!("{namespace} motion index differs at {id}");
    }
    for (id, attack) in &old.attacks {
        assert_eq!(Some(attack), new.attacks.get(id), "{namespace} attack {id}");
    }
    assert_eq!(old.characters, new.characters, "{namespace} characters");
    assert_eq!(old.rooms, new.rooms, "{namespace} rooms");
    bindings("skill", &old.skills, &new.skills);
    bindings("object", &old.objects, &new.objects);
    bindings("sound", &old.sounds, &new.sounds);
}

fn scripts(namespace: &str, load: impl Fn() -> (ScriptSet, ScriptSet)) {
    // Both loaders memoize parsed clips. Reopen the sets between batches so
    // we never retain two copies of the entire expanded frame library.
    const BATCH: usize = 35_000;
    let (mut motions, mut frames, mut layers) = (0, 0, 0);
    let (mut attacks, mut damage) = (0, 0);
    loop {
        let (old, new) = load();
        if motions == 0 {
            metadata(namespace, &old, &new);
        }
        // The legacy tables have a stable BTreeMap order. The embedded index
        // is allowed to order its blocks differently, so compare by identifier.
        let before = motions;
        for id in old.motion_ids().skip(before).take(BATCH) {
            let expected = old
                .motion(id)
                .unwrap_or_else(|| panic!("legacy motion {id}"));
            let actual = new
                .motion(id)
                .unwrap_or_else(|| panic!("embedded motion {id}"));
            // Structural equality covers every frame, event, image, transform,
            // collision box and layer, including the order of all child tracks.
            assert!(expected == actual, "{namespace} motion {id} differs");
            motions += 1;
            layers += expected.layers.len();
            frames += expected.frames.len();
            for frame in &expected.frames {
                attacks += frame.attack_boxes.len();
                damage += frame.damage_boxes.len();
            }
        }
        let count = old.count(ScriptKind::Motion);
        eprintln!("{namespace} decoded {motions}/{count} motions");
        if motions == count {
            assert_eq!(
                layers,
                old.count(ScriptKind::Layer),
                "{namespace} layer index"
            );
            break;
        }
        assert!(
            motions > before && motions < count,
            "{namespace} bad motion index"
        );
    }
    eprintln!(
        "{namespace} {frames} frames, {layers} layers, {attacks} attack and {damage} damage boxes"
    );
}

fn replay(
    old: Option<&Arc<Media>>,
    new: &Arc<Media>,
    scene: Scenario,
    empty: bool,
) -> (usize, usize) {
    let label = format!("{}/{} empty={empty}", scene.key, scene.variant());
    let mut actual = Session::new(new.clone(), scene.clone()).unwrap();
    actual.replay();
    let report = actual.report();
    if let Some(media) = old {
        let mut reference = Session::new(media.clone(), scene).unwrap();
        reference.replay();
        // Events include input edges, slot choices, timestamps, frame transitions
        // and resolved voice files that do not all appear in the summary report.
        assert_eq!(reference.events().len(), actual.events().len(), "{label}");
        for (i, (a, b)) in reference.events().iter().zip(actual.events()).enumerate() {
            assert_eq!(
                serde_json::to_string(a).unwrap(),
                serde_json::to_string(b).unwrap(),
                "{label} event {i}"
            );
        }
        assert_eq!(
            serde_json::to_string(&reference.report()).unwrap(),
            serde_json::to_string(&report).unwrap(),
            "{label} report"
        );
    }
    if empty {
        assert!(
            report.targets.is_empty() && report.contacts.is_empty() && report.hits.is_empty(),
            "{label}"
        );
    }
    for (_, kind, name) in &report.missing {
        assert_eq!(kind, "voice", "{label} missing {kind} {name}");
    }
    (report.missing.len(), actual.events().len())
}

#[test]
fn embedded_trial_baseline_and_optional_legacy_replay() {
    let old =
        legacy_root().map(|root| Arc::new(Media::load(&root.join("professions/scripts")).unwrap()));
    let new = Arc::new(Media::embedded().unwrap());
    let expected: BTreeSet<_> = six_profession_catalog()
        .skills()
        .filter(|skill| registered(skill.key()).is_some())
        .map(|skill| skill.key())
        .collect();
    let mut skills = BTreeSet::new();
    let mut variants = BTreeSet::new();
    let (mut empty, mut missing, mut events) = (0, 0, 0);
    for row in Scenario::all() {
        let mut scene = row.unwrap();
        let key = scene.key;
        let v = scene.variant();
        let skill = registered(key).unwrap();
        skills.insert(key);
        assert!(variants.insert((key, v)), "duplicate {key}/{v}");
        let (voices, count) = replay(old.as_ref(), &new, scene.clone(), false);
        missing += voices;
        events += count;
        // Match the independent empty-room presets exercised by verify-trials.
        if skill.is_legacy() || skill.controls().primary.unwrap_or(key.id) != key.id {
            continue;
        }
        let live = &skill.manifest["live"];
        let live = if live.is_array() {
            &live[v as usize]
        } else {
            live
        };
        if live.get("empty").is_some() {
            let data = &skill.manifest["observation"]["empty"];
            scene.options = live
                .get("empty_options")
                .unwrap_or(&data["options"])
                .clone();
            scene.until = data["window_ms"].as_f64().unwrap();
            assert_eq!(scene.variant(), v, "{key} empty-room variant");
            let (voices, count) = replay(old.as_ref(), &new, scene, true);
            missing += voices;
            events += count;
            empty += 1;
        }
    }
    assert_eq!(skills, expected);
    let presets = skills
        .iter()
        .filter(|&&key| {
            registered(key)
                .unwrap()
                .path
                .eq_ignore_ascii_case("skill/common/skillpresettype1.skl")
        })
        .count();
    assert_eq!(
        (
            skills.len() - presets,
            presets,
            variants.len(),
            empty,
            missing
        ),
        // Aukuso's deposit, Dark Moon and the two extra Twinkle Smash variants.
        (2318 + 26, 6, 2828 + 42, 29, 265 + 25 + 4 + 2),
        "migration baseline"
    );
    eprintln!(
        "replayed {events} events, {} trial entries ({presets} chain presets), {} variants, {empty} empty-room checks, {missing} missing voice events, legacy comparison {}",
        skills.len(),
        variants.len(),
        if old.is_some() {
            "passed"
        } else {
            "not selected"
        }
    );
}

fn legacy_root() -> Option<PathBuf> {
    std::env::var_os("DNF_LEGACY_SCRIPTS_ROOT")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

#[test]
fn embedded_scripts_match_available_legacy_snapshot() {
    let Some(root) = legacy_root() else {
        eprintln!("SKIP legacy comparison: DNF_LEGACY_SCRIPTS_ROOT is unset");
        return;
    };
    scripts("scene", || {
        (
            ScriptSet::load_dir(&root.join("scripts")).unwrap(),
            ScriptSet::embedded_scene().unwrap(),
        )
    });
    scripts("professions", || {
        (
            ScriptSet::load_with_job_assets(&root.join("professions/scripts")).unwrap(),
            ScriptSet::embedded_professions().unwrap(),
        )
    });
}
