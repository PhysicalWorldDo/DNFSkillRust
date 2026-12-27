//! Light-sword Rise in 7142. The target remains at world x=713 in both directions.
//! Stance, passive switches and cooldown boundaries are Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::rule::Rules;
use dnf_sim::world::EventKind;
use dnf_skills::registry::REGISTRY;
use serde_json::json;

const RISE: SkillKey = SkillKey::new(0, 1, 109);
const STANCE: SkillKey = SkillKey::new(0, 1, 105);
const SWORD: u32 = 109061806;

fn scene(dir: i32, empty: bool) -> Scenario {
    let mut sc = Scenario::new(RISE, 0).unwrap();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"id":"bag","mode":"lock","x":713,"y":255,"dir":1,"hp":4675375616_i64}])
    };
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn inputs(s: &Session) -> Vec<(bool, i64)> {
    let sword = s
        .events()
        .iter()
        .find(|e| e.skill == RISE && matches!(e.kind, EventKind::Register { object: SWORD, .. }));
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                target,
                key,
                net,
                damage_input,
                ..
            } = &e.kind
            else {
                return None;
            };
            if e.skill != RISE {
                return None;
            }
            assert_eq!((target.as_str(), key.as_str(), *net), ("bag", "attack1", 0));
            if e.entity != 0 {
                let source = sword.unwrap();
                assert_eq!((e.entity, e.cast), (source.entity, source.cast));
            }
            Some((e.entity != 0, damage_input.unwrap().attack))
        })
        .collect()
}

const WRITES: [(bool, i64); 4] = [
    (false, 78415),
    (false, 78415),
    (false, 78415),
    (true, 75471),
];

#[test]
fn the_actor_and_sword_use_different_scales_on_the_same_attack_record() {
    for dir in [1, -1] {
        let mut s = start(scene(dir, false));
        s.play_to(1350.);
        assert_eq!(inputs(&s), WRITES);
        let r = s.report();
        assert_eq!(r.targets, [("bag".to_owned(), 0)]);
        assert_eq!(r.costs, [(0., 317, 0, Some(7200.))]);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn each_body_hit_waits_for_hit_stop_only_and_the_sword_advances_independently() {
    // Relative to input_queued. Two independent contact traces per direction.
    for (dir, observed) in [
        (1, [154.484, 176.525, 203.458, 273.370]),
        (1, [146.934, 172.997, 196.046, 269.290]),
        (-1, [151.872, 179.583, 202.798, 274.590]),
        (-1, [148.154, 171.771, 196.721, 270.674]),
    ] {
        let mut s = start(scene(dir, false));
        s.play_to(1300.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 4);
        for ((at, _), expected) in r.contacts.iter().zip(observed) {
            assert!((at - expected).abs() <= 19.5, "{dir}: {at} vs {expected}");
        }
        assert!((r.motions[2].0 - 527.).abs() <= 19.5);
        assert!((r.end[0].0 - 1064.).abs() <= 19.5);
    }
}

#[test]
fn the_blade_stays_at_the_apex_through_descent_even_without_a_target() {
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut s = start(scene(dir, empty));
        s.play_to(546.);
        let w = s.world();
        assert_eq!(w.objects().len(), 1);
        let blade = w.objects()[0].track.pose;
        assert_eq!(w.objects()[0].track.object, Some(SWORD));
        assert_eq!(w.active().unwrap().stage.motion, "jump");
        assert!((blade.z - 171.).abs() <= 6., "{blade:?}");
        assert!((blade.x - (613. + 44. * dir as f64)).abs() <= 1.);
        assert_eq!(blade.y, 256.);
        s.play_to(936.);
        assert!(s.world().actor().pose.z < blade.z);
        let tail = s.world().objects()[0].track.pose;
        assert_eq!([tail.x, tail.y, tail.z], [blade.x, blade.y, blade.z]);
        s.play_to(1220.);
        let r = s.report();
        assert_eq!(&r.actor[..3], &[613. + 45. * dir as f64, 255., 0.]);
        assert_eq!(r.removals.len(), 1);
        assert!((r.removals[0].0 - 1002.).abs() <= 19.5);
        assert_eq!(r.effects.len(), 4);
        assert_eq!(r.releases.len(), 4);
        assert_eq!(r.hits.len(), if empty { 0 } else { 4 });
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(s.world().active().is_none());
    }
}

#[test]
fn linked_rise_keeps_the_three_body_hits_when_the_passive_is_disabled() {
    for rank in [0, 1, 7] {
        let mut sc = Scenario::new(STANCE, 2).unwrap();
        sc.options["targets"] = scene(1, false).options["targets"].clone();
        sc.options["passives"] = json!({"112":rank});
        let mut s = start(sc);
        s.play_to(1300.);
        let r = s.report();
        assert_eq!(r.begin.iter().map(|x| x.1).collect::<Vec<_>>(), [105, 109]);
        assert_eq!(r.end[0].2, "chain");
        assert_eq!(r.objects.len(), usize::from(rank != 0));
        let mut expected = WRITES[..3].to_vec();
        if rank != 0 {
            expected.push((true, if rank == 1 { 47009 } else { 75471 }));
        }
        assert_eq!(inputs(&s), expected);
    }
}

#[test]
fn force_applies_once_to_both_sources_and_reset_clears_it() {
    let mut s = start(scene(1, false));
    for (id, wait) in [(105, 156.), (110, 390.), (109, 1300.)] {
        assert!(s.press_skill(SkillKey::new(0, 1, id), 0));
        s.input("A", false);
        s.advance(wait);
    }
    assert!(s.world().has("force"));
    let boosted = inputs(&s);
    assert_eq!(boosted.len(), 4);
    for ((obj, amount), (sword, base)) in boosted.into_iter().zip(WRITES) {
        assert_eq!(obj, sword);
        assert!(((amount + 100) as f64 - (base + 100) as f64 * 1.4).abs() < 2.);
    }
    s.reset();
    assert!(!s.world().has("force"));
    assert!(s.events().is_empty());
    assert!(s.press_skill(RISE, 0));
    s.input("A", false);
    s.advance(1300.);
    assert_eq!(inputs(&s), WRITES);
}

#[test]
fn denied_cast_and_recovery_do_not_leave_a_sword_or_double_charge() {
    let mut denied = scene(1, false);
    denied.options["mp"] = 316.into();
    let mut s = start(denied);
    s.play_to(1200.);
    let r = s.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.costs.is_empty() && r.objects.is_empty() && r.contacts.is_empty());
    let mut s = start(scene(1, false));
    s.play_to(1200.);
    assert!(!s.press_skill(RISE, 0));
    s.input("A", false);
    assert_eq!(s.report().costs.len(), 1);
    s.advance(6200.);
    assert!(s.press_skill(RISE, 0));
    s.input("A", false);
    s.advance(1300.);
    let r = s.report();
    assert_eq!(
        (r.costs.len(), r.objects.len(), r.removals.len()),
        (2, 2, 2)
    );
    assert_eq!(r.refused[0].1, "cooldown");
}

