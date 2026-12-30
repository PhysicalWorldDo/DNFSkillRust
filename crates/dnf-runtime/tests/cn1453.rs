use dnf_catalog::{SkillKind, six_profession_catalog};
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use dnf_skills::registry;
use serde_json::Value;
use std::sync::Arc;

// The CN test preset has 26 class-specific actives. Missing registrations
// must fail the test even if an entire skill disappears from the catalog.
const ACTIVES: [u32; 26] = [
    286, 287, 288, 290, 291, 292, 293, 294, 295, 297, 298, 299, 300, 301, 302, 303, 304, 305, 307,
    308, 309, 311, 312, 313, 315, 316,
];
const TWO_OPTIONS: [u32; 8] = [302, 303, 304, 305, 308, 309, 311, 312];
// Compare each observed contact and recovery independently of the simulation step.
const TIMING_TOLERANCE_MS: f64 = 10.0;

#[test]
fn cn1453_registered_actives_start_and_recover_with_and_without_a_target() {
    let branch = six_profession_catalog().profession(14, 5).unwrap();
    let media = Arc::new(Media::embedded().unwrap());
    let mut exercised = Vec::new();
    for skill in &branch.skills {
        let key = skill.key();
        if skill.kind != SkillKind::Active
            || skill.is_linked_active()
            || registry::registered(key).is_none()
        {
            continue;
        }
        let variants = skill.controls().tags.len();
        assert_eq!(
            variants,
            if TWO_OPTIONS.contains(&key.id) { 3 } else { 1 },
            "{key}"
        );
        assert_eq!(skill.scenario_count(), variants, "{key}");
        let observations = skill.manifest["observation"]["samples"].as_array().unwrap();
        assert_eq!(observations.len(), variants, "{key}");
        for (index, sample) in observations.iter().enumerate() {
            let variant = index as u32;
            assert!(registry::available(key, variant), "{key} variant {variant}");
            let scene = Scenario::new(key, variant).unwrap();
            assert_eq!(scene.variant(), variant, "{key}");
            exercise(&media, scene.clone(), Some(sample));
            exercise(&media, scene, None);
        }
        exercised.push(key.id);
    }
    exercised.sort_unstable();
    assert_eq!(exercised, ACTIVES);
}

