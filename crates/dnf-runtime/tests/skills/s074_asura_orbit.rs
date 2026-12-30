use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn start(v: u32, dir: i32, bag: bool, brands: u32) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 74), v).unwrap();
    scene.inputs.clear();
    scene.options["brands"] = brands.into();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    let mut s = Session::new(crate::media(), scene).unwrap();
    assert_eq!(s.input("A", true), brands > 0);
    s.input("A", false);
    s
}
fn near(at: f64, native: f64) {
    assert!((at - native).abs() < 19.5, "{at} vs {native}");
}

#[test]
fn normal_and_accelerated_clocks_have_fifteen_pulses_and_one_burst() {
    for v in 0..=2 {
        let detached = v == 2;
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = start(v, dir, bag, 5);
            s.advance(409.5);
            assert_eq!(s.world().var("brands"), 0.);
            for o in s.world().objects() {
                assert_eq!(o.track.pose.x, 613. + f64::from(dir) * 200.);
            }
            s.advance(3000.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            near(r.end[0].0, if detached { 119. } else { 2422. });
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [109064057, 109073692, 109073693]
            );
            near(r.objects[1].0, 311.);
            near(r.objects[2].0, if detached { 1800. } else { 2175. });
            for ((at, _), reference) in r.removals.iter().zip(if detached {
                [1740., 2101., 2827.]
            } else {
                [2119., 2475., 3207.]
            }) {
                near(*at, reference);
            }
            assert_eq!(r.removals.len(), 3);
            let hits = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack")
                .collect::<Vec<_>>();
            let finish = r
                .hits
                .iter()
                .filter(|h| h.2 == "finish")
                .collect::<Vec<_>>();
            // VP1 reaches the back edge of the fixed bag even facing left.
            if (dir == 1 || v == 1) && bag {
                assert_eq!(hits.len(), 15);
                for (i, h) in hits.iter().enumerate() {
                    near(h.0, 319. + i as f64 * if detached { 95. } else { 120. });
                }
                assert_eq!(finish.len(), 1);
                near(finish[0].0, if detached { 1808. } else { 2190. });
            } else {
                assert!(
                    hits.is_empty() && finish.is_empty(),
                    "{v}/{dir} {bag}: {:?}",
                    r.hits
                );
            }
            assert!(s.world().timer("orbit").is_none());
        }
    }
}
#[test]
fn jump_shrinks_channelled_spheres_but_does_not_cancel_a_detached_one() {
    for v in 0..=2 {
        let mut s = start(v, 1, true, 5);
        s.advance(850.);
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.advance(78.);
        assert!(s.world().timer("orbit").is_some());
        if v == 2 {
            assert_eq!(s.world().active().unwrap().stage.motion, "jump");
        }
        s.advance(2450.);
        let r = s.report();
        let bursts = r
            .objects
            .iter()
            .filter(|o| o.1 == 109073693)
            .collect::<Vec<_>>();
        assert_eq!(bursts.len(), 1);
        near(bursts[0].0, if v == 2 { 1805. } else { 1152. });
        assert_eq!(
            r.hits.iter().filter(|h| h.2 == "attack").count(),
            if v == 2 { 15 } else { 7 }
        );
        if v != 2 {
            near(r.end[0].0, 1399.);
            near(r.removals[1].0, 1452.);
        }
    }
}
#[test]
fn no_brands_means_no_sphere() {
    let mut s = start(0, 1, true, 0);
    s.advance(500.);
    assert!(s.report().objects.is_empty());
    assert_eq!(s.report().refused[0].1, "brands");
}
