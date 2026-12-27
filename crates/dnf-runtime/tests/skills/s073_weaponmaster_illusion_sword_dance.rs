//! 7142 / 0:1:73. Only bound resolutions on the locked target count here.
//! Separate periodic HP requests and contacts with scenery are not blade hits.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const DANCE: SkillKey = SkillKey::new(0, 1, 73);

fn scene(v: u32, dir: i32, targets: Value) -> Scenario {
    let mut s = Scenario::new(DANCE, v).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = targets;
    s.options["passives"] = json!({"4":22, "239":14});
    s
}

fn fixed(v: u32, dir: i32) -> Scenario {
    scene(v, dir, json!([{"x":713,"y":255,"mode":"lock"}]))
}

fn start(s: Scenario) -> Session {
    Session::new(crate::media(), s).unwrap()
}

#[test]
fn light_sword_hits_and_wave_followups_belong_to_the_colliding_entities() {
    for (v, dir, counts) in [
        (0, 1, [24, 4, 2, 2]),
        (0, -1, [17, 2, 1, 1]),
        (1, 1, [24, 17, 3, 3]),
        (1, -1, [23, 7, 1, 1]),
        (2, 1, [24, 4, 2, 2]),
        (2, -1, [8, 2, 1, 1]),
    ] {
        let mut s = start(fixed(v, dir));
        s.play_to(3600.);
        let r = s.report();
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        assert_eq!(r.begin, [(0., 73)]);
        assert!(r.missing.is_empty() && r.refused.is_empty());
        let mut owners = BTreeMap::new();
        let mut observed = [0; 4];
        let mut melee = [0; 4];
        let mut wave_targets = Vec::new();
        let mut shadows = Vec::new();
        for e in s.events() {
            match &e.kind {
                EventKind::Register { object, .. } => {
                    owners.insert(e.entity, *object);
                }
                EventKind::Write {
                    key, target, net, ..
                } => {
                    assert_eq!(e.skill, DANCE);
                    assert_eq!(target, "1");
                    assert_eq!(*net, 0);
                    match owners.get(&e.entity).copied() {
                        Some(blade @ 20033..=20036) => {
                            assert_eq!(key, "attack1");
                            melee[(blade - 20033) as usize] += 1;
                            observed[0] += 1;
                        }
                        None => {
                            assert_eq!(e.entity, 0);
                            assert_ne!(v, 2);
                            assert_eq!(key, "attack1");
                            observed[0] += 1;
                        }
                        Some(25535) => {
                            assert_eq!(key, "attack1_sol");
                            observed[1] += 1;
                        }
                        Some(20037) => {
                            assert_eq!(key, "attack2");
                            observed[2] += 1;
                            wave_targets.push(e.time);
                        }
                        Some(30582) => {
                            assert_eq!(key, "attack2_sol");
                            observed[3] += 1;
                            shadows.push(e.time);
                        }
                        other => panic!("unrelated source {other:?}"),
                    }
                }
                _ => {}
            }
        }
        assert_eq!(observed, counts, "variant {v}, dir {dir}, {:?}", r.hits);
        let expected = match (v, dir) {
            (0, -1) => [5, 6, 0, 6],
            (2, -1) => [1, 1, 0, 6],
            (2, _) => [6; 4],
            _ => [5, 6, 6, 6],
        };
        assert_eq!(melee, expected);
        for (a, b) in wave_targets.iter().zip(shadows) {
            assert!(b > *a && b - *a <= 19.5);
        }
        let body_contacts = match (v, dir) {
            (1, 1) => 4,
            (1, -1) => 3,
            _ => 0,
        };
        assert_eq!(r.contacts.len(), r.hits.len() + body_contacts);
        assert_eq!(r.objects.iter().filter(|x| x.1 == 30582).count(), counts[3]);
        assert_eq!(r.objects.iter().filter(|x| x.1 == 20037).count(), 1);
        assert_eq!(r.states.len(), usize::from(v == 1));
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
        assert!(s.world().effects().is_empty());
    }
}

