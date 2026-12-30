use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn upper_body_owns_an_unshifted_arc_through_recovery() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut scene = Scenario::new(SkillKey::new(0, 5, 46), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        let hit = dir == 1 && bag;
        s.play_to(if hit { 390. } else { 331.5 });
        let body = s.world().active().unwrap();
        assert_eq!(body.stage.motion, "254");
        let [arc] = s.world().effects() else {
            panic!("upper arc ended early")
        };
        assert_eq!(arc.track.rate, 1.605);
        assert_eq!(arc.track.frame, 3);
        assert_eq!(arc.track.pose.z, 0.);
        assert_eq!(arc.track.pose.x, body.previous.x);
        s.play_to(600.);
        let r = s.report();
        assert_eq!(r.hits.len(), usize::from(hit));
        assert_eq!(r.actor[0], 613. + 31. * f64::from(dir));
        assert_eq!(r.releases.len(), 1);
        assert_eq!(r.releases[0].0, r.end[0].0);
        assert!((r.end[0].0 - if hit { 414. } else { 342. }).abs() < 19.5);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn without_swordghost_power_the_standard_swing_keeps_its_own_layer() {
    let mut scene = Scenario::new(SkillKey::new(0, 5, 46), 0).unwrap();
    scene.options["passives"] = json!({"281":0});
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(234.);
    assert_eq!(s.world().active().unwrap().stage.motion, "attack3");
    assert_eq!(s.world().effects()[0].track.rate, 1.);
}
