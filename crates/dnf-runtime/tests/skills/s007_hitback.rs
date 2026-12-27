//! The 7142 no-attack requests stayed idle without a skill_check result.
//! Incoming hits and the two guided inputs below exercise Rust practice rules.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const COUNTER: SkillKey = SkillKey::new(0, 1, 7);

fn incoming(s: &mut Session, behind: bool) {
    // Release Down before advancing so that only the attack direction changes.
    let first = s.events().len();
    if behind {
        assert!(s.input("down", true));
    }
    assert!(s.input("shift", true));
    s.input("shift", false);
    if behind {
        s.input("down", false);
    }
    assert!(
        s.events()[first..]
            .iter()
            .any(|e| matches!(e.kind, EventKind::Incoming { accepted: 500 }))
    );
}

#[test]
fn a_bag_on_either_side_is_not_a_back_hit() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = Scenario::new(COUNTER, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            json!([])
        } else {
            json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
        };
        let mut s = Session::new(media.clone(), scene).unwrap();
        let start = s.world().actor().pose;
        assert!(!s.press_skill(COUNTER, 0));
        s.input("A", false);
        s.advance(3500.);
        let r = s.report();
        assert_eq!(r.refused, [(0., "仅背后受击时可反击".into())]);
        assert_eq!(s.world().actor().pose, start);
        assert_eq!(r.actor, [613., 255., 0., 10000., 10000., 100.]);
        assert_eq!(s.world().cooldown(7), 0.);
        assert!(r.begin.is_empty() && r.motions.is_empty() && r.costs.is_empty());
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
        assert!(r.voices.is_empty() && r.effects.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn only_a_rear_hit_opens_the_half_open_500_ms_simulation_window() {
    let media = crate::media();
    // 19.5 ms ticks straddle expiry. Use a 1 ms step to sample equality.
    for (step, behind, delay, allowed) in [
        (19.5, false, 78., false),
        (19.5, true, 487.5, true),
        (19.5, true, 507., false),
        (1., true, 499., true),
        (1., true, 500., false),
        (1., true, 501., false),
    ] {
        let mut scene = Scenario::new(COUNTER, 0).unwrap();
        scene.options["stepMs"] = step.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.advance(39.);
        incoming(&mut s, behind);
        s.advance(delay);
        assert_eq!(s.world().now(), 39. + delay);
        assert_eq!(
            s.press_skill(COUNTER, 0),
            allowed,
            "behind={behind}, delay={delay}"
        );
        assert_eq!(s.world().actor().hp, 9500);
        assert_eq!(s.world().actor().mp, if allowed { 9942 } else { 10000 });
        assert_eq!(s.world().cooldown(7) > 0., allowed);
        assert_eq!(s.report().begin.len(), usize::from(allowed));
    }
}

#[test]
fn counter_turns_hits_only_the_rear_target_and_needs_a_fresh_hit_after_reset() {
    let media = crate::media();
    for (dir, rear) in [(1, "left"), (-1, "right")] {
        let mut scene = Scenario::new(COUNTER, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = json!([
            {"id":"left","x":513,"mode":"lock"},
            {"id":"right","x":713,"mode":"lock"}
        ]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        incoming(&mut s, true);
        s.advance(78.);
        assert!(s.press_skill(COUNTER, 0));
        s.input("A", false);
        assert_eq!(s.world().actor().pose.dir, -dir);
        assert_eq!(s.world().var("counterUntil"), 0.);
        s.advance(780.);
        let r = s.report();
        assert_eq!(
            r.motions,
            [(
                78.,
                "character/swordman/animation/hitback.ani".into(),
                1.629
            )]
        );
        assert!(s.events().iter().any(|e| matches!(&e.kind,
            EventKind::Install { slot, path, key } if slot == "1"
                && path == "character/swordman/attackinfo/hitback.atk" && key == "attack1"
        )));
        assert_eq!(r.contacts, [(199.875, rear.into())]);
        assert_eq!(r.hits, [(199.875, rear.into(), "attack1".into(), 0)]);
        assert_eq!(r.costs, [(78., 58, 0, Some(8782.))]);
        assert_eq!(r.end, [(658.125, 7, "complete".into())]);
        assert!(
            r.voices
                .starts_with(&[(78., "SM_HITBACK".into()), (78., "SWD_REFLECT".into())])
        );
        assert!(r.refused.is_empty() && r.missing.is_empty() && r.objects.is_empty());
        assert!(s.world().active().is_none());
        incoming(&mut s, true);
        assert!(!s.press_skill(COUNTER, 0));
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.report().costs, r.costs);
        s.reset();
        assert_eq!(s.world().cooldown(7), 0.);
        assert!(!s.press_skill(COUNTER, 0));
        incoming(&mut s, true);
        assert!(s.press_skill(COUNTER, 0));
    }
}

#[test]
fn a_rear_hit_allows_an_empty_swing_only_when_affordable() {
    let media = crate::media();
    for mp in [57, 58] {
        let mut scene = Scenario::new(COUNTER, 0).unwrap();
        scene.options["mp"] = mp.into();
        scene.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        incoming(&mut s, true);
        assert_eq!(s.press_skill(COUNTER, 0), mp == 58);
        s.input("A", false);
        s.advance(1000.);
        let r = s.report();
        assert!(r.hits.is_empty() && r.contacts.is_empty() && r.objects.is_empty());
        if mp == 57 {
            assert_eq!(r.refused, [(0., "mp".into())]);
            assert!(r.begin.is_empty() && r.costs.is_empty() && r.voices.is_empty());
            assert_eq!(s.world().actor().mp, 57);
            assert_eq!(s.world().cooldown(7), 0.);
        } else {
            assert_eq!(r.begin, [(0., 7)]);
            assert_eq!(s.world().actor().mp, 0);
            assert!(s.world().active().is_none());
            assert!(s.world().cooldown(7) > 0.);
        }
    }
}

#[test]
fn manual_demo_supplies_q_but_the_drill_simulates_damage_at_cast_start() {
    let media = crate::media();
    for (variant, start) in [(0, 78.), (1, 0.)] {
        let scene = Scenario::new(COUNTER, variant).unwrap();
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(0.);
        assert_eq!(s.world().actor().hp, 9500);
        assert_eq!(s.world().held("linked"), variant == 0);
        assert_eq!(s.world().active().is_some(), variant == 1);
        s.play_to(1000.);
        let r = s.report();
        assert_eq!(r.begin, [(start, 7)]);
        assert_eq!(r.contacts, [(start + 121.875, "1".into())]);
        assert_eq!(s.world().actor().hp, 9500);
        assert!(
            !s.events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Incoming { .. }))
        );
    }
}
