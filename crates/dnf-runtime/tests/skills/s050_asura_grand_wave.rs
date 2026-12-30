use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

const WAVE: SkillKey = SkillKey::new(0, 4, 50);

#[test]
fn insight_fires_on_the_first_slash_update_on_tap_and_hold() {
    for hold in [39., 720.] {
        let mut scene = Scenario::new(WAVE, 0).unwrap();
        scene.inputs.clear();
        scene.options["brands"] = 1.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        assert!(s.press_skill(WAVE, 0));
        s.advance(hold);
        s.input("A", false);
        s.advance(1800.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 38007);
        assert!((r.objects[0].0 - 164.).abs() < 10.);
        let hits = r
            .hits
            .iter()
            .filter(|h| h.2 == "ChargeAttack")
            .map(|h| h.0)
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), 3);
        for (at, native) in hits.iter().zip([170., 404., 634.]) {
            assert!((at - native).abs() < 19.5, "{hits:?}");
        }
        assert!((r.end[0].0 - 476.).abs() < 19.5);
        assert!((r.removals[0].0 - 1570.).abs() < 19.5, "{:?}", r.removals);
        assert_eq!(s.world().var("brands"), 3.);
    }
}

#[test]
fn disabling_the_charge_passive_keeps_the_small_wave_and_no_bonus_brands() {
    let mut scene = Scenario::new(WAVE, 0).unwrap();
    scene.options["passives"] = json!({"51":0});
    scene.options["brands"] = 1.into();
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(2000.);
    let r = s.report();
    assert_eq!(r.objects[0].1, 38006);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "attack").count(), 1);
    assert_eq!(s.world().var("brands"), 1.);
}