fn exercise(media: &Arc<Media>, mut scene: Scenario, sample: Option<&Value>) {
    let key = scene.key;
    let variant = scene.variant();
    let empty = sample.is_none();
    let case = format!("{key} variant {variant} empty={empty}");
    // Keep the registered target placement, timing and button sequence identical.
    if empty {
        scene.options["targets"] = serde_json::json!([]);
    }
    let mut session = Session::new(Arc::clone(media), scene).unwrap();
    assert_eq!(session.world().targets().is_empty(), empty, "{case}");
    assert!(session.world().active().is_none(), "{case}");
    assert!(session.select(key, variant), "{case}");
    session.play_to(session.scene().until);

    let report = session.report();
    if empty && matches!((key.id, variant), (294, 0) | (305, 1) | (307, 0) | (311, 2)) {
        assert!(
            report.begin.is_empty() && report.contacts.is_empty() && report.hits.is_empty(),
            "{case}"
        );
        assert_eq!(
            report.refused.as_slice(),
            &[(0., "noTarget".into())],
            "{case}"
        );
        assert_eq!(session.world().cooldown(key.id), 0.);
        return;
    }
    assert!(report.refused.is_empty(), "{case} {:?}", report.refused);
    assert!(report.missing.is_empty(), "{case} {:?}", report.missing);
    let ([(begin, started)], [(end, ended, reason)]) =
        (report.begin.as_slice(), report.end.as_slice())
    else {
        panic!("{case} begin={:?} end={:?}", report.begin, report.end);
    };
    assert_eq!((*started, *ended), (key.id, key.id), "{case}");
    assert!(begin < end, "{case}");
    assert_eq!(reason, "complete", "{case}");
    assert!(session.world().active().is_none(), "{case}");
    assert!(!session.world().held("A"), "{case}");
    assert!(!report.motions.is_empty(), "{case}");
    assert!(
        session.events().iter().any(|event| {
            event.skill == key
                && matches!(event.kind, EventKind::Begin { variant: v, .. } if v == variant)
        }),
        "{case} did not start the selected variant"
    );

    let Some(sample) = sample else {
        assert!(report.contacts.is_empty(), "{case} {:?}", report.contacts);
        assert!(report.hits.is_empty(), "{case} {:?}", report.hits);
        return;
    };

    if key.id == 299 {
        assert!(!session.world().buffs().is_empty(), "{case} missing buff");
        assert!(report.contacts.is_empty());
    }
    if (key.id, variant) == (312, 2) || key.id == 316 {
        let ids: Vec<_> = report.objects.iter().map(|row| row.1).collect();
        if key.id == 316 {
            assert_eq!(ids, [109137540, 109137634, 109137635]);
        } else {
            assert_eq!(ids, [109137636]);
        }
        assert!(
            !report.contacts.is_empty(),
            "{case} missing object collision"
        );
    }
    let expected_ms = sample["idle_ms"].as_f64().unwrap();
    let actual_ms = end - begin;
    assert!(
        (actual_ms - expected_ms).abs() <= TIMING_TOLERANCE_MS,
        "{case} recovery {actual_ms} ms, observed {expected_ms} ms"
    );
    // A native group may summarize several contacts. No damage was observed.
    // Retain the raw receipt, including non-target events. For the VP1
    // slam both empty rooms also report two increments. C12 separates
    // the single impact on the bag from the second, internal pair.
    let groups = if key.id == 307 {
        // BAG219 and ICE222 both report two increments at the last
        // hit. Only one new damage number appears over the single bag.
        let raw = &sample["groups"];
        assert_eq!(raw[6][1], 2);
        assert_eq!(sample["target_groups"][6][1], 1);
        &sample["target_groups"]
    } else if (key.id, variant) == (309, 1) {
        let raw = sample["groups"][0][1].as_u64().unwrap();
        let air = sample["empty_room"]["groups"][0][1].as_u64().unwrap();
        assert_eq!((raw, air), (3, 2));
        assert_eq!(raw - air, sample["target_groups"][0][1].as_u64().unwrap());
        &sample["target_groups"]
    } else {
        &sample["groups"]
    }
    .as_array()
    .unwrap();
    if !groups.is_empty() {
        let expected: u64 = groups.iter().map(|g| g[1].as_u64().unwrap()).sum();
        let contacts: Vec<_> = session
            .events()
            .iter()
            .filter(|event| matches!(event.kind, EventKind::Accept { .. }))
            .filter(|event| !matches!(key.id, 305 | 313) || event.entity == 0)
            .collect();
        if key.id == 313 {
            // ICE222x05 counts the four final punches. The twenty
            // preceding hits are on the normal ACT's own clock.
            assert_eq!(contacts.len(), 4, "{case}");
            assert_eq!(report.contacts.len(), contacts.len() + 20, "{case}");
            assert_eq!(report.objects.len(), 1, "{case}");
            assert_eq!(report.objects[0].1, 109139853, "{case}");
        }
        if key.id == 305 {
            // The actor-only counter records the dash. The distinct
            // shockwave opens its first box 60 ms after registration.
            assert_eq!(report.contacts.len(), contacts.len() + 1, "{case}");
            assert_eq!(report.objects.len(), 1, "{case}");
            assert_eq!(report.objects[0].1, 109128437, "{case}");
        }
        assert_eq!(contacts.len() as u64, expected, "{case}");
        let mut contacts = contacts.iter();
        for group in groups {
            let at = group[0].as_f64().unwrap();
            let count = group[1].as_u64().unwrap();
            for _ in 0..count {
                let offset = contacts.next().unwrap().time - begin;
                assert!(
                    (offset - at).abs() <= TIMING_TOLERANCE_MS,
                    "{case} contact at {offset} ms, expected group at {at} ms"
                );
            }
        }
    } else if matches!(key.id, 288 | 299) {
        assert!(report.contacts.is_empty(), "{case} {:?}", report.contacts);
    } else {
        // Zero receipt counts don't disarm attacks. Validate the separate
        // fallback based on the client's ANI and static hit counts.
        assert!(sample["inferred"].is_string(), "{case}");
        let expected = match (key.id, variant) {
            (316, 0) => 11,
            (315, 0) => 3,
            (312, 2) => 1,
            _ => panic!("missing contact evidence for {case}"),
        };
        assert_eq!(report.contacts.len(), expected, "{case}");
    }
}

#[test]
fn infighter_direction_follow_up_and_grab_require_their_actual_inputs() {
    use dnf_catalog::SkillKey;
    use dnf_runtime::Input;
    let media = Arc::new(Media::embedded().unwrap());
    let simulate = |id, mode: &str, button: &str| {
        let mut scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
        scene.options["targets"][0]["mode"] = mode.into();
        if button == "A" {
            scene.inputs.push(Input::new(220., "A", true));
            scene.inputs.push(Input::new(241., "A", false));
        } else if !button.is_empty() {
            scene.inputs.insert(0, Input::new(0., button, true));
            scene.inputs.push(Input::new(41., button, false));
        }
        let mut session = Session::new(Arc::clone(&media), scene).unwrap();
        session.play_to(1400.);
        assert!(session.world().active().is_none());
        let report = session.report();
        assert!(
            report.missing.is_empty() && report.refused.is_empty(),
            "{id} {mode} {button} {report:?}"
        );
        report
    };
    let weave = simulate(288, "lock", "");
    assert!(simulate(288, "lock", "right").actor[0] > weave.actor[0] + 100.);
    assert!(simulate(288, "lock", "up").actor[1] < weave.actor[1]);
    assert_eq!(simulate(295, "lock", "A").contacts.len(), 3);
    assert_eq!(simulate(291, "mobile", "").contacts.len(), 3);
    assert!(simulate(291, "ungrabbable", "").contacts.is_empty());
}

