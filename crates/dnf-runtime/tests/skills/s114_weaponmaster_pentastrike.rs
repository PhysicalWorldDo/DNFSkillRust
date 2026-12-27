//! Pentastrike, 0:1:114. The 7142 preset exhibited mutual exclusion with
//! Tempest. Its link selector was not directly readable or switchable.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const PENTASTRIKE: SkillKey = SkillKey::new(0, 1, 114);
const TEMPEST: SkillKey = SkillKey::new(0, 1, 86);
const SWORDS: SkillKey = SkillKey::new(0, 1, 245);

fn scene() -> Scenario {
    let mut sc = Scenario::new(PENTASTRIKE, 0).unwrap();
    sc.options["targets"] = json!([{
        "id":"bag", "x":713, "y":255, "dir":1, "mode":"lock", "hp":4_675_375_616_i64
    }]);
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn lead(s: &mut Session, skill: SkillKey, ms: f64) {
    assert!(s.press_skill(skill, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(ms - 39.);
    assert!(s.world().active().is_none());
}

fn blocked(s: &mut Session, skill: SkillKey, window_ms: f64) {
    let before = s.report();
    let timers = [86, 114, 245].map(|id| s.world().ready_at(id));
    let accepted = s.press_skill(skill, 0);
    s.input("A", false);
    s.advance(window_ms);
    let after = s.report();
    assert!(
        !accepted,
        "unexpected {skill} after {:?}: costs {:?}, objects {}, hits {}",
        before.begin,
        after.costs,
        after.objects.len(),
        after.hits.len()
    );
    assert_eq!(after.refused.last().unwrap().1, "cooldown");
    assert_eq!(after.actor, before.actor);
    assert_eq!(after.costs, before.costs);
    assert_eq!(after.begin, before.begin);
    assert_eq!(after.objects, before.objects);
    assert_eq!(after.hits, before.hits);
    assert_eq!(after.effects, before.effects);
    assert_eq!([86, 114, 245].map(|id| s.world().ready_at(id)), timers);
}

#[test]
fn tempest_and_the_first_link_exclude_each_other_after_returning_to_idle() {
    // Intervals between input_queued markers include the inter-window gap.
    for ms in [9686.206, 9741.597] {
        let mut s = start(scene());
        lead(&mut s, TEMPEST, ms);
        assert_eq!(s.report().hits.len(), 26);
        assert_eq!(s.world().ready_at(86), Some(135000.));
        assert_eq!(s.world().ready_at(114), None);
        blocked(&mut s, PENTASTRIKE, 7800.);
    }
    for ms in [8108.007, 8092.821] {
        let mut s = start(scene());
        lead(&mut s, PENTASTRIKE, ms);
        assert_eq!(s.report().hits.len(), 14);
        assert_eq!(s.world().ready_at(86), Some(135000.));
        assert_eq!(s.world().ready_at(245), None);
        blocked(&mut s, TEMPEST, 9500.);
    }
}

#[test]
fn tempest_history_does_not_lock_the_first_link_after_cooldown_or_reset() {
    // Practice-only expiry and reset boundaries.
    let mut s = start(scene());
    lead(&mut s, TEMPEST, 134_900.);
    assert!(!s.press_skill(PENTASTRIKE, 0));
    assert_eq!(s.world().ready_at(86), Some(135000.));
    s.advance(200.);
    assert!(s.press_skill(PENTASTRIKE, 0));
    s.advance(2890.);
    assert!(!s.world().objects().is_empty());
    s.reset();
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.events().is_empty());
    assert_eq!([86, 114].map(|id| s.world().ready_at(id)), [None; 2]);
    lead(&mut s, TEMPEST, 9800.);
    s.refresh_cooldowns();
    assert!(s.press_skill(PENTASTRIKE, 0));
}

#[test]
fn summoned_swords_do_not_block_the_first_link_or_own_its_five_attacks() {
    for ms in [2261.805, 2266.152] {
        let mut s = start(scene());
        lead(&mut s, SWORDS, ms);
        assert!(s.world().has("swords"));
        let ready = s.world().ready_at(245);
        assert!(s.press_skill(PENTASTRIKE, 0));
        s.input("A", false);
        s.advance(7800.);
        assert_eq!(s.world().ready_at(245), ready);
        assert_eq!(s.report().costs.len(), 2);
        let writes = s
            .events()
            .iter()
            .filter(|e| e.skill == PENTASTRIKE && matches!(e.kind, EventKind::Write { .. }));
        assert_eq!(writes.count(), 14);
    }
}

#[test]
fn summoned_swords_allow_the_first_link_even_without_a_target() {
    for ms in [2250.127, 2287.067] {
        let mut sc = scene();
        sc.options["targets"] = json!([]);
        let mut s = start(sc);
        lead(&mut s, SWORDS, ms);
        assert!(s.world().has("swords"));
        let ready = s.world().ready_at(245);
        lead(&mut s, PENTASTRIKE, 7800.);
        assert_eq!(s.world().ready_at(245), ready);
        let r = s.report();
        assert_eq!(r.objects.iter().filter(|o| o.1 == 109062055).count(), 5);
        assert!(r.hits.is_empty() && r.contacts.is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn the_first_link_leaves_the_sword_summon_available_during_the_fade() {
    // Only the initial 2100 ms of Handling Sword were observed.
    for ms in [7049.310, 7104.526] {
        let mut s = start(scene());
        lead(&mut s, PENTASTRIKE, ms);
        assert_eq!(s.world().ready_at(245), None);
        assert!(s.world().cooldown(86) > 0.);
        lead(&mut s, SWORDS, 2100.);
        assert!(s.world().has("swords"));
        let r = s.report();
        assert_eq!(r.begin.iter().map(|x| x.1).collect::<Vec<_>>(), [114, 245]);
        assert_eq!(r.objects.iter().filter(|o| o.1 == 25576).count(), 5);
        assert_eq!(r.hits.len(), 14);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn the_second_link_does_not_consult_or_restart_tempest_cooldown() {
    // Rust control only. Supply the summoned swords before trying link two.
    let mut s = start(scene());
    lead(&mut s, TEMPEST, 9800.);
    lead(&mut s, SWORDS, 2200.);
    assert!(s.world().has("swords") && s.world().cooldown(86) > 0.);
    let ready = s.world().ready_at(86);
    assert!(s.press_skill(PENTASTRIKE, 1));
    assert_eq!(s.world().ready_at(86), ready);
}

#[test]
fn independent_blades_hit_the_same_world_target_in_both_directions() {
    for dir in [1, -1] {
        let mut sc = scene();
        sc.options["dir"] = dir.into();
        let mut s = start(sc);
        s.play_to(5500.);
        assert_eq!(s.world().actor().pose.x, 613. + 100. * f64::from(dir));
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        s.play_to(7800.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.costs, [(0., 4061, 15, Some(270000.))]);
        assert_eq!(r.contacts.len(), 14);
        let mut blades = Vec::new();
        let mut writes = Vec::new();
        for event in s.events().iter().filter(|e| e.skill == PENTASTRIKE) {
            match &event.kind {
                EventKind::Register { object, .. } => {
                    assert_eq!(*object, 109062055);
                    assert!(!blades.contains(&event.entity));
                    blades.push(event.entity);
                }
                EventKind::Write {
                    target, key, net, ..
                } => {
                    assert_eq!((target.as_str(), *net), ("bag", 0));
                    writes.push((event.entity, key.as_str(), event.time));
                }
                _ => {}
            }
        }
        assert_eq!(blades.len(), 5);
        let mut hits = writes.into_iter();
        for (i, (count, interval)) in [(1, 0.), (1, 0.), (6, 50.), (5, 70.), (1, 0.)]
            .into_iter()
            .enumerate()
        {
            for n in 0..count {
                let (owner, key, time) = hits.next().unwrap();
                assert_eq!(owner, blades[i]);
                assert_eq!(key, format!("attack{}", i + 1));
                let due = r.objects[i].0 + f64::from(n) * interval;
                assert!((time - due).abs() <= s.world().base_step());
            }
        }
        assert!(hits.next().is_none());
        assert_eq!(s.world().actor().pose.x, 613.);
        assert_eq!(r.removals.len(), 5);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn resources_are_checked_before_arming_either_cooldown_even_on_a_whiff() {
    for (mp, cubes, reason) in [
        (4060, 15, Some("mp")),
        (4061, 14, Some("cubes")),
        (4061, 15, None),
    ] {
        let mut sc = scene();
        sc.options["targets"] = json!([]);
        sc.options["mp"] = mp.into();
        sc.options["cubes"] = cubes.into();
        let mut s = start(sc);
        s.play_to(7800.);
        let r = s.report();
        assert!(r.contacts.is_empty() && r.hits.is_empty());
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        if let Some(reason) = reason {
            assert_eq!(r.refused, [(0., reason.to_string())]);
            assert!(r.begin.is_empty() && r.costs.is_empty() && r.objects.is_empty());
            assert_eq!([86, 114].map(|id| s.world().ready_at(id)), [None; 2]);
        } else {
            assert!(r.refused.is_empty());
            assert_eq!((r.objects.len(), r.removals.len()), (5, 5));
            assert_eq!((r.actor[4], r.actor[5]), (0., 0.));
            assert_eq!(s.world().ready_at(86), Some(135000.));
            assert_eq!(s.world().ready_at(114), Some(270000.));
        }
    }
}
