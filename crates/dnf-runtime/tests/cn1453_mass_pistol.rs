//! Mass Pistol splits at the actual contact, and at the release state
//! snapshotted before the first pose. Clocks below reference state_enter.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn start(release: bool, targets: serde_json::Value) -> Session {
    let key = SkillKey::new(14, 5, 300);
    let mut scene = Scenario::new(key, 0).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = targets;
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    if release {
        assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
        s.input("A", false);
        s.advance(4300.);
        s.drain_events();
    }
    assert_eq!(s.world().flag("infighterAggressive"), release);
    assert!(s.press_skill(key, 0));
    s.input("A", false);
    s.advance(4.);
    assert!(s.world().active().unwrap().stage.armor);
    s
}

fn close(t: f64, expected: f64) {
    assert!((t - expected).abs() <= 10., "{t} vs {expected}");
}

#[test]
fn the_first_actual_contact_unlocks_the_shockwave_even_if_other_targets_are_further_away() {
    // ICE222x02, single target. BAG219x02 also touched a room prop on B.
    let mut s = start(false, json!([{"dx":100,"mode":"lock"}]));
    let origin = s.world().actor().pose.x;
    s.advance(147.);
    let t = s.world().active().unwrap();
    assert!(t.freeze > 0.);
    assert_eq!(t.pose.x - origin, 15.);
    s.advance(1240.);
    let r = s.report();
    assert!(r.missing.is_empty());
    assert_eq!(r.contacts.len(), 2);
    let begin = r.begin.last().unwrap().0;
    for (a, b) in [(130.758, 588.328), (128.345, 592.156)] {
        close(r.contacts[0].0 - begin, a);
        close(r.contacts[1].0 - begin, b);
    }
    for idle in [1089.578, 1095.447] {
        close(r.end.last().unwrap().0 - begin, idle);
    }
    assert!((s.world().actor().pose.x - origin + 3.).abs() <= 1.);

    let mut s = start(
        false,
        json!([{"dx":100,"mode":"lock"},{"dx":275,"mode":"lock"}]),
    );
    s.advance(1400.);
    let hits = s.report().contacts;
    assert_eq!(hits.len(), 3);
    assert_ne!(hits[1].1, hits[2].1);
    assert_eq!(hits[1].0, hits[2].0);
}

#[test]
fn a_miss_is_a_single_motion_and_never_seeks_a_target_with_the_finisher() {
    for targets in [
        json!([]),
        json!([{"dx":275}]),
        json!([{"dx":100,"mode":"immune"}]),
    ] {
        let mut s = start(false, targets);
        let origin = s.world().actor().pose.x;
        s.advance(560.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose.x - origin, 15.);
        let r = s.report();
        assert!(r.contacts.is_empty() && r.hits.is_empty());
        let end = r.end[0].0 - r.begin[0].0;
        // AIR220x02 and AIR221x01, different room positions.
        close(end, 549.286);
        close(end, 553.067);
    }
}

#[test]
fn the_released_wave_does_not_charge_its_hit_stop_on_a_miss() {
    for hit in [false, true] {
        let mut s = start(
            true,
            if hit {
                json!([{"dx":100,"mode":"lock"}])
            } else {
                json!([])
            },
        );
        let x = s.world().actor().pose.x;
        s.advance(354.);
        let t = s.world().active().unwrap();
        assert!(t.stage.motion.ends_with("atmasspistolaggresive_body.ani"));
        assert_eq!(t.freeze > 0., hit);
        s.advance(1140.);
        assert_eq!(s.world().actor().pose.x, x);
        let r = s.report();
        let begin = r.begin.last().unwrap().0;
        let end = r.end.last().unwrap().0 - begin;
        let contacts: Vec<_> = r.contacts.iter().filter(|row| row.0 >= begin).collect();
        assert_eq!(contacts.len(), usize::from(hit));
        if hit {
            // REDBAG224x00 and REDICE235x00, both after 315.
            close(contacts[0].0 - begin, 333.216);
            close(contacts[0].0 - begin, 332.895);
            close(contacts[0].0 - begin, 335.064);
            close(end, 1185.368);
            close(end, 1186.269);
            close(end, 1189.906);
        } else {
            close(end, 989.730); // REDAIR223x00
        }
    }
}
