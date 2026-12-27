//! The 7142 single casts used a lightsabre. Short sword inputs exercise
//! the training controls separately from those recordings.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

const UPPER: SkillKey = SkillKey::new(0, 1, 46);
const ARC: &str = "character/swordman/effect/animation/upperslash1.ani";

fn scene(dir: i32, empty: bool) -> Scenario {
    let mut s = Scenario::new(UPPER, 0).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713, "y":255, "dir":1, "mode":"lock", "hp":4675375616_i64}])
    };
    s
}

#[test]
fn lightsabre_slide_pauses_on_contact_and_reaches_the_recorded_endpoint() {
    let media = crate::media();
    let mut s = Session::new(media, scene(1, false)).unwrap();
    assert!(s.press_skill(UPPER, 0));
    assert!(s.world().active().unwrap().stage.armor);
    s.advance(39.);
    s.input("A", false);
    // The two 7142 collision queries read x=622 and 623. Both reach
    // x=626 on body frame 3, then x=645 at the return to idle.
    s.advance(39.);
    let contact = s.world().actor().pose.x;
    assert!([622., 623.].contains(&contact));
    s.advance(39.);
    assert_eq!(s.world().actor().pose.x, contact);
    s.advance(39.);
    assert_eq!(s.world().actor().pose.x, 626.);
    s.advance(3500.);
    assert_eq!(s.world().actor().pose.x, 645.);
    let r = s.report();
    assert_eq!(r.begin, [(0., 46)]);
    assert_eq!(r.hits, [(63.375, "1".into(), "attack1".into(), 0)]);
    assert_eq!(r.contacts, [(63.375, "1".into())]);
    assert_eq!(r.costs, [(0., 0, 0, Some(1800.))]);
    assert_eq!(r.end, [(399.75, 46, "complete".into())]);
    assert!(r.objects.is_empty() && r.refused.is_empty() && r.missing.is_empty());
}

#[test]
fn lightsabre_arc_uses_the_body_rate_and_keeps_its_last_frame_until_idle() {
    let media = crate::media();
    let mut s = Session::new(media, scene(1, false)).unwrap();
    // layer_insert initially says 100%, but layer_present and frames
    // 1..3 all read 162.9%. The last cel is still visible after 375 ms.
    for (at, frame) in [(156., 0), (195., 1), (234., 2), (253.5, 3), (390., 3)] {
        s.play_to(at);
        let body = s.world().active().unwrap();
        let [arc] = s.world().effects() else {
            panic!("expected a single UpperSlash1 at {at}");
        };
        assert_eq!(arc.track.motion.clock.path, ARC);
        assert_eq!(arc.track.origin.cast, body.origin.cast);
        assert_eq!(arc.depth, 1);
        assert_eq!(arc.track.rate, body.rate);
        assert_eq!(arc.track.frame, frame, "at {at}");
    }
    s.play_to(409.5);
    let r = s.report();
    assert_eq!(r.effects, [(156., ARC.into())]);
    assert_eq!(r.releases, [(399.75, ARC.into())]);
    assert!(s.world().active().is_none() && s.world().effects().is_empty());
}

#[test]
fn missing_the_bag_preserves_the_slide_and_arc_without_hit_stop() {
    let media = crate::media();
    // The left-facing takes still have the right-hand bag at x=713.
    for (dir, empty, end_x) in [(1, true, 645.), (-1, false, 581.)] {
        let mut s = Session::new(media.clone(), scene(dir, empty)).unwrap();
        s.play_to(312.);
        let [arc] = s.world().effects() else {
            panic!("missing late arc, dir={dir}");
        };
        assert_eq!(arc.track.frame, 3);
        assert_eq!(arc.track.pose.dir, dir);
        s.play_to(3500.);
        let pose = s.world().actor().pose;
        assert_eq!((pose.x, pose.y, pose.z, pose.dir), (end_x, 255., 0., dir));
        let r = s.report();
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
        assert_eq!(r.effects, [(92.625, ARC.into())]);
        assert_eq!(r.releases, [(336.375, ARC.into())]);
        assert_eq!(r.end, [(336.375, 46, "complete".into())]);
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn interrupted_arc_clears_immediately_and_reset_restores_the_cast() {
    let media = crate::media();
    let mut scene = scene(1, false);
    scene.options["mp"] = 0.into();
    scene.options["cubes"] = 0.into();
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(312.);
    assert_eq!(s.world().effects().len(), 1);
    assert!(s.input("interrupt", true));
    assert_eq!(s.report().releases, [(312., ARC.into())]);
    assert!(s.world().effects().is_empty());
    assert!(!s.press_skill(UPPER, 0));
    assert_eq!(s.report().refused, [(312., "cooldown".into())]);
    assert_eq!(s.report().costs.len(), 1);
    s.reset();
    assert!(s.events().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.world().actor().pose.x, 613.);
    s.play_to(450.);
    assert_eq!(s.report().releases, [(399.75, ARC.into())]);
    assert!(s.input("left", true));
    s.advance(78.);
    s.input("left", false);
    assert!(s.world().actor().pose.x < 645.);
    s.advance(1500.);
    assert!(s.press_skill(UPPER, 0));
    s.input("A", false);
    s.advance(600.);
    let r = s.report();
    assert_eq!((r.begin.len(), r.costs.len(), r.releases.len()), (2, 2, 2));
    assert_eq!(r.hits.len(), 1);
    assert!(s.world().active().is_none() && s.world().effects().is_empty());
}

#[test]
fn a_short_sword_follow_up_replaces_the_opening_arc_without_a_second_cast() {
    let media = crate::media();
    for rank in [2, 3] {
        let mut scene = scene(1, false);
        scene.options["weapon"] = "short".into();
        scene.options["passives"] = json!({"12":rank});
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(125.);
        assert_eq!(s.press_skill(UPPER, 0), rank == 3);
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 46)]);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(r.effects.iter().filter(|(_, p)| p == ARC).count(), 1);
        assert_eq!(r.releases.iter().filter(|(_, p)| p == ARC).count(), 1);
        if rank == 3 {
            let next = r.motions[1].0;
            assert!(r.motions[1].1.ends_with("/upperslashafter.ani"));
            assert!(r.releases.iter().any(|(at, p)| p == ARC && *at <= next));
            assert!(
                r.effects
                    .iter()
                    .any(|(at, p)| p.ends_with("/upperslash2.ani") && *at >= next)
            );
            assert_eq!(r.hits[1].2, "attack2");
            assert!(r.refused.is_empty());
        } else {
            assert_eq!(r.motions.len(), 1);
            assert_eq!(r.hits.len(), 1);
            assert!(
                !r.effects
                    .iter()
                    .any(|(_, p)| p.ends_with("/upperslash2.ani"))
            );
            assert_eq!(r.refused[0].1, "busy");
        }
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}
