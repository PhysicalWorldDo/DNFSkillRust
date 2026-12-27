//! 7142 had a fixed bag at x=713. Mobile targets below are practice cases.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::{Value, json};

const VANE: SkillKey = SkillKey::new(0, 1, 58);
const UPPER: &str = "character/swordman/effect/animation/vaneslash/upper.ani";
const DUST: &str = "character/swordman/effect/animation/vaneslash/dust.ani";

fn session(dir: i32, targets: Value) -> Session {
    let mut scene = Scenario::new(VANE, 0).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = targets;
    Session::new(crate::media(), scene).unwrap()
}

fn bag() -> Value {
    json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
}

#[test]
fn upper_and_dust_inherit_the_attempt_rate_and_stop_with_the_actor() {
    // Both layers enter at 105.5% after insertion at 100%. Cel 4 was
    // observed at 330 ms on contact and 266–268 ms on a miss.
    for (dir, targets, at_136, fourth, end) in [
        (1, bag(), 1, 331.5, 394.875),
        (-1, bag(), 2, 273., 331.5),
        (1, json!([]), 2, 273., 331.5),
    ] {
        let mut s = session(dir, targets);
        for (at, frame) in [(78., 1), (136.5, at_136), (fourth, 4)] {
            s.play_to(at);
            let body = s.world().active().unwrap();
            assert_eq!(body.rate, 1.055);
            let layers = s.world().effects();
            assert_eq!(layers.len(), 2);
            for (fx, (path, depth)) in layers.iter().zip([(UPPER, 1), (DUST, 2)]) {
                assert_eq!(fx.track.motion.clock.path, path);
                assert_eq!(fx.depth, depth);
                assert_eq!(fx.track.pose.dir, dir);
                assert_eq!(fx.track.origin.cast, body.origin.cast);
                assert_eq!(fx.track.rate, body.rate, "{path} at {at}");
                assert_eq!(fx.track.frame, frame, "{path} at {at}");
            }
        }
        s.play_to(429.);
        let r = s.report();
        assert_eq!(r.effects, [(0., UPPER.into()), (0., DUST.into())]);
        assert_eq!(r.releases, [(end, UPPER.into()), (end, DUST.into())]);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn other_weapons_and_branches_keep_their_existing_layer_clocks() {
    let source = session(1, bag());
    for (key, weapon) in [(VANE, "short"), (SkillKey::new(0, 3, 58), "heavy")] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["weapon"] = weapon.into();
        scene.options["targets"] = bag();
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        s.play_to(78.);
        let layers = s.world().effects();
        assert_eq!(layers.len(), 2);
        for layer in layers {
            assert_eq!(layer.track.rate, 1.);
        }
    }
}

#[test]
fn only_the_forward_bag_stops_the_swing_and_neither_direction_grabs_it() {
    for (dir, targets, contact) in [(1, bag(), true), (-1, bag(), false), (1, json!([]), false)] {
        let mut s = session(dir, targets);
        assert!(s.press_skill(VANE, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(500.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 58)]);
        assert_eq!(r.motions.len(), 1);
        assert_eq!(r.contacts.len(), usize::from(contact));
        if contact {
            assert_eq!(r.contacts[0], (107.25, "1".into()));
        }
        assert_eq!(
            r.end,
            [(if contact { 394.875 } else { 331.5 }, 58, "complete".into())]
        );
        assert_eq!(r.costs, [(0., 238, 0, Some(7200.))]);
        assert!(r.hits.is_empty() && r.states.is_empty() && r.objects.is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().targets().iter().all(|t| t.pose.x == 713.));
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(!s.press_skill(VANE, 0));
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.report().costs.len(), 1);
        s.advance(7200.);
        assert!(s.press_skill(VANE, 0));
        s.advance(500.);
        assert_eq!(s.report().end.len(), 2);
        assert!(s.world().effects().is_empty());
    }
}

#[test]
fn practice_only_the_wheel_can_damage_a_bystander() {
    let targets = json!([
        {"id":"held","mode":"mobile","x":713},
        {"id":"near","mode":"mobile","x":753}
    ]);
    let mut s = session(1, targets);
    s.play_to(2000.);
    let r = s.report();
    assert_eq!(r.states, [(107.25, "grab".into())]);
    assert_eq!(r.motions.len(), 2);
    assert_eq!(r.objects, [(341.25, 20022)]);
    assert_eq!(r.removals, [(1852.5, 20022)]);
    assert_eq!(r.end, [(1911., 58, "complete".into())]);
    let mut expected = vec![(112.125, "held", "attack1"), (624., "held", "attack2")];
    for at in [702., 838.5, 994.5, 1131., 1267.5] {
        expected.extend([(at, "held", "finish"), (at, "near", "finish")]);
    }
    let hits: Vec<_> = r
        .hits
        .iter()
        .map(|(t, id, key, _)| (*t, id.as_str(), key.as_str()))
        .collect();
    assert_eq!(hits, expected);
    assert!(
        s.world()
            .targets()
            .iter()
            .all(|t| !t.statuses.contains_key("grab"))
    );
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn practice_interrupt_reset_and_insufficient_mp_leave_no_wheel_or_layers() {
    let mut s = session(1, json!([{"mode":"mobile","x":713}]));
    s.play_to(156.);
    assert!(s.world().targets()[0].statuses.contains_key("grab"));
    assert!(s.input("interrupt", true));
    assert!(!s.world().targets()[0].statuses.contains_key("grab"));
    assert!(s.world().effects().is_empty());
    s.advance(2000.);
    assert!(s.report().objects.is_empty());
    s.reset();
    s.play_to(780.);
    assert_eq!(s.world().objects().len(), 1);
    s.reset();
    assert!(s.events().is_empty() && s.world().objects().is_empty());
    assert_eq!(s.world().cooldown(58), 0.);
    let mut scene = s.scene().clone();
    scene.options["mp"] = 237.into();
    let mut poor = Session::new(s.media().clone(), scene).unwrap();
    assert!(!poor.press_skill(VANE, 0));
    let r = poor.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.costs.is_empty() && r.effects.is_empty() && r.objects.is_empty());
    assert_eq!(poor.world().cooldown(58), 0.);
}
