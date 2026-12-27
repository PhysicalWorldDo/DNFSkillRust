use dnf_catalog::six_profession_catalog;
use dnf_runtime::Scenario;

#[test]
fn all_legacy_controls_have_a_reproducible_input_stream() {
    let mut count = 0;
    for s in dnf_catalog::legacy_catalog().skills() {
        let guide = s.controls();
        assert_eq!(guide.tags.len(), guide.notes.len(), "{}", s.key());
        assert!((guide.selected as usize) < guide.tags.len());
        for n in 0..guide.tags.len() {
            let scene = Scenario::new(s.key(), n as u32).unwrap();
            assert!(scene.until > 0.0);
            assert!(!scene.inputs.is_empty(), "{} {n}", s.key());
            assert!(scene.inputs.windows(2).all(|r| r[0].time <= r[1].time));
            assert_eq!(scene.options["variant"], n);
            assert_eq!(
                serde_json::to_value(&scene).unwrap()["key"],
                s.key().to_string()
            );
            count += 1;
        }
        assert!(Scenario::new(s.key(), guide.tags.len() as u32).is_err());
    }
    assert_eq!(count, 658);
}

#[test]
fn live_inputs_never_use_a_legacy_fallback() {
    for s in six_profession_catalog().skills().filter(|s| !s.is_legacy()) {
        let controls = s.controls();
        assert_eq!(controls.tags.len(), s.scenario_count(), "{}", s.key());
        if controls.tags.is_empty() {
            assert!(Scenario::new(s.key(), 0).is_err());
            assert!(dnf_skills::registry::registered(s.key()).is_none());
            continue;
        }
        assert!(
            dnf_skills::registry::registered(s.key()).is_some(),
            "{}",
            s.key()
        );
        for variant in 0..s.scenario_count() {
            let scene = Scenario::new(s.key(), variant as u32).unwrap();
            assert!(!scene.inputs.is_empty());
            assert!(scene.inputs.last().unwrap().time <= scene.until);
            assert_eq!(scene.variant(), variant as u32);
        }
    }
}

#[test]
fn different_case_schemas_retain_timing_and_initial_conditions() {
    let scene = |k: &str| Scenario::new(k.parse().unwrap(), 0).unwrap();
    assert_eq!(scene("0:2:1").inputs[1].time, 130.);
    assert_eq!(scene("0:1:1").inputs[3].time, 350.);
    assert_eq!(scene("0:1:31").options["targets"][0]["mode"], "mobile");
    assert_eq!(scene("1:2:47").inputs[0].key, "A");
    assert_eq!(scene("1:2:85").inputs[1].time, 2450.);
    assert_eq!(scene("0:4:241").until, 8500.);
    assert!(Scenario::new("0:5:11".parse().unwrap(), 0).is_err());
}