#[test]
fn manual_rise_scales_both_sources_with_the_cast_level() {
    // 109 column 6 stays at -20 for ranks 1..=70. The base attack still grows.
    for (level, body, sword) in [
        (1, 14824, 14264),
        (20, 43591, 41953),
        (43, 78415, 75471),
        (70, 119295, 114818),
    ] {
        let mut sc = scene(1, false);
        sc.options["level"] = level.into();
        let mut s = start(sc);
        assert!(s.input("A", true));
        assert_eq!(s.world().active().unwrap().request().level, level);
        s.input("A", false);
        s.advance(1300.);
        assert_eq!(
            inputs(&s),
            [(false, body), (false, body), (false, body), (true, sword)]
        );

        // A bar press issues the skill's catalog rank even if the preceding
        // scene selected a different rank. Confirm the effective request.
        s.reset();
        assert!(s.press_skill(RISE, 0));
        assert_eq!(s.world().active().unwrap().request().level, 43);
        s.input("A", false);
        s.advance(1300.);
        assert_eq!(inputs(&s), WRITES);
    }
}

#[test]
fn an_airborne_cancel_preserves_the_already_created_swords_origin() {
    for (ms, allowed) in [(39., false), (234., true), (1209., false)] {
        let mut s = start(scene(1, false));
        s.play_to(ms);
        assert_eq!(s.input("linked", true), allowed);
        s.input("linked", false);
        s.advance(1400.);
        let r = s.report();
        assert_eq!(r.begin.iter().any(|&(_, id)| id == 16), allowed);
        assert_eq!(r.actor[2], 0.);
        assert_eq!(r.costs.len(), if allowed { 2 } else { 1 });
        assert_eq!(inputs(&s), WRITES);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn the_object_override_is_local_to_light_sword_rise() {
    for weapon in ["light", "short", "heavy", "katana", "blunt"] {
        let mut sc = scene(1, false);
        sc.options["weapon"] = weapon.into();
        let s = start(sc);
        let w = s.world();
        let req = w.selection();
        let normal = REGISTRY.damage_input(w, req, "attack1", 0.).unwrap().attack;
        let with = |object| {
            REGISTRY
                .damage_input_from(w, req, "attack1", 0., object)
                .unwrap()
                .attack
        };
        assert_eq!(with(None), normal);
        assert_eq!(with(Some(109061919)), normal);
        if weapon == "light" {
            assert_eq!((normal, with(Some(SWORD))), (78415, 75471));
        } else {
            assert_eq!(with(Some(SWORD)), normal);
        }
    }
}

#[test]
fn a_previous_casts_periodic_writes_keep_their_original_input_during_rise() {
    let mut s = start(scene(1, false));
    let draw = SkillKey::new(0, 1, 9);
    assert!(s.press_skill(draw, 2));
    s.input("A", false);
    s.advance(1300.);
    let req = s.world().selection();
    assert_eq!(req.key, draw);
    let expected = REGISTRY
        .damage_input(s.world(), req, "attack3", 0.)
        .unwrap()
        .attack;
    assert!(s.press_skill(RISE, 0));
    s.input("A", false);
    s.advance(1300.);
    assert_eq!(inputs(&s), WRITES);
    let mut periodic = 0;
    for e in s.events() {
        if let EventKind::Write {
            key, damage_input, ..
        } = &e.kind
            && key == "attack3"
            && e.time > 1300.
            && e.time < 2300.
        {
            assert_eq!(e.skill, draw);
            assert_eq!(damage_input.unwrap().attack, expected);
            periodic += 1;
        }
    }
    assert!(periodic > 0);
}
