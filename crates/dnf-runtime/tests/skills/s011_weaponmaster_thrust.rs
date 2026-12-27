//! In the 7142 samples the second X had binding=0. Only the dash attack
//! settled. The successful follow-ups below exercise Rust training controls.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const THRUST: SkillKey = SkillKey::new(0, 1, 11);

fn manual(x: i32) -> Scenario {
    let mut scene = Scenario::new(THRUST, 0).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = json!([{"x":x,"y":255,"dir":1,"mode":"lock"}]);
    scene
}

#[test]
fn idle_request_neither_starts_the_drill_nor_spends_resources() {
    let media = crate::media();
    let mut s = Session::new(media, manual(713)).unwrap();
    let start = s.world().actor().pose;
    // Both native requests were removed unconsumed. dashOnly is the
    // simulator's reason, not a skill_check result from the client.
    assert!(!s.press_skill(THRUST, 0));
    s.advance(1300.);
    let r = s.report();
    assert_eq!(r.refused, [(0., "dashOnly".into())]);
    assert_eq!(s.world().actor().pose, start);
    assert_eq!(s.world().actor().mp, 10000);
    assert!(s.world().ready_at(11).is_none());
    assert!(r.begin.is_empty() && r.costs.is_empty() && r.objects.is_empty());
    assert!(r.motions.is_empty() && r.hits.is_empty() && r.voices.is_empty());
    assert!(s.input("X", true));
    assert_eq!(s.world().active().unwrap().stage.motion, "attack1");
}

#[test]
fn running_attack_alone_uses_the_basic_attack_and_recovers() {
    let media = crate::media();
    // Real button edges, action 15 entry, hit_result and return to action 0.
    // The 482 dash_attack calculation writes under key 174 on the locked bag.
    for (edges, start, hit, end) in [
        (
            [46.706, 97.848, 162.819, 205.836, 309.731],
            163.422,
            278.125,
            607.444,
        ),
        (
            [45.768, 98.914, 162.961, 208.472, 307.421],
            163.602,
            277.057,
            608.829,
        ),
    ] {
        let mut scene = manual(713);
        let [up, run, attack, release, stop] = edges;
        scene.inputs = vec![
            Input::new(0., "right", true),
            Input::new(up, "right", false),
            Input::new(run, "right", true),
            Input::new(attack, "X", true),
            Input::new(release, "X", false),
            Input::new(stop, "right", false),
        ];
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1300.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(r.costs.is_empty() && r.objects.is_empty());
        assert_eq!(r.begin.len(), 1);
        assert_eq!(r.begin[0].1, 174);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/dashattack.ani"));
        assert_eq!(r.contacts.len(), 1);
        assert_eq!(
            r.hits,
            [(r.contacts[0].0, "1".into(), "dash_attack".into(), 0)]
        );
        assert_eq!(r.end.len(), 1);
        assert_eq!(r.end[0].2, "complete");
        for (actual, observed) in [
            (r.begin[0].0, start),
            (r.contacts[0].0, hit),
            (r.end[0].0, end),
        ] {
            assert!((actual - observed).abs() <= 19.5);
        }
        assert!(s.world().active().is_none());
        assert!(!s.press_skill(THRUST, 0));
        assert_eq!(s.report().refused[0].1, "dashOnly");
    }
}

#[test]
fn replaying_unbound_x_edges_does_not_inject_a_paid_skill_request() {
    let media = crate::media();
    // The second press was received during action 15 with binding=0.
    // These are raw Session inputs, without the window's command mapping.
    for (dir, edges, hits) in [
        (
            "right",
            [45.615, 95.711, 160.416, 209.203, 263.508, 310.055, 310.061],
            1,
        ),
        (
            "left",
            [49.964, 95.333, 163.049, 205.686, 262.076, 305.091, 305.101],
            0,
        ),
    ] {
        let mut scene = manual(713);
        scene.options["dir"] = if dir == "left" { -1 } else { 1 }.into();
        let [up, run, first, release, second, stop, last] = edges;
        scene.inputs = vec![
            Input::new(0., dir, true),
            Input::new(up, dir, false),
            Input::new(run, dir, true),
            Input::new(first, "X", true),
            Input::new(release, "X", false),
            Input::new(second, "X", true),
            Input::new(stop, dir, false),
            Input::new(last, "X", false),
        ];
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1300.);
        let r = s.report();
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        assert_eq!(r.begin.len(), 1);
        assert_eq!(r.begin[0].1, 174);
        assert_eq!(r.contacts.len(), hits);
        assert!(r.costs.is_empty() && r.objects.is_empty() && r.missing.is_empty());
        assert!(s.world().active().is_none() && s.world().ready_at(11).is_none());
    }
}

// Use a real running attack (174), separate from the linked demo's free setup (0).
fn run_in(s: &mut Session, direction: &str) {
    s.input(direction, true);
    s.advance(39.);
    s.input(direction, false);
    s.advance(58.5);
    s.input(direction, true);
    s.advance(58.5);
    assert!(s.input("X", true));
    s.advance(39.);
    s.input("X", false);
    s.advance(58.5);
    s.input(direction, false);
    let dash = s.world().active().unwrap();
    assert_eq!(dash.skill(), 174);
    assert_eq!(dash.stage.motion, "dashAttack");
}

