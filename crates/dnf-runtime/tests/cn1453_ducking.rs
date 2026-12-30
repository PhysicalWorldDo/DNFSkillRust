//! CN 7142 DuckingStep. Positions are title coordinates relative to the
//! weapon rack, divided by the 2.4 px per room unit render scale.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));
const STEP: SkillKey = SkillKey::new(14, 5, 293);

fn cast(dir: i32, contact: bool) -> Session {
    let mut scene = Scenario::new(STEP, 0).unwrap();
    scene.options["x"] = json!(800.);
    scene.options["dir"] = json!(dir);
    scene.options["targets"] = if contact {
        json!([{"x": 800 + 100 * dir, "y": 255, "mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

#[test]
fn dash_brakes_before_turning_and_is_invulnerable_only_while_low() {
    for dir in [-1, 1] {
        let mut s = cast(dir, false);
        let sign = f64::from(dir);
        for (ms, distance) in [(32., 92.), (60., 150.), (96., 192.), (116., 200.)] {
            s.play_to(ms);
            let t = s.world().active().unwrap();
            assert!(t.stage.invincible, "dash {ms} ms");
            assert_eq!(i32::from(t.pose.dir), dir);
            assert!(
                ((t.pose.x - 800.) * sign - distance).abs() < 1.1,
                "{ms} {:?}",
                t.pose
            );
            assert!(dnf_sim::world::attack_bounds(t).is_empty());
        }
        s.play_to(128.);
        let t = s.world().active().unwrap();
        assert_eq!(i32::from(t.pose.dir), -dir);
        assert_eq!(t.pose.x, 800. + sign * 200.);
        assert!(!t.stage.invincible);
        assert!(dnf_sim::world::attack_bounds(t).is_empty());
        for ms in [144., 220.] {
            s.play_to(ms);
            let t = s.world().active().unwrap();
            assert!(!dnf_sim::world::attack_bounds(t).is_empty(), "{ms}");
            assert_eq!(t.freeze, 0.);
        }
        s.play_to(550.);
        assert!(s.report().contacts.is_empty());
        assert!((s.report().end[0].0 - 237.1021).abs() <= 10.);
    }
}

#[test]
fn only_the_turning_jab_connects_and_adds_the_hit_stop() {
    for dir in [-1, 1] {
        let mut s = cast(dir, true);
        s.play_to(152.);
        let t = s.world().active().unwrap();
        assert!(t.freeze > 0.);
        assert_eq!(t.frame, 1);
        s.play_to(520.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 1, "{:?}", r.contacts);
        // BAG191, FAR196, ICE201, ICE202 and GOB202, measured from state entry.
        for (hit, idle) in [
            (139.3178, 261.3498),
            (144.2479, 270.409),
            (140.5761, 270.3776),
            (138.6843, 267.5293),
            (141.4589, 267.7288),
        ] {
            assert!((r.contacts[0].0 - hit).abs() <= 10., "{:?}", r.contacts);
            assert!((r.end[0].0 - idle).abs() <= 10., "{:?}", r.end);
        }
        assert_eq!(s.world().actor().pose.x, 800. + f64::from(dir) * 200.);
        assert_eq!(i32::from(s.world().actor().pose.dir), -dir);
    }
}

#[test]
fn a_punch_can_follow_the_turning_jab_during_its_stop_but_not_the_low_dash() {
    // K217: G → D +110 has no combo. +162 already produces two combo
    // trails, as do +207/+248. The earlier hit must survive cancellation.
    let combo = SkillKey::new(14, 5, 292);
    for (at, accepted) in [(110., false), (162., true), (207., true), (248., true)] {
        let mut s = cast(1, true);
        s.play_to(at);
        let t = s.world().active().unwrap();
        if at == 162. {
            assert!(t.freeze > 0.);
        }
        let paid = s.world().cooldown(293);
        assert_eq!(s.press_skill(combo, 0), accepted, "input at {at}");
        assert_eq!(s.world().cooldown(293), paid);
        s.input("A", false);
        if accepted {
            assert_eq!(s.world().active().unwrap().skill(), 292);
            assert_eq!(s.world().actor().pose.dir, -1);
            assert_eq!(s.report().contacts.len(), 1);
            assert!(s.world().cooldown(292) > 0.);
        } else {
            assert_eq!(s.world().active().unwrap().skill(), 293);
            assert_eq!(s.world().cooldown(292), 0.);
        }
        s.advance(1400.);
        assert_eq!(s.report().begin.len(), if accepted { 2 } else { 1 });
    }
    let mut locked = Scenario::new(STEP, 0).unwrap();
    locked.options["passives"] = json!({"284": 0});
    let mut s = Session::new(Arc::clone(&MEDIA), locked).unwrap();
    s.play_to(162.);
    assert!(!s.press_skill(combo, 0));
    assert_eq!(s.world().active().unwrap().skill(), 293);
}
