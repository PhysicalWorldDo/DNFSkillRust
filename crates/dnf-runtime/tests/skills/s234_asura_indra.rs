use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn five_targeted_discharges_and_a_burst_are_distinct_from_the_vp1_field() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut scene = Scenario::new(SkillKey::new(0, 4, 234), v).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            scene.options["brands"] = 2.into();
            scene.options["targets"] = if bag {
                json!([{"x":713,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            assert!(s.input("A", true));
            s.input("A", false);
            s.advance(3400.);
            let r = s.report();
            let caught = bag && (dir == 1 || v != 0);
            assert!(
                r.missing.is_empty() && r.refused.is_empty(),
                "{:?}",
                r.missing
            );
            assert!((r.end[0].0 - 419.).abs() < 19.5);
            if v == 1 {
                assert_eq!(r.objects.len(), 1);
                assert_eq!(r.objects[0].1, 109070314);
                assert!((r.objects[0].0 - 203.).abs() < 19.5);
                assert!((r.removals[0].0 - 1904.).abs() < 19.5, "{:?}", r.removals);
            } else {
                assert_eq!(r.objects.len(), if caught { 6 } else { 0 });
                assert!(r.objects.iter().all(|o| o.1 == 30582));
                assert_eq!(
                    r.effects
                        .iter()
                        .filter(|e| e.1.contains("indaramangsphereexplosion"))
                        .count(),
                    if caught { 2 } else { 0 }
                );
            }
            let hits = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack" || h.2 == "finish")
                .collect::<Vec<_>>();
            let expected: &[f64] = if !caught {
                &[]
            } else if v == 1 {
                &[565.]
            } else {
                &[268., 761., 1261., 1761., 2261., 2665.]
            };
            assert_eq!(hits.len(), expected.len(), "{v}/{dir}/{bag} {hits:?}");
            for (h, at) in hits.iter().zip(expected) {
                assert!((h.0 - at).abs() < 19.5, "{hits:?}");
            }
            assert_eq!(
                r.hits.iter().filter(|h| h.2 == "finish").count(),
                usize::from(caught)
            );
            assert!(s.world().objects().is_empty());
        }
    }
}
