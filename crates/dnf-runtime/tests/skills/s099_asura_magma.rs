use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn instant_and_delayed_cracks_have_separate_back_and_damage_objects() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut scene = Scenario::new(SkillKey::new(0, 4, 99), v).unwrap();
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
            let delay = if v == 1 { 0. } else { 2000. };
            s.advance(253.5 + delay);
            let objects = s.world().objects();
            assert_eq!(objects.len(), 2);
            for (o, tail) in objects.iter().zip(["back00.ani", "back04.ani"]) {
                assert!(
                    o.track.motion.clock.path.ends_with(tail),
                    "{}",
                    o.track.motion.clock.path
                );
                assert_eq!(o.track.pose.x, 613. + 250. * f64::from(dir));
                assert_eq!(o.track.pose.y, 254.);
            }
            s.advance(1700.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [109073696, 109073697]
            );
            assert!((r.objects[1].0 - 195. - delay).abs() < 19.5);
            assert!((r.end[0].0 - 524.).abs() < 19.5);
            assert_eq!(r.removals.len(), 2);
            assert!((r.removals[0].0 - 1564. - delay).abs() < 19.5);
            assert!((r.removals[1].0 - 1740. - delay).abs() < 19.5);
            let has_target = bag && (dir == 1 || v == 2);
            let field = r.hits.iter().filter(|h| h.2 == "attack").count();
            assert_eq!(field, if has_target && v != 1 { 8 } else { 0 });
            let finish = r
                .hits
                .iter()
                .filter(|h| h.2 == "finish")
                .collect::<Vec<_>>();
            assert_eq!(finish.len(), if has_target { 4 } else { 0 });
            for (i, h) in finish.iter().enumerate() {
                assert!(
                    (h.0 - delay - 287. - i as f64 * 100.).abs() < 19.5,
                    "{finish:?}"
                );
            }
            let bottom = r
                .releases
                .iter()
                .filter(|e| e.1.ends_with("/firewaveexvpbottomloop_00.ani"))
                .collect::<Vec<_>>();
            assert_eq!(bottom.len(), usize::from(v == 2));
            if v == 2 {
                assert!((bottom[0].0 - 2201.).abs() < 19.5);
            }
            assert!(s.world().objects().is_empty());
        }
    }
}
