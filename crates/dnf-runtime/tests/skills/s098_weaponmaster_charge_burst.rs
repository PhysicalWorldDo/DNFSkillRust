//! Charge Burst, 7142 light sword. The bag stays at x=713 when the actor turns.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const BURST: SkillKey = SkillKey::new(0, 1, 98);

fn scene(variant: u32, dir: i32, empty: bool) -> Scenario {
    let mut s = Scenario::new(BURST, variant).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    s
}

#[test]
fn light_sword_turns_at_the_end_of_travel_and_fires_uppercut_on_frame_four() {
    let media = crate::media();
    for v in [0, 2] {
        for dir in [1, -1] {
            for empty in [false, true] {
                let mut s = Session::new(media.clone(), scene(v, dir, empty)).unwrap();
                s.play_to(273.);
                let p = s.world().actor().pose;
                assert_eq!((p.x, p.dir), (613. + 405. * dir as f64, dir));
                s.play_to(507.);
                let p = s.world().actor().pose;
                assert_eq!((p.x, p.dir), (613., -dir));
                s.play_to(663.);
                assert_eq!(s.report().effects.len(), 6);
                s.play_to(702.);
                let t = s.world().active().unwrap();
                assert_eq!((t.index, t.frame, t.pose.dir), (3, 4, dir));
                s.play_to(1800.);
                let r = s.report();
                assert_eq!(r.effects.len(), 8);
                let finish = r
                    .voices
                    .iter()
                    .find(|e| e.1 == "CHARGE_BURST_FIN")
                    .unwrap()
                    .0;
                assert!((finish - 690.).abs() < 19.5);
                for (at, path) in &r.effects[6..] {
                    assert_eq!(*at, finish);
                    assert!(path.contains("/attack3"));
                }
                assert_eq!(r.releases.len(), 8);
                assert!(s.world().effects().is_empty() && s.world().active().is_none());
                assert_eq!(r.actor[0], 613.);
                assert_eq!(r.end[0].2, "complete");
                assert!(r.missing.is_empty() && r.refused.is_empty());
                if empty {
                    assert!(r.contacts.is_empty() && r.hits.is_empty() && r.states.is_empty());
                } else if dir == 1 {
                    assert_eq!(
                        r.hits.iter().map(|e| e.2.as_str()).collect::<Vec<_>>(),
                        ["attack1", "attack2", "attack3"]
                    );
                    assert_eq!(r.states, [(r.hits[0].0, "stun".into())]);
                    assert_eq!(r.hits[2].0, finish);
                }
            }
        }
    }
}

#[test]
fn first_rear_overlap_depends_on_the_actual_update_and_not_the_variant() {
    let media = crate::media();
    // The first 11 steps of left take A and first 12 of take C. The last
    // interval in each slice is the first movement update of the shoulder.
    let a = &[13, 6, 4, 2, 4, 4, 6, 3, 4, 5, 12][..];
    let c = &[11, 4, 3, 3, 4, 4, 5, 4, 3, 5, 6, 9][..];
    for v in [0, 2] {
        for (steps, x, hit) in [(a, 565., false), (c, 577., true)] {
            let mut sc = scene(v, -1, false);
            sc.options["updateSteps"] = json!(steps);
            let mut s = Session::new(media.clone(), sc).unwrap();
            let first = f64::from(steps.iter().sum::<i32>());
            s.play_to(first);
            assert_eq!(s.world().actor().pose.x, x);
            assert_eq!(s.report().hits.len(), usize::from(hit));
            s.play_to(1400.);
            let r = s.report();
            assert_eq!(r.states.len(), usize::from(hit));
            assert_eq!(r.hits.len(), 2 + usize::from(hit));
            if hit {
                assert_eq!(r.hits[0], (first, "1".into(), "attack1".into(), 0));
            }
            assert_eq!(r.hits[r.hits.len() - 2].2, "attack2");
            assert_eq!(r.hits.last().unwrap().2, "attack3");
        }
    }
}

