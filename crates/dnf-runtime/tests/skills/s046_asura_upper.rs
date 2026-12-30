use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

#[test]
fn asura_upper_arc_holds_the_offset_last_cel_until_recovery() {
    for (dir, empty, hit) in [(1, false, true), (1, true, false), (-1, false, false)] {
        let mut scene = Scenario::new(SkillKey::new(0, 4, 46), 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            json!([])
        } else {
            json!([{"x":713, "y":255, "mode":"lock"}])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        let stop = if hit { 97.5 } else { 0. };
        for (at, frame) in [(117., 0), (156., 1), (195., 2), (234., 3), (370.5, 3)] {
            s.play_to(at + stop);
            let body = s.world().active().unwrap();
            let [arc] = s.world().effects() else {
                panic!("expected one arc at {at}")
            };
            assert_eq!(arc.track.rate, body.rate);
            assert_eq!(arc.track.frame, frame);
            assert_eq!(arc.track.pose.x, body.previous.x + 5. * f64::from(dir));
            assert_eq!(arc.track.pose.z, 18.);
            assert_eq!(arc.track.pose.dir, dir);
        }
        s.play_to(600.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 38016);
        assert_eq!(r.objects[0].0, r.effects[0].0);
        assert_eq!(r.releases[0].0, r.end[0].0);
        assert_eq!(r.hits.len(), if hit { 2 } else { 0 });
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    }
}
