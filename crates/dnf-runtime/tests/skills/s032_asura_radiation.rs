use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

const WAVE: SkillKey = SkillKey::new(0, 4, 32);

fn cast(direction: Option<&str>, insight: bool, empty: bool) -> Session {
    let mut scene = Scenario::new(WAVE, 0).unwrap();
    scene.inputs.clear();
    scene.options["brands"] = 2.into();
    if !insight {
        scene.options["passives"] = json!({"334":0});
    }
    if empty {
        scene.options["targets"] = json!([]);
    }
    let mut s = Session::new(crate::media(), scene).unwrap();
    if let Some(key) = direction {
        s.input(key, true);
    }
    assert!(s.press_skill(WAVE, 0));
    s.input("A", false);
    if let Some(key) = direction {
        s.input(key, false);
    }
    s
}

#[test]
fn insight_dash_attacks_with_the_body_instead_of_emitting_a_second_wave() {
    for (key, dir, empty) in [
        ("right", 1., false),
        ("right", 1., true),
        ("left", -1., true),
    ] {
        let mut s = cast(Some(key), true, empty);
        s.advance(58.5);
        let body = s.world().active().unwrap();
        assert_eq!((body.stage.motion.as_str(), body.rate), ("348", 1.));
        assert_eq!(body.strike().unwrap().slot, "182");
        assert_eq!(body.pose.x, 613.);
        assert!(s.report().contacts.is_empty());
        s.advance(700.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty(), "{r:?}");
        assert_eq!(r.motions.len(), 1);
        assert!(r.objects.is_empty());
        assert_eq!(r.contacts.len(), usize::from(!empty));
        if !empty {
            assert!((r.contacts[0].0 - 65.).abs() < 5.);
            assert!((r.end[0].0 - 242.).abs() < 10.);
        }
        assert_eq!(r.actor[0], 613. + dir * 266.);
        assert_eq!(s.world().var("brands"), 4.);
        assert!(s.world().effects().is_empty());
    }
}

#[test]
fn stationary_wave_keeps_the_ground_object_and_the_short_ready_stage() {
    for (direction, insight, empty) in [
        (None, true, false),
        (Some("up"), true, true),
        (Some("right"), false, false),
    ] {
        let mut s = cast(direction, insight, empty);
        s.advance(780.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.motions.len(), 2);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 20018);
        if insight {
            assert!((r.motions[1].0 - 38.).abs() < 5.);
            assert!((r.objects[0].0 - 90.).abs() < 10.);
            assert!((r.end[0].0 - 346.).abs() < 10.);
        }
        assert_eq!(r.actor[0], 613.);
        assert_eq!(s.world().var("brands"), 4.);
        assert_eq!(r.contacts.len(), usize::from(!empty));
        assert!(s.world().objects().is_empty());
    }
}
