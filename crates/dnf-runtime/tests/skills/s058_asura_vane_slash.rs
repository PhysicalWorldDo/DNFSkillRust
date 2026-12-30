use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn start(dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 58), 0).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}
fn near(at: f64, reference: f64) {
    assert!((at - reference).abs() < 19.5, "{at} vs {reference}");
}

#[test]
fn grab_carries_the_paused_layers_into_the_normal_speed_wheel() {
    let mut s = start(1, true);
    s.play_to(136.5);
    let layers = s.world().effects();
    assert_eq!(layers.len(), 2);
    let ids = layers
        .iter()
        .map(|e| e.track.origin.entity)
        .collect::<Vec<_>>();
    for fx in layers {
        assert_eq!(fx.track.rate, 1.943);
        assert_eq!(fx.track.frame, 1);
    }
    s.play_to(253.5);
    for id in ids {
        let layer = &s
            .world()
            .effects()
            .iter()
            .find(|e| e.track.origin.entity == id)
            .unwrap()
            .track;
        assert_eq!(layer.rate, 1.);
        assert_eq!(layer.frame, 3);
    }
    s.play_to(2000.);
    let r = s.report();
    assert!(r.missing.is_empty() && r.refused.is_empty());
    near(r.motions[1].0, 185.);
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.objects[0].1, 109137243);
    near(r.objects[0].0, 188.);
    near(r.removals[0].0, 1684.);
    near(r.end[0].0, 1767.);
    let hits = r
        .hits
        .iter()
        .filter(|h| matches!(h.2.as_str(), "attack1" | "attack2" | "finish"))
        .collect::<Vec<_>>();
    assert_eq!(hits.len(), 7);
    for (h, at) in hits.iter().zip([69., 469., 549., 689., 833., 976., 1121.]) {
        near(h.0, at);
    }
    for (path, at) in [
        ("/upper.ani", 375.),
        ("/dust.ani", 446.),
        ("/smash.ani", 911.),
        ("/vaneslashnormal.ani", 480.),
    ] {
        near(
            r.releases.iter().find(|e| e.1.ends_with(path)).unwrap().0,
            at,
        );
    }
    assert!(s.world().effects().is_empty());
}
#[test]
fn missed_attempt_has_no_wheel_or_lingering_layers() {
    for (dir, bag) in [(-1, true), (1, false)] {
        let mut s = start(dir, bag);
        s.play_to(214.5);
        let r = s.report();
        assert_eq!(r.motions.len(), 1);
        assert!(r.objects.is_empty() && r.contacts.is_empty());
        near(r.end[0].0, 181.);
        assert_eq!(r.releases.len(), 2);
        for e in &r.releases {
            near(e.0, 186.);
        }
        assert!(s.world().effects().is_empty());
    }
}
