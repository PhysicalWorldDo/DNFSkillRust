use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn trace_retires_after_five_intervals_before_actor_changes_pose() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut scene = Scenario::new(SkillKey::new(0, 4, 335), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(3100.);
        let r = s.report();
        assert!(r.refused.is_empty());
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [109063162, 109061704]
        );
        assert!((r.removals[0].0 - 894.).abs() < 10., "{:?}", r.removals);
        assert!(r.removals[0].0 < r.motions[2].0);
        assert!((r.removals[1].0 - 2907.).abs() < 19.5);
        assert!((r.end[0].0 - 1665.).abs() < 19.5);
        let hits = r
            .hits
            .iter()
            .filter(|h| matches!(h.2.as_str(), "attack" | "finish"))
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), if bag { 6 } else { 0 });
        for (h, at) in hits.iter().zip([146., 295., 445., 596., 744., 1277.]) {
            assert!((h.0 - at).abs() < 19.5);
        }
        assert!(s.world().objects().is_empty());
    }
}