#[test]
fn training_follow_up_cannot_cancel_a_dash_without_mp_or_during_cooldown() {
    let media = crate::media();
    for mp in [7, 16] {
        let mut scene = manual(713);
        scene.options["mp"] = mp.into();
        scene.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        run_in(&mut s, "right");
        if mp == 7 {
            assert!(!s.press_skill(THRUST, 0));
            assert_eq!(s.report().refused[0].1, "mp");
            assert_eq!(s.world().active().unwrap().skill(), 174);
            s.advance(1200.);
            let r = s.report();
            assert!(r.costs.is_empty() && r.objects.is_empty());
            assert_eq!(s.world().actor().mp, 7);
            assert!(s.world().ready_at(11).is_none());
            continue;
        }
        assert!(s.press_skill(THRUST, 0));
        s.input("A", false);
        assert_eq!(s.world().actor().mp, 8);
        assert_eq!(s.world().cooldown(11), 900.);
        s.advance(390.);
        run_in(&mut s, "right");
        assert!(!s.press_skill(THRUST, 0));
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.world().active().unwrap().skill(), 174);
        s.advance(500.);
        run_in(&mut s, "right");
        assert!(s.press_skill(THRUST, 0));
        s.input("A", false);
        s.advance(1000.);
        let r = s.report();
        assert_eq!(s.world().actor().mp, 0);
        assert_eq!(r.costs.len(), 2);
        assert_eq!(r.objects.len(), 2);
        assert_eq!(r.removals.len(), 2);
        assert!(r.hits.is_empty() && r.states.is_empty() && r.missing.is_empty());
        assert!(s.world().objects().is_empty() && s.world().active().is_none());
        s.reset();
        assert!(s.events().is_empty() && s.world().ready_at(11).is_none());
        assert_eq!(s.world().actor().mp, mp);
    }
}

#[test]
fn only_the_lightsabre_projectile_can_shock_a_distant_target() {
    let media = crate::media();
    for (weapon, rank, distance, keys) in [
        ("light", 2, 200, &["attack1"][..]),
        ("short", 22, 200, &["attack1"]),
        ("light", 3, 200, &["attack1", "attack2"]),
        ("light", 22, 400, &["attack2"]),
        ("light", 22, 650, &[]),
    ] {
        // Mirror the starting point too. With x=613 the far left bag
        // would be clamped against the room wall, inside the laser's range.
        for (direction, sign, start) in [("left", -1, 954), ("right", 1, 613)] {
            let mut scene = manual(start + sign * distance);
            scene.options["x"] = start.into();
            scene.options["weapon"] = weapon.into();
            scene.options["passives"] = json!({"4":rank});
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert_eq!(
                s.world().targets()[0].pose.x - s.world().actor().pose.x,
                f64::from(sign * distance)
            );
            run_in(&mut s, direction);
            assert!(s.press_skill(THRUST, 0));
            s.input("A", false);
            s.advance(1000.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert_eq!(i32::from(s.world().actor().pose.dir), sign);
            assert!((r.actor[0] - f64::from(start)) * f64::from(sign) > 0.);
            assert_eq!(
                r.hits.iter().map(|v| v.2.as_str()).collect::<Vec<_>>(),
                keys
            );
            assert_eq!(r.contacts.len(), keys.len());
            let laser = weapon == "light" && rank >= 3;
            assert_eq!(r.objects.len(), usize::from(laser));
            assert_eq!(r.removals.len(), r.objects.len());
            assert!(s.world().objects().is_empty());
            if laser {
                assert_eq!((r.objects[0].1, r.removals[0].1), (20020, 20020));
            }
            if keys.contains(&"attack2") {
                // The catalog seed rolls shock on this projectile's contact.
                let obj = s
                    .events()
                    .iter()
                    .find(|e| matches!(e.kind, EventKind::Register { object: 20020, .. }))
                    .unwrap();
                let shock = s
                    .events()
                    .iter()
                    .find(|e| matches!(e.kind, EventKind::Status { name: "shock", .. }))
                    .unwrap();
                assert_eq!(shock.skill, THRUST);
                assert_eq!((shock.cast, shock.entity), (obj.cast, obj.entity));
                assert_eq!(r.states, [(r.hits.last().unwrap().0, "shock".into())]);
            } else {
                assert!(r.states.is_empty());
            }
        }
    }
}

#[test]
fn training_and_lightsabre_mastery_scale_separate_hits() {
    let media = crate::media();
    // The locked bag reports zero HP loss. Compare each attack's input
    // before the target's reduction, minimum damage and HP clamp.
    let attacks = |training: u32, mastery: u32| {
        let mut scene = manual(813);
        scene.options["passives"] = json!({"174":training,"4":mastery});
        let mut s = Session::new(media.clone(), scene).unwrap();
        run_in(&mut s, "right");
        assert!(s.press_skill(THRUST, 0));
        s.input("A", false);
        s.advance(1000.);
        let attack = |name: &str| {
            s.events()
                .iter()
                .find_map(|e| match &e.kind {
                    EventKind::Write {
                        key,
                        damage_input: Some(input),
                        ..
                    } if e.skill == THRUST && key == name => Some(input.attack),
                    _ => None,
                })
                .unwrap()
        };
        (attack("attack1"), attack("attack2"))
    };
    let base = attacks(0, 3);
    let trained = attacks(1, 3);
    let mastered = attacks(1, 22);
    assert!(trained.0 > base.0 && mastered.1 > trained.1);
    assert_eq!(trained.1, base.1);
    assert_eq!(mastered.0, trained.0);
}