#[test]
fn infighter_vp_charge_and_cannon_miss_cooldowns() {
    use dnf_catalog::SkillKey;
    let media = Arc::new(Media::embedded().unwrap());
    let hurricane = SkillKey::new(14, 5, 302);
    let mut session = Session::new(media.clone(), Scenario::new(hurricane, 1).unwrap()).unwrap();
    session.play_to(1500.);
    assert!(session.press_skill(hurricane, 1));
    session.input("A", false);
    session.advance(1500.);
    assert_eq!(session.report().begin.len(), 2);
    assert!(!session.press_skill(hurricane, 1));
    session.advance(3200.);
    assert!(session.press_skill(hurricane, 1));

    let mut miss = Scenario::new(SkillKey::new(14, 5, 305), 2).unwrap();
    miss.options["targets"] = serde_json::json!([]);
    let mut session = Session::new(media, miss).unwrap();
    session.play_to(1500.);
    assert!(session.report().contacts.is_empty());
    assert!((0.0..=5000.).contains(&session.world().cooldown(305)));
    assert!(session.world().cooldown(305) > 0.);
    assert_eq!(session.world().cooldown(300), session.world().cooldown(305));
}

#[test]
fn heavenly_combination_buffers_an_eligible_shortcut_instead_of_the_final_punch() {
    use dnf_catalog::SkillKey;
    let media = Arc::new(Media::embedded().unwrap());
    for follow in [294, 298, 301] {
        let scene = Scenario::new(SkillKey::new(14, 5, 304), 2).unwrap();
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(100.);
        assert!(session.press_skill(SkillKey::new(14, 5, follow), 0));
        session.input("A", false);
        session.play_to(800.);
        let report = session.report();
        assert_eq!(
            report.begin.iter().map(|r| r.1).collect::<Vec<_>>(),
            [304, follow]
        );
        assert!(session.world().active().unwrap().stage.armor);
        session.play_to(2500.);
        assert!(session.world().active().is_none());
    }
}

#[test]
fn vp2_split_attacks_accept_queued_and_delayed_inputs_only_once() {
    use dnf_catalog::SkillKey;
    let media = Arc::new(Media::embedded().unwrap());
    for (id, parts, hits) in [(308, 2, 10), (311, 3, 3)] {
        for queued in [false, true] {
            let key = SkillKey::new(14, 5, id);
            let mut session = Session::new(media.clone(), Scenario::new(key, 2).unwrap()).unwrap();
            let case = format!("{key} buffered={queued}");
            session.play_to(if queued { 150. } else { 1200. });
            let original_cd = session.world().cooldown(id) + session.world().now();
            for _ in 1..parts {
                assert!(session.press_skill(key, 2), "{case}");
                session.input("A", false);
                session.advance(if queued { 400. } else { 1200. });
            }
            session.advance(1800.);
            let report = session.report();
            assert_eq!(report.begin.len(), parts, "{case} {:?}", report.begin);
            assert_eq!(report.contacts.len(), hits, "{case} {:?}", report.contacts);
            assert!(report.missing.is_empty(), "{case} {:?}", report.missing);
            assert!(session.world().active().is_none(), "{case}");
            assert_eq!(
                session.world().cooldown(id) + session.world().now(),
                original_cd,
                "{case}"
            );
            assert!(!session.press_skill(key, 2), "{case}");
        }
    }
}

#[test]
fn violent_crush_vp2_refreshes_divine_crush_and_spends_two_charges() {
    use dnf_catalog::SkillKey;
    let media = Arc::new(Media::embedded().unwrap());
    let hammer = SkillKey::new(14, 5, 297);
    let crush = SkillKey::new(14, 5, 309);
    let mut session = Session::new(media, Scenario::new(hammer, 0).unwrap()).unwrap();
    session.play_to(560.);
    assert!(session.world().cooldown(297) > 0.);
    for _ in 0..2 {
        assert!(session.press_skill(crush, 2));
        session.input("A", false);
        session.advance(560.);
        assert_eq!(session.world().cooldown(297), 0.);
    }
    assert!(!session.press_skill(crush, 2));
    assert!(session.world().cooldown(309) > 23000.);
}
