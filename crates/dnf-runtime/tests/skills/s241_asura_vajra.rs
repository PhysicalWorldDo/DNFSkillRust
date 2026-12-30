use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;
fn cloud(v: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 241), v).unwrap();
    scene.inputs.clear();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    let mut s = Session::new(crate::media(), scene).unwrap();
    assert!(s.input("A", true));
    s.input("A", false);
    s
}

#[test]
fn regular_cloud_drops_three_independent_bolts_and_each_breaks_in_place() {
    for v in [0, 1] {
        for dir in [-1, 1] {
            let mut s = cloud(v, dir, true);
            s.advance(1170.);
            let first = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(38004))
                .unwrap();
            assert!(first.track.pose.z > 0. && first.track.pose.z < 350.);
            s.advance(1600.);
            let r = s.report();
            let bolts = r
                .objects
                .iter()
                .filter(|o| o.1 == 38004)
                .take(3)
                .collect::<Vec<_>>();
            assert_eq!(bolts.len(), 3);
            for (o, at) in bolts.iter().zip([1138., 1342., 1545.]) {
                assert!((o.0 - at).abs() < 19.5, "{bolts:?}");
            }
            assert!(!r.objects.iter().any(|o| o.1 == 109049084));
            for (key, base) in [("attack1", 1165.), ("attack2", 2222.)] {
                let hits = r
                    .hits
                    .iter()
                    .filter(|h| h.2 == key)
                    .take(3)
                    .collect::<Vec<_>>();
                assert_eq!(hits.len(), 3, "{key} {:?}", r.hits);
                for (i, h) in hits.iter().enumerate() {
                    assert!((h.0 - base - i as f64 * 203.).abs() < 19.5, "{hits:?}");
                }
            }
            assert!(r.missing.is_empty(), "{:?}", r.missing);
        }
    }
}
#[test]
fn all_three_clouds_form_during_cast_and_start_above_the_actor() {
    for v in 0..=2 {
        let mut s = cloud(v, 1, false);
        s.advance(117.);
        let list = s.world().objects();
        assert_eq!(list.len(), 1);
        let t = &list[0].track;
        assert_eq!(t.pose.z, 350.);
        assert_eq!(t.object, Some(if v == 2 { 109126668 } else { 38003 }));
        assert!(t.motion.clock.path.ends_with("vajra_start_cloud_eff.ani"));
        s.advance(1300.);
        let r = s.report();
        assert!(r.objects[0].0 < 10.);
        assert!((r.end[0].0 - 539.).abs() < 19.5);
        // Killing Wave can still emit its empty search objects.
        assert_eq!(
            r.objects.iter().filter(|o| o.1 != 0).count(),
            1,
            "{:?}",
            r.objects
        );
        assert!(r.hits.is_empty() && r.refused.is_empty() && r.missing.is_empty());
        assert!(
            s.world().objects()[0]
                .track
                .motion
                .clock
                .path
                .ends_with("vajra_maincloud_cloud.ani")
        );
    }
}