#[test]
fn vp1_knockback_is_a_contact_then_the_uppercut_reopens_the_same_target() {
    let media = crate::media();
    for dir in [1, -1] {
        for empty in [false, true] {
            let mut s = Session::new(media.clone(), scene(1, dir, empty)).unwrap();
            s.play_to(195.);
            let early = s.report();
            assert_eq!(early.motions[0].2, 1.251);
            assert_eq!(early.contacts.len(), usize::from(!empty));
            assert!(early.hits.is_empty() && early.states.is_empty());
            assert!(!early.voices.iter().any(|e| e.1.contains("HIT")));
            if !empty {
                assert_eq!(s.world().targets()[0].state, "idle");
            }
            s.play_to(1600.);
            let r = s.report();
            let installs: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Install { slot, key, .. } => Some((slot.as_str(), key.as_str())),
                    _ => None,
                })
                .collect();
            assert_eq!(installs, [("214", "attack3"), ("215", "attack3")]);
            assert_eq!(r.contacts.len(), if empty { 0 } else { 2 });
            assert_eq!(r.hits.len(), usize::from(!empty));
            let fx = |name: &str| r.effects.iter().find(|e| e.1.contains(name)).unwrap().0;
            let back = fx("vpbackeffect_00");
            assert!((fx("vpbottom_00") - if empty { 226. } else { 239. }).abs() < 19.5);
            assert!((back - if empty { 621. } else { 633. }).abs() < 19.5);
            assert!((fx("vpfronteffect_00") - if empty { 656. } else { 685. }).abs() < 19.5);
            assert!((r.end[0].0 - if empty { 1067. } else { 1097. }).abs() < 19.5);
            assert_eq!(r.actor[0], 613.);
            if !empty {
                assert_eq!(r.hits[0], (back, "1".into(), "attack3".into(), 0));
                assert_eq!(r.contacts[1].0, back);
                assert!(
                    r.voices
                        .iter()
                        .any(|e| e.0 == back && e.1.starts_with("DRAWING_SWORD_HIT"))
                );
            }
            assert!(r.objects.is_empty() && r.refused.is_empty() && r.missing.is_empty());
        }
    }
}

#[test]
fn vp1_uses_the_native_body_boxes_and_keeps_knockback_out_of_settlement() {
    let media = crate::media();
    // Synthetic targets separate the two ANI boxes. A second 35% scale
    // would also catch the outlier behind the attack.
    let mut sc = scene(1, 1, true);
    sc.options["targets"] = json!([
        {"x":713,"id":"near"},
        {"x":1013,"id":"far"},
        {"x":450,"id":"behind"}
    ]);
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(180.);
    let t = s.world().active().unwrap();
    assert_eq!(t.scale, 1.);
    assert_eq!(t.table.as_ref().unwrap().pause, Some(10.));
    assert_eq!(s.report().contacts.len(), 1);
    assert_eq!(s.report().contacts[0].1, "near");
    assert!(s.report().hits.is_empty());
    assert!(s.world().targets().iter().all(|t| t.hp == t.start_hp));
    s.play_to(2250.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 3);
    assert_eq!(
        r.hits.iter().map(|hit| hit.1.as_str()).collect::<Vec<_>>(),
        ["near", "far"]
    );
    assert!(r.hits.iter().all(|h| h.2 == "attack3" && h.3 > 0));
    assert_eq!(r.effects.len(), 5);
    assert_eq!(r.releases.len(), 5);
    assert!(s.world().effects().is_empty());
}

