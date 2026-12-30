use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn mark(dir: i32) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 47), 0).unwrap();
    scene.inputs.clear();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    assert!(s.input("A", true));
    s.input("A", false);
    s
}

#[test]
fn the_mark_follows_summon_one_then_activates_at_the_end_of_summon_two() {
    for dir in [-1, 1] {
        let mut s = mark(dir);
        for frame in 0..6 {
            if frame > 0 {
                s.advance(19.5);
            }
            let cast = &s.world().effects()[0].track;
            assert!(cast.motion.clock.path.ends_with("/wavemark/cast.ani"));
            assert_eq!(s.world().active().unwrap().rate, 1.943);
            assert_eq!(cast.frame, frame);
        }
        s.advance(253.5);
        assert!(s.world().effects().is_empty());
        assert!(!s.world().has("brand"));
        assert_eq!(s.world().active().unwrap().stage.motion, "summon2");
        s.advance(19.5);
        assert!(s.world().has("brand") && s.world().active().is_none());
        assert_eq!(s.world().var("brands"), 1.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty() && r.hits.is_empty());
        assert_eq!(r.releases[0].0, r.motions[1].0);
        assert!((r.end[0].0 - 363.).abs() < 10.);
        s.advance(877.5);
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(702.);
        assert_eq!(
            s.report().objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [38016]
        );
        s.reset();
        assert!(!s.world().has("brand"));
        assert_eq!(s.world().var("brands"), 0.);
    }
}

#[test]
fn interrupting_summon_two_does_not_start_brand_regeneration() {
    let mut s = mark(1);
    s.advance(234.);
    assert!(s.input("interrupt", true));
    s.advance(8000.);
    assert!(!s.world().has("brand"));
    assert_eq!(s.world().var("brands"), 0.);
}