#[test]
fn vp1_body_overlaps_are_silent_and_separate_from_shadow_writes() {
    // Each body has its own hitbox. At x=713 the third one falls short
    // when facing left. Counts exclude the unrelated scenery target.
    for (dir, ordinals, write_count, status_at, finish, last, voices) in [
        (1, &[1, 2, 3, 4][..], 47, 117., 1330.875, 1755., 66),
        (-1, &[1, 2, 4][..], 32, 789.75, 1287., 1511.25, 51),
    ] {
        let mut s = start(fixed(1, dir));
        for i in 1..=100 {
            s.play_to(19.5 * i as f64);
            if i == 63 {
                // The final silhouette crosses the target at 1228.5 ms.
                // It must neither restart hit stop nor refresh the stun.
                let target = &s.world().targets()[0];
                assert_eq!(target.freeze, 0.);
                let expected = if dir == 1 {
                    ("impact", 40.25, 1174.875, 3174.875)
                } else {
                    ("idle", 0., 1131., 3131.)
                };
                assert_eq!(
                    (
                        target.state,
                        target.stun,
                        target.since,
                        target.statuses["shock"]
                    ),
                    expected
                );
            }
            for body in s
                .world()
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(109050167))
            {
                assert_eq!(body.track.freeze, 0.);
            }
        }
        let mut bodies = Vec::new();
        let mut touched = Vec::new();
        for e in s.events() {
            if matches!(
                e.kind,
                EventKind::Register {
                    object: 109050167,
                    ..
                }
            ) {
                bodies.push(e.entity);
            }
            if let Some(index) = bodies.iter().position(|&id| id == e.entity) {
                match &e.kind {
                    EventKind::Accept { target } => {
                        assert_eq!(target, "1");
                        touched.push(index + 1);
                    }
                    EventKind::Write { .. }
                    | EventKind::Status { .. }
                    | EventKind::Voice { .. } => panic!("VP1 body side effect: {e:?}"),
                    _ => {}
                }
            }
        }
        let r = s.report();
        assert_eq!(bodies.len(), 4);
        assert_eq!(touched, ordinals);
        assert_eq!(r.hits.len(), write_count);
        assert_eq!(r.targets, [("1".into(), 0)]);
        assert_eq!(r.states, [(status_at, "shock".into())]);
        assert_eq!(r.voices.len(), voices);
        assert_eq!(r.costs, [(0., 1711, 2, Some(40500.))]);
        assert_eq!(r.end, [(finish, 73, "complete".into())]);
        assert_eq!(r.hits.last().unwrap().0, last);
    }
}

#[test]
fn vp1_silhouettes_cannot_interrupt_a_launch() {
    // Practice-only counterexample. A zero-damage hit with a normal
    // reaction would interrupt the existing launch at these two poses.
    let sc = scene(1, 1, json!([{"x":713,"y":255,"mode":"mobile"}]));
    let mut s = start(sc);
    for (ms, hit) in [(468., 458.25), (819., 809.25)] {
        s.play_to(ms);
        let target = &s.world().targets()[0];
        assert_eq!(
            (target.state, target.since, target.freeze),
            ("air", hit, 30.25)
        );
    }
    s.play_to(3200.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 51);
    assert_eq!(r.hits.len(), 47);
    assert_eq!(r.targets, [("1".into(), 47)]);
    assert_eq!(r.states, [(117., "shock".into())]);
    assert_eq!(r.costs, [(0., 1711, 2, Some(40500.))]);
}

#[test]
fn vp1_overlaps_are_deduplicated_per_body_and_target() {
    // Practice-only. Suppress damaging hits to isolate the silhouette.
    let sc = scene(
        1,
        1,
        json!([
            {"x":713,"y":255,"evasion":1.0},
            {"x":713,"y":255,"mode":"immune"},
            {"x":713,"y":255,"evasion":1.0},
            {"x":1130,"y":255,"evasion":1.0}
        ]),
    );
    let mut s = start(sc);
    s.play_to(3200.);
    let r = s.report();
    assert!(r.hits.is_empty() && r.states.is_empty());
    let mut contacts = BTreeMap::new();
    for e in s.events() {
        match &e.kind {
            EventKind::Register {
                object: 109050167, ..
            } => {
                contacts.insert(e.entity, Vec::new());
            }
            EventKind::Accept { target } => {
                contacts.get_mut(&e.entity).unwrap().push(target.as_str())
            }
            _ => {}
        }
    }
    assert_eq!(contacts.len(), 4);
    for targets in contacts.values() {
        assert_eq!(targets, &["1", "3"]);
    }
    assert!(s.world().targets().iter().all(|t| t.last_contact.is_none()));
}

