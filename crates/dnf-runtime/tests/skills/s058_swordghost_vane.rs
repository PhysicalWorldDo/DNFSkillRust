use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn fixed_target_stops_the_attempt_but_never_starts_the_wheel() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut scene = Scenario::new(SkillKey::new(0, 5, 58), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(156.);
        let body = s.world().active().unwrap();
        assert!((body.rate - 1.086).abs() < 1e-6);
        assert_eq!(s.world().effects().len(), 2);
        assert!(
            s.world()
                .effects()
                .iter()
                .all(|fx| fx.track.rate == body.rate)
        );
        s.play_to(500.);
        let r = s.report();
        let contact = bag && dir == 1;
        assert_eq!(r.contacts.len(), usize::from(contact));
        assert!(r.objects.is_empty() && r.hits.is_empty());
        assert_eq!(r.motions.len(), 1);
        assert!((r.end[0].0 - if contact { 392. } else { 321. }).abs() < 19.5);
        assert_eq!(r.releases.len(), 2);
        assert!(r.releases.iter().all(|e| e.0 == r.end[0].0));
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}
