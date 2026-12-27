//! Weapon Master Bloodlust, 7142. Turning the actor leaves the bag at x=713.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};

const BLOODLUST: SkillKey = SkillKey::new(0, 1, 31);

fn session(dir: i32, targets: Value) -> Session {
    let mut scene = Scenario::new(BLOODLUST, 0).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = targets;
    Session::new(crate::media(), scene).unwrap()
}

fn shakes(s: &Session) -> Vec<(f64, f64, f64)> {
    s.events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Shake { power, duration } => Some((e.time, power, duration)),
            _ => None,
        })
        .collect()
}

#[test]
fn fixed_bag_shakes_once_on_the_burst_and_only_the_object_settles() {
    let mut s = session(1, json!([{"x":713,"mode":"lock"}]));
    s.play_to(585.);
    assert_eq!(s.world().screen_shake(), [0.; 2]);
    assert!(s.report().hits.is_empty());
    s.play_to(663.);
    let r = s.report();
    assert_eq!(r.objects, [(619.125, 20049)]);
    assert_eq!(shakes(&s), [(r.objects[0].0, 2., 400.)]);
    assert_ne!(s.world().screen_shake(), [0.; 2]);
    let burst = &s.world().objects()[0].track;
    assert_eq!(
        [burst.pose.x, burst.pose.y, burst.pose.z],
        [665., 256., 98.]
    );
    assert_eq!(r.contacts, [(107.25, "1".into()), (624., "1".into())]);
    assert_eq!(r.hits, [(624., "1".into(), "boom1fail".into(), 0)]);
    assert_eq!(s.world().targets()[0].pose.x, 713.);
    assert!(s.world().targets()[0].statuses.is_empty());
    s.play_to(1248.);
    assert_eq!(s.world().screen_shake(), [0.; 2]);
    assert_eq!(shakes(&s).len(), 1);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.report().hits.len(), 1);
    assert!(s.report().missing.is_empty());
}

#[test]
fn empty_room_and_turning_away_do_not_start_the_burst() {
    for (dir, targets) in [(1, json!([])), (-1, json!([{"x":713,"mode":"lock"}]))] {
        let mut s = session(dir, targets);
        s.play_to(1500.);
        let r = s.report();
        assert_eq!(r.motions.len(), 1);
        assert_eq!(r.end, [(341.25, 31, "complete".into())]);
        assert!(r.contacts.is_empty() && r.hits.is_empty());
        assert!(r.objects.is_empty() && r.effects.is_empty() && shakes(&s).is_empty());
        assert_eq!(r.costs, [(0., 202, 0, Some(5400.))]);
    }
}

#[test]
fn fixed_bag_absorption_starts_at_the_hold_marker_and_ends_with_the_actor() {
    for dir in [1, -1] {
        let mut s = session(dir, json!([{"dx":100,"mode":"lock"}]));
        s.play_to(97.5);
        assert!(s.world().effects().is_empty());
        s.play_to(156.);
        let w = s.world();
        assert_eq!(w.effects().len(), 1);
        let hand = &w.effects()[0].track;
        assert!(
            hand.motion
                .clock
                .path
                .ends_with("/bloodlustgrabcannon_00.ani")
        );
        assert_eq!(hand.pose.x, 613. + 52. * f64::from(dir));
        assert_eq!((hand.pose.y, hand.pose.z, hand.pose.dir), (256., 98., dir));
        assert_eq!(hand.rate, 1.);
        assert_eq!(hand.frame_start(4), 128.);
        assert_eq!(s.report().effects[0].0, s.report().motions[1].0);
        s.play_to(1053.);
        let r = s.report();
        assert!(
            r.releases
                .iter()
                .any(|(at, p)| *at == r.end[0].0 && p.ends_with("/bloodlustgrabcannon_00.ani"))
        );
    }
}

#[test]
fn five_burst_layers_follow_the_object_through_hit_stop() {
    let mut s = session(1, json!([{"x":713,"mode":"lock"}]));
    s.play_to(663.);
    let w = s.world();
    let burst = &w.objects()[0].track;
    assert_eq!(w.effects().len(), 6);
    for (i, fx) in w.effects()[1..].iter().enumerate() {
        assert!(
            fx.track
                .motion
                .clock
                .path
                .ends_with(&format!("/grabblastbloodbig{}.ani", i + 2))
        );
        assert_eq!(fx.track.origin.cast, burst.origin.cast);
        assert_eq!(fx.depth, i as i32 + 1);
        assert_eq!(fx.track.pose, burst.pose);
        assert_eq!(fx.track.frame, 0);
        assert_eq!(fx.track.angle_rad, 0.);
        assert_eq!(fx.track.scale, 1.);
    }
    s.play_to(741.);
    assert_eq!(s.world().effects().len(), 6);
    s.play_to(819.);
    assert_eq!(s.world().effects().len(), 5);
    s.play_to(1053.);
    assert_eq!(s.world().effects().len(), 2);
    s.play_to(1209.);
    assert_eq!(s.report().releases.len(), 6);
    assert!(s.world().effects().is_empty());
}

// These are simulation counterexamples. The 7142 recordings use a fixed bag.
#[test]
fn mobile_target_is_pulled_in_and_released_without_the_failed_grab_flash() {
    for dir in [-1, 1] {
        let mut s = session(dir, json!([{"dx":100,"mode":"mobile"}]));
        s.play_to(195.);
        let target = &s.world().targets()[0];
        assert_eq!(target.pose.x, 613. + f64::from(dir) * 60.);
        assert_eq!(target.state, "held");
        assert_eq!(target.statuses["grab"], s.report().motions[1].0 + 500.);
        s.play_to(1248.);
        let r = s.report();
        assert_eq!(r.objects, [(619.125, 20017)]);
        assert_eq!(
            r.hits.iter().map(|h| h.2.as_str()).collect::<Vec<_>>(),
            ["grab1", "boom1"]
        );
        assert!(!s.world().targets()[0].statuses.contains_key("grab"));
        assert!(r.effects.is_empty() && shakes(&s).is_empty());
    }
}