#[test]
fn hypervigilance_bodies_follow_their_own_markers_even_without_a_target() {
    for (v, bodies, wind) in [(0, 4, 4), (1, 4, 17), (2, 3, 4)] {
        let mut s = start(scene(v, 1, json!([])));
        s.play_to(3200.);
        let r = s.report();
        assert!(r.hits.is_empty() && r.contacts.is_empty() && r.states.is_empty());
        assert_eq!(
            r.objects.iter().filter(|x| x.1 == 109050167).count(),
            bodies
        );
        assert_eq!(r.objects.iter().filter(|x| x.1 == 25535).count(), wind);
        assert!(!r.objects.iter().any(|x| x.1 == 30582));
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn invisible_sword_continues_from_the_original_pose_after_early_release() {
    let mut s = start(fixed(2, 1));
    s.play_to(195.);
    assert!(s.world().active().is_some());
    let blade = |s: &Session| {
        let mut it = s
            .world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(109128303));
        let t = &it.next().unwrap().track;
        assert!(it.next().is_none());
        assert_eq!((t.pose.x, t.pose.y, t.pose.dir), (613., 255., 1));
        (t.origin.entity, t.stage.motion.clone())
    };
    let first = blade(&s);
    s.play_to(234.);
    assert!(s.world().active().is_none());
    s.input("left", true);
    s.advance(195.);
    s.input("left", false);
    assert!(s.world().actor().pose.x < 613.);
    let second = blade(&s);
    assert_eq!(first.0, second.0);
    assert_ne!(first.1, second.1);
    s.advance(2500.);
    let r = s.report();
    assert_eq!(r.objects.iter().filter(|x| x.1 == 109128303).count(), 1);
    assert_eq!(r.hits.len(), 32);
    assert!(r.hits.last().unwrap().0 > r.end[0].0);
    assert!(s.world().objects().is_empty());
}

#[test]
fn detached_melee_slows_down_while_the_mirage_keeps_its_own_clock() {
    let mut s = start(fixed(2, 1));
    s.play_to(312.);
    let w = s.world();
    let sword = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(109128303))
        .unwrap();
    assert!((sword.track.rate - 4.2354).abs() < 1e-6);
    let mut rates = w
        .objects()
        .iter()
        .filter(|o| matches!(o.track.object, Some(20033..=20036)))
        .map(|o| o.track.rate);
    assert!(rates.any(|r| r == 4.235));
    assert!(rates.any(|r| r == 1.));
    s.play_to(994.5);
    let r = s.report();
    let blades: Vec<_> = r
        .objects
        .iter()
        .filter_map(|(_, id)| (20033..=20036).contains(id).then_some(*id))
        .collect();
    assert_eq!(
        blades,
        [20033, 20035, 20034, 20036, 20035, 20033, 20036, 20034].repeat(3)
    );
    assert!(
        s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(109128303)
                && o.track.stage.motion == "illusionslashfinalvp2beamswd_00")
    );
}

#[test]
fn unlearned_shadow_and_light_mastery_boundary_are_separate_practice_controls() {
    // The isolated preset fixes these levels. Only the 22/14 combination
    // was recorded, the other settings exercise the practice controls.
    for (rank, passive, main, echoes) in [(6, 14, 12, 4), (7, 14, 24, 4), (22, 0, 24, 0)] {
        let mut sc = fixed(0, 1);
        sc.options["passives"] = json!({"4":rank,"239":passive});
        let mut s = start(sc);
        s.play_to(3600.);
        let r = s.report();
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack1").count(), main);
        assert_eq!(
            r.hits.iter().filter(|h| h.2 == "attack1_sol").count(),
            echoes
        );
        if passive == 0 {
            assert!(
                !r.objects
                    .iter()
                    .any(|x| matches!(x.1, 109050167 | 25535 | 30582))
            );
            assert!(!r.hits.iter().any(|x| x.2.ends_with("_sol")));
        }
    }
}

#[test]
fn manual_hold_taps_and_reset_do_not_repeat_the_skill_or_erase_late_hits() {
    for (v, end, hits) in [(0, 1330.875, 32), (1, 1330.875, 47), (2, 214.5, 32)] {
        for key in ["hold", "A", "X"] {
            let mut s = start(fixed(v, 1));
            assert!(s.press_skill(DANCE, v));
            s.advance(39.);
            if key != "hold" {
                s.input("A", false);
                // During the VP2 cast, late inputs are busy. Once it has
                // released, ordinary attacks can be used independently.
                for _ in 0..if v == 2 { 1 } else { 4 } {
                    s.advance(78.);
                    let accepted = if key == "A" {
                        s.press_skill(DANCE, v)
                    } else {
                        s.input(key, true)
                    };
                    assert_eq!(accepted, v != 2);
                    s.advance(39.);
                    s.input(key, false);
                }
            }
            s.advance(1600.);
            s.input("A", false);
            s.advance(1400.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 73)]);
            assert_eq!(r.costs, [(0., 1711, 2, Some(40500.))]);
            assert_eq!(r.hits.len(), hits);
            if key == "hold" || v == 2 {
                assert_eq!(r.end[0].0, end)
            } else {
                assert!(r.end[0].0 < end);
            }
            assert_eq!(r.refused.len(), usize::from(key != "hold" && v == 2));
            assert!(!s.press_skill(DANCE, v));
            assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
            s.reset();
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
            assert!(s.press_skill(DANCE, v));
            s.advance(195.);
            assert!(!s.world().objects().is_empty());
            s.reset();
            s.advance(3200.);
            assert!(s.report().hits.is_empty() && s.world().objects().is_empty());
        }
    }
}

#[test]
fn insufficient_resources_do_not_start_the_sword_or_its_echoes() {
    for v in 0..=2 {
        for (mp, cubes, reason) in [(1710, 2, "mp"), (1711, 1, "cubes")] {
            let mut sc = fixed(v, 1);
            sc.options["mp"] = mp.into();
            sc.options["cubes"] = cubes.into();
            let mut s = start(sc);
            s.play_to(2400.);
            let r = s.report();
            assert_eq!(r.refused, [(0., reason.into())]);
            assert!(r.begin.is_empty() && r.objects.is_empty() && r.costs.is_empty());
            assert_eq!(s.world().cooldown(73), 0.);
        }
    }
}
