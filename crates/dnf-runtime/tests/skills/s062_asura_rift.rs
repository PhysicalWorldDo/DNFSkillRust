use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

const RIFT: SkillKey = SkillKey::new(0, 4, 62);
fn manual(v: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(RIFT, v).unwrap();
    scene.inputs.clear();
    scene.options["waveAttack"] = false.into();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}
fn tap(s: &mut Session, key: &str) {
    assert!(s.input(key, true), "{key}: {:?}", s.report().refused);
    s.input(key, false);
}
fn near(at: f64, native: f64) {
    assert!((at - native).abs() < 19.5, "{at} vs {native}");
}
#[test]
fn detached_rift_counts_from_creation_while_channelled_rifts_count_from_hold() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = manual(v, dir, bag);
            tap(&mut s, "A");
            s.advance(351.);
            let rift = &s.world().objects()[0].track;
            assert_eq!(rift.pose.x, 613. + 200. * f64::from(dir));
            assert_eq!(rift.scale, if v == 1 { 1.2 } else { 1. });
            s.advance(3200.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.objects[0].1, 109073694);
            near(r.objects[0].0, if v == 1 { 125. } else { 150. });
            near(r.end[0].0, if v == 1 { 250. } else { 2693. });
            let hits = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack")
                .collect::<Vec<_>>();
            assert_eq!(hits.len(), usize::from(dir == 1 && bag));
            if let Some(h) = hits.first() {
                near(h.0, if v == 1 { 2212. } else { 2510. });
            }
            near(r.removals[0].0, if v == 1 { 3020. } else { 3317. });
            assert!(s.world().timer("rift").is_none());
        }
    }
}
#[test]
fn attack_during_start_is_queued_only_for_channelled_forms() {
    for v in 0..=2 {
        let mut s = manual(v, 1, true);
        tap(&mut s, "A");
        s.advance(220.);
        s.input("X", true);
        s.input("X", false);
        s.advance(1200.);
        let r = s.report();
        if v == 1 {
            assert!(s.world().timer("rift").is_some());
            assert!(r.hits.is_empty());
        } else {
            assert!(s.world().timer("rift").is_none());
            assert!(r.refused.is_empty());
            near(r.motions[1].0, 388.);
            near(r.hits[0].0, 476.);
            near(r.end[0].0, 659.);
            near(r.removals[0].0, 1286.);
        }
    }
}
#[test]
fn request_after_first_normal_swing_keeps_the_fired_wave() {
    for v in 0..=2 {
        let mut s = manual(v, 1, true);
        tap(&mut s, "X");
        s.advance(124.);
        assert!(s.press_skill(RIFT, v));
        s.input("A", false);
        s.advance(400.);
        let r = s.report();
        assert_eq!(r.end[0].2, "chain");
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [38016, 109073694]
        );
        assert!(r.refused.is_empty());
    }
}