#[test]
fn only_an_in_range_fixed_target_triggers_the_five_layers() {
    // The final frame reaches one unit farther. A 107-wide bag has
    // 53 units left and 54 units right of its world anchor.
    for (dir, limit) in [(1, 142), (-1, 143)] {
        for (dx, dy, hit) in [
            (limit, 0, true),
            (limit + 1, 0, false),
            (100, 37, true),
            (100, 38, false),
        ] {
            let mut s = session(dir, json!([{"dx":dx,"dy":dy,"mode":"lock"}]));
            s.play_to(1600.);
            let r = s.report();
            assert_eq!(
                r.objects.len(),
                usize::from(hit),
                "dir {dir} dx {dx} dy {dy}"
            );
            assert_eq!(shakes(&s).len(), r.objects.len());
            assert_eq!(r.effects.len(), 6 * r.objects.len());
        }
    }
    let mut s = session(1, json!([{"x":713,"mode":"ungrabbable"}]));
    s.play_to(1500.);
    assert_eq!(s.report().objects, [(619.125, 20049)]);
    assert!(shakes(&s).is_empty() && s.report().effects.is_empty());
}

#[test]
fn interrupt_before_submission_and_reset_during_hit_stop_leave_no_burst() {
    let mut s = session(1, json!([{"x":713,"mode":"lock"}]));
    s.play_to(585.);
    assert!(s.input("interrupt", true));
    assert!(s.world().effects().is_empty());
    s.advance(1100.);
    assert!(s.report().objects.is_empty() && shakes(&s).is_empty());
    s.reset();
    s.play_to(663.);
    assert_ne!(s.world().screen_shake(), [0.; 2]);
    s.reset();
    assert_eq!(s.world().screen_shake(), [0.; 2]);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.world().cooldown(31), 0.);
    assert!(s.press_skill(BLOODLUST, 0));
    s.input("A", false);
    s.advance(1248.);
    assert!(!s.press_skill(BLOODLUST, 0));
    assert_eq!(s.report().costs.len(), 1);
    assert!(s.press_skill(SkillKey::new(0, 1, 46), 0));
    s.input("A", false);
    s.advance(4300.);
    assert!(s.press_skill(BLOODLUST, 0));
    s.advance(1248.);
    assert_eq!(shakes(&s).len(), 2);
}

#[test]
fn mp_gate_and_light_sword_cooldown_use_the_actor_configuration() {
    let source = session(1, json!([]));
    for (mp, mastery, expected_cd) in [(201, 10, 0.), (202, 10, 5400.), (202, 0, 6000.)] {
        let mut scene = source.scene().clone();
        scene.options["mp"] = mp.into();
        scene.options["passives"] = json!({"33":mastery});
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        assert_eq!(s.press_skill(BLOODLUST, 0), mp == 202);
        assert_eq!(s.world().cooldown(31), expected_cd);
        assert_eq!(s.world().actor().mp, if mp == 202 { 0 } else { 201 });
        assert_eq!(s.report().costs.len(), usize::from(mp == 202));
        assert_eq!(s.report().begin.len(), usize::from(mp == 202));
    }
}

#[test]
fn failed_grab_uses_the_skill_31_modifiers_and_not_the_nested_basic_attack() {
    let source = session(1, json!([{"x":713,"mode":"lock"}]));
    let power = |passives: Value| {
        let mut scene = source.scene().clone();
        // Both native stat_plus observations were 190. This coefficient
        // goes to the object before the locked bag's HP review.
        scene.options["stats"] = json!({"independentBonus":190});
        scene.options["passives"] = passives;
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        s.play_to(1248.);
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    key,
                    net,
                    damage_input: Some(input),
                    ..
                } => {
                    assert_eq!((e.skill, key.as_str(), *net), (BLOODLUST, "boom1fail", 0));
                    assert_ne!(e.entity, 0);
                    Some(input.power.unwrap())
                }
                _ => None,
            })
            .collect();
        assert_eq!(writes.len(), 1);
        writes[0]
    };
    let normal = power(json!({}));
    assert_eq!(normal, 1_244_899.5);
    for id in ["91", "112", "261"] {
        assert!(power(json!({(id):0})) < normal);
    }
    assert_eq!(power(json!({"38":0,"174":0})), normal);
}

#[test]
fn second_bag_outside_the_grip_can_still_be_hit_by_the_same_burst() {
    let mut s = session(
        1,
        json!([
            {"id":"near","x":713,"mode":"lock"},
            {"id":"far","x":793,"mode":"lock"}
        ]),
    );
    s.play_to(1248.);
    let r = s.report();
    assert_eq!(r.objects.len(), 1);
    assert_eq!(shakes(&s).len(), 1);
    assert_eq!(r.effects.len(), 6);
    assert_eq!(r.contacts.len(), 3);
    assert_eq!(r.contacts[0].1, "near");
    assert_eq!(
        r.hits
            .iter()
            .map(|h| (h.1.as_str(), h.2.as_str()))
            .collect::<Vec<_>>(),
        [("near", "boom1fail"), ("far", "boom1fail")]
    );
}
