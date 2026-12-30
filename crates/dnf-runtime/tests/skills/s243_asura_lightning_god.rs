use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn judgment_keeps_seventy_ms_pulses_after_the_caster_returns_to_idle() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut scene = Scenario::new(SkillKey::new(0, 4, 243), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if bag {
            json!([{"x":713,"y":255,"mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(6600.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [25631, 109116383]
        );
        assert!((r.end[0].0 - 1086.).abs() < 19.5);
        assert_eq!(
            r.hits.iter().filter(|h| h.2 == "attack").count(),
            usize::from(dir == 1 && bag)
        );
        let hits = r
            .hits
            .iter()
            .filter(|h| h.2 == "finish")
            .map(|h| h.0)
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), if bag { 5 } else { 0 });
        for (i, t) in hits.iter().enumerate() {
            assert!((t - 3494. - i as f64 * 70.).abs() < 10., "{hits:?}");
        }
        assert!((r.removals[0].0 - 3841.).abs() < 10., "{:?}", r.removals);
        assert!((r.removals[1].0 - 6450.).abs() < 19.5);
        assert!(s.world().objects().is_empty());
    }
}
