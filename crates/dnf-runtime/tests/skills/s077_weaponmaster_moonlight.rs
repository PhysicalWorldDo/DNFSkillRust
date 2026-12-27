//! 7142 Weapon Master. Only the first slash was observed on the late-poll route.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};

const MOON: SkillKey = SkillKey::new(0, 1, 77);
const ARC: &str = "character/swordman/effect/animation/moonlightslash1.ani";

fn bag() -> Value {
    json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
}

fn session(variant: u32, dir: i32, targets: Value) -> Session {
    let mut scene = Scenario::new(MOON, variant).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = targets;
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn first_arc_runs_at_body_rate_and_shares_only_the_contact_pause() {
    // Native layer_insert reports 100%, but layer_present and all four
    // subsequent layer_frame events read 105.5%, even on a miss.
    for (dir, targets, hit) in [(1, bag(), true), (-1, bag(), false), (1, json!([]), false)] {
        let mut s = session(0, dir, targets);
        s.play_to(136.5);
        assert!(s.world().effects().is_empty());
        for (time, frame) in [
            (156., 0),
            (234., if hit { 0 } else { 1 }),
            (312., if hit { 1 } else { 2 }),
        ] {
            s.play_to(time);
            let body = s.world().active().unwrap();
            assert_eq!(body.rate, 1.055);
            let layers = s.world().effects();
            assert_eq!(layers.len(), 1);
            let fx = &layers[0];
            assert_eq!(fx.depth, 1);
            assert_eq!(fx.track.origin.cast, body.origin.cast);
            assert_eq!(fx.track.motion.clock.path, ARC);
            assert_eq!(fx.track.rate, body.rate);
            assert_eq!(fx.track.from.x, 613. + 26. * f64::from(dir));
            // World updates attached effects before moving the actor.
            assert_eq!(fx.track.pose, s.world().actor().previous);
            assert_eq!(fx.track.frame, frame, "at {time} ms, hit={hit}");
        }
        s.play_to(if hit { 624. } else { 546. });
        assert!(s.world().effects().is_empty());
        assert!(s.world().active().is_some());
        s.play_to(780.);
        let r = s.report();
        assert_eq!(r.effects, [(151.125, ARC.into())]);
        assert_eq!(r.releases.len(), 1);
        assert_eq!(r.releases[0].1, ARC);
        let expected = if hit { 605.6 } else { 532. };
        assert!((r.releases[0].0 - expected).abs() <= s.world().base_step());
        assert_eq!(
            r.end,
            [(if hit { 658.125 } else { 585. }, 77, "complete".into())]
        );
        assert_eq!(r.actor[0], if dir == 1 { 655. } else { 571. });
        assert!(s.world().targets().iter().all(|t| t.pose.x == 713.));
        assert_eq!(r.contacts.len(), usize::from(hit));
        assert_eq!(r.hits.len(), usize::from(hit));
        assert!(r.missing.is_empty() && r.objects.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn one_tap_settles_only_attack1_with_the_observed_modifiers_and_locked_hp() {
    let mut s = session(0, 1, bag());
    s.play_to(780.);
    let r = s.report();
    assert_eq!(
        r.motions,
        [(
            0.,
            "character/swordman/animation/moonlightslash1.ani".into(),
            1.055
        )]
    );
    assert_eq!(r.contacts, [(151.125, "1".into())]);
    assert_eq!(r.hits, [(151.125, "1".into(), "attack1".into(), 0)]);
    assert_eq!(r.costs, [(0., 136, 0, Some(3600.))]);
    assert!(s.events().iter().any(|e| matches!(&e.kind,
        EventKind::Install { slot, key, .. } if slot == "52" && key == "attack1")));
    // The preset applies 91, 261 and 38 to 77. The 112 read belongs
    // to the nested 174 computation. 21240.5977 is truncated for Write.
    let attack = s.events().iter().find_map(|e| match &e.kind {
        EventKind::Write {
            damage_input: Some(input),
            ..
        } => Some(input.attack),
        _ => None,
    });
    assert_eq!(attack, Some(21240));
}

#[test]
fn practice_repeat_hold_and_guided_slashes_keep_two_distinct_attack_tables() {
    // The guided scenario supplies only one short press. Never count it as
    // evidence of a second manual button receipt from the client.
    for (variant, repeat) in [(0, true), (0, false), (1, false)] {
        let mut s = session(variant, 1, bag());
        if variant == 1 {
            s.play_to(1600.);
        } else {
            assert!(s.press_skill(MOON, 0));
            if repeat {
                s.advance(39.);
                s.input("A", false);
                s.advance(156.);
                assert!(s.world().active().unwrap().freeze > 0.);
                assert!(s.press_skill(MOON, 0));
                s.advance(39.);
            } else {
                s.advance(702.);
            }
            s.input("A", false);
            s.advance(1600.);
        }
        let r = s.report();
        assert_eq!(r.begin, [(0., 77)]);
        assert_eq!(r.costs, [(0., 136, 0, Some(3600.))]);
        assert_eq!(r.motions.len(), 2);
        assert!(r.motions[1].1.ends_with("/moonlightslash2.ani"));
        let installs: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Install { slot, key, .. } => Some((slot.as_str(), key.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(installs, [("52", "attack1"), ("53", "attack2")]);
        let hits: Vec<_> = r
            .hits
            .iter()
            .map(|(_, target, key, _)| (target.as_str(), key.as_str()))
            .collect();
        assert_eq!(hits, [("1", "attack1"), ("1", "attack2")]);
        assert!(r.hits[0].0 < r.motions[1].0 && r.motions[1].0 <= r.hits[1].0);
        assert!(r.objects.is_empty() && r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn practice_rejects_late_input_and_low_mp_without_a_second_cost_or_arc() {
    let mut s = session(0, 1, bag());
    s.play_to(800.);
    assert!(!s.press_skill(MOON, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.report().costs.len(), 1);
    assert_eq!(s.report().effects.len(), 1);
    s.advance(3400.);
    assert!(s.press_skill(MOON, 0));
    s.advance(156.);
    assert_eq!(s.report().effects.len(), 2);
    s.reset();
    assert!(s.world().effects().is_empty() && s.events().is_empty());
    assert_eq!(s.world().cooldown(77), 0.);
    let mut scene = s.scene().clone();
    scene.options["mp"] = 135.into();
    let mut poor = Session::new(s.media().clone(), scene).unwrap();
    assert!(!poor.press_skill(MOON, 0));
    let r = poor.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.costs.is_empty() && r.effects.is_empty() && r.motions.is_empty());
    assert_eq!(poor.world().cooldown(77), 0.);
}

#[test]
fn unobserved_weapons_keep_the_existing_arc_rate() {
    let s = session(0, 1, json!([]));
    let mut scene = s.scene().clone();
    scene.options["weapon"] = "short".into();
    let mut short = Session::new(s.media().clone(), scene).unwrap();
    short.play_to(156.);
    assert_eq!(short.world().effects()[0].track.rate, 1.);
}