#[test]
fn light_sword_passives_modify_real_writes_and_vp1_speed() {
    let media = crate::media();
    for v in 0..=2 {
        let run = |passives: serde_json::Value| {
            let expected_weapon = if passives["33"] == 0 {
                "short"
            } else {
                "light"
            };
            let mut sc = scene(v, 1, false);
            sc.options["passives"] = passives;
            let mut s = Session::new(media.clone(), sc).unwrap();
            assert_eq!(s.world().actor().weapon, expected_weapon);
            s.play_to(1350.);
            let inputs = s
                .events()
                .iter()
                .filter_map(|e| {
                    if let EventKind::Write {
                        damage_input, net, ..
                    } = &e.kind
                    {
                        assert_eq!(e.skill, BURST);
                        assert_eq!(e.entity, 0);
                        assert_eq!(*net, 0);
                        Some(damage_input.unwrap().attack)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            (s.report(), inputs)
        };
        let (active, inputs) = run(json!({}));
        let (without_limit, base) = run(json!({"239":0}));
        assert_eq!(active.hits, without_limit.hits);
        assert_eq!(inputs.len(), if v == 1 { 1 } else { 3 });
        assert_eq!(inputs.len(), base.len());
        for (full, reduced) in inputs.iter().zip(base) {
            assert!(((full + 100) as f64 / (reduced + 100) as f64 - 1.5).abs() < 0.001);
        }
        let (without_license, other) = run(json!({"33":0}));
        assert_eq!(inputs, other);
        assert_eq!(
            active.costs[0].3,
            Some(if v == 1 { 36000. } else { 22500. })
        );
        assert_eq!(
            without_license.costs[0].3,
            Some(if v == 1 { 40000. } else { 25000. })
        );
        assert_eq!(
            without_license.motions[0].2,
            if v == 1 { 1.479 } else { 1. }
        );
    }
    let mut sc = scene(1, 1, false);
    sc.options["speed"] = json!(147.9);
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(200.);
    assert_eq!(s.world().actor().weapon, "light");
    assert_eq!(s.report().motions[0].2, 1.191);
}

#[test]
fn practice_pull_respects_immunity_and_the_vp2_target_modes() {
    let media = crate::media();
    // 7142 only supplied the fixed bag. These are practice-world controls.
    for v in [0, 2] {
        for (mode, immune, pulled) in [
            ("lock", false, false),
            ("mobile", false, true),
            ("armor", false, v == 2),
            ("ungrabbable", false, v == 2),
            ("mobile", true, false),
        ] {
            let mut sc = scene(v, 1, false);
            sc.options["targets"] = json!([{"mode":mode,"controlImmune":immune,"x":713}]);
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(58.5);
            assert_eq!(s.report().contacts.len(), 1);
            let t = &s.world().targets()[0];
            let x = if pulled {
                s.world().actor().pose.x + 72.
            } else {
                713.
            };
            assert_eq!(t.pose.x, x, "{v} {mode} immune={immune}");
            assert_eq!(t.statuses.contains_key("stun"), !immune);
        }
    }
}

#[test]
fn practice_link_only_interrupts_the_late_vp2_uppercut() {
    let media = crate::media();
    for v in 0..=2 {
        for ms in [721.5, 741., 1150.] {
            let mut s = Session::new(media.clone(), scene(v, 1, false)).unwrap();
            s.play_to(ms);
            let chain = v == 2 && ms == 741.;
            assert_eq!(s.input("linked", true), chain || ms > 1100.);
            s.input("linked", false);
            s.play_to(2500.);
            let r = s.report();
            assert_eq!(r.end[0].2, if chain { "chain" } else { "complete" });
            if !chain && ms < 1100. {
                assert_eq!(r.refused[0].1, "busy");
                assert_eq!(r.costs.len(), 1);
            } else {
                assert_eq!(r.begin[1].1, 68);
                assert_eq!(r.end[1].2, "complete");
            }
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn practice_resources_cooldown_recast_and_reset() {
    let media = crate::media();
    for v in 0..=2 {
        for (key, value) in [("mp", 254), ("cubes", 0)] {
            let mut sc = scene(v, 1, false);
            sc.options[key] = value.into();
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(1200.);
            let r = s.report();
            assert_eq!(r.refused[0].1, key);
            assert!(r.costs.is_empty() && r.effects.is_empty() && r.hits.is_empty());
            assert_eq!(s.world().cooldown(98), 0.);
        }
        let mut s = Session::new(media.clone(), scene(v, 1, false)).unwrap();
        s.play_to(2000.);
        assert_eq!(s.report().costs[0].1, 255);
        assert_eq!(s.report().costs[0].2, 1);
        assert!(!s.press_skill(BURST, v));
        s.input("A", false);
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.report().costs.len(), 1);
        s.play_to(36500.);
        assert!(s.press_skill(BURST, v));
        s.input("A", false);
        s.play_to(38700.);
        let r = s.report();
        assert_eq!(r.hits.len(), if v == 1 { 2 } else { 6 });
        assert_eq!(r.costs.len(), 2);
        assert_eq!(r.end.len(), 2);
        assert!(s.world().effects().is_empty());
        s.reset();
        assert_eq!(s.world().cooldown(98), 0.);
        assert!(s.world().targets()[0].statuses.is_empty());
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(s.world().active().is_none());
        assert!(s.press_skill(BURST, v));
        s.advance(350.);
        assert!(!s.world().effects().is_empty());
        s.reset();
        assert!(s.world().effects().is_empty());
        assert!(s.world().active().is_none());
    }
}
