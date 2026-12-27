//! 7142 reported eligibility for action 149 in stance, but no recorded input cast it.
//! Successful casts below exercise the practice rules, including the demo.
use dnf_catalog::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const FORCE: SkillKey = SkillKey::new(0, 1, 110);
const STANCE: SkillKey = SkillKey::new(0, 1, 105);

fn practice(variant: u32, mp: i64, empty: bool) -> Session {
    let mut scene = Scenario::new(FORCE, variant).unwrap();
    scene.options["mp"] = mp.into();
    scene.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713, "y":255, "mode":"lock"}])
    };
    Session::new(crate::media(), scene).unwrap()
}

fn tap(s: &mut Session, skill: SkillKey) {
    assert!(s.press_skill(skill, 0));
    s.advance(39.);
    s.input("A", false);
}

#[test]
fn manual_force_at_rest_never_reserves_a_cast() {
    // Both 3500 ms direct requests per condition were removed unconsumed.
    // Use the manual shortcut without the demo's linked stance opener.
    for empty in [false, true] {
        let mut s = practice(0, 110, empty);
        let pose = s.world().actor().pose;
        assert!(!s.press_skill(FORCE, 0));
        s.advance(3500.);
        let w = s.world();
        assert_eq!(w.actor().pose, pose);
        assert_eq!(w.actor().mp, 110);
        assert_eq!(w.ready_at(110), None);
        assert!(!w.has("force") && w.active().is_none());
        let r = s.report();
        assert_eq!(r.refused, [(0., "先按 Q 进入流心".into())]);
        assert!(r.begin.is_empty() && r.motions.is_empty() && r.costs.is_empty());
        assert!(r.effects.is_empty() && r.voices.is_empty() && r.buffs.is_empty());
        assert!(r.objects.is_empty() && r.hits.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn manual_and_demo_pay_for_their_own_opener_and_leave_one_force_buff() {
    for (variant, mp, start) in [(0, 110, 78.), (1, 90, 0.)] {
        let mut s = practice(variant, mp, true);
        s.play_to(start + 234.);
        assert!(!s.world().has("force"));
        s.play_to(start + 273.);
        let w = s.world();
        let buff = w.buffs()["force"];
        assert_eq!(buff.origin.request.key, FORCE);
        assert_eq!(w.active().unwrap().stage.motion, "106");
        assert_eq!(w.actor().mp, 0);
        s.play_to(63000.);
        let r = s.report();
        if variant == 0 {
            assert_eq!(r.begin, [(0., 105), (start, 110)]);
            assert_eq!(r.costs[0], (0., 20, 0, Some(900.)));
        } else {
            assert_eq!(r.begin, [(start, 110)]);
        }
        assert_eq!(r.costs.len(), r.begin.len());
        assert_eq!(r.costs.last(), Some(&(start, 90, 0, Some(4500.))));
        assert_eq!(r.buffs, [(buff.start, "force".into())]);
        assert_eq!(r.effects.len(), 1);
        assert!(
            r.effects[0]
                .1
                .ends_with("/flow_mind_power_up_hit_effect.ani")
        );
        assert_eq!(r.releases.len(), 1);
        assert_eq!(r.releases[0].1, r.effects[0].1);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        assert!(s.world().has("force") && r.hits.is_empty() && r.contacts.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
        s.reset();
        assert!(!s.world().has("force") && s.events().is_empty());
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().ready_at(110), None);
    }
}

#[test]
fn insufficient_mp_leaves_the_stance_and_interruption_preserves_only_applied_force() {
    let mut short = practice(0, 109, false);
    short.play_to(600.);
    assert_eq!(short.report().refused, [(78., "mp".into())]);
    assert_eq!(short.world().actor().mp, 89);
    assert_eq!(short.world().active().unwrap().skill(), 105);
    assert_eq!(short.world().ready_at(110), None);
    assert!(!short.world().has("force") && short.report().effects.is_empty());

    for (time, applied, next) in [(156., false, 105), (565.5, true, 107)] {
        let mut s = practice(0, 1000, false);
        s.play_to(time);
        assert!(s.input("shift", true));
        s.input("shift", false);
        s.advance(1100.);
        assert_eq!(s.report().end.last().unwrap().2, "interrupted");
        assert_eq!(s.world().has("force"), applied);
        assert!(s.world().effects().is_empty());
        assert!(s.input("linked", true));
        assert_eq!(s.world().active().unwrap().skill(), next);
    }
}

#[test]
fn recasting_after_cooldown_refreshes_the_source_without_stacking() {
    let mut s = practice(0, 220, false);
    s.play_to(600.);
    let first = s.world().buffs()["force"];
    assert!(!s.press_skill(FORCE, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
    assert_eq!(s.world().actor().mp, 110);
    s.play_to(5100.);
    assert!(!s.press_skill(FORCE, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "先按 Q 进入流心");
    assert_eq!(s.world().cooldown(110), 0.);
    tap(&mut s, STANCE);
    tap(&mut s, FORCE);
    assert_eq!(s.world().buffs()["force"].origin.cast, first.origin.cast);
    s.advance(400.);
    let second = s.world().buffs()["force"];
    assert_ne!(first.origin.cast, second.origin.cast);
    assert_eq!(s.world().actor().mp, 0);
    assert_eq!(s.report().buffs.len(), 1);
    let refresh: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| {
            matches!(e.kind, EventKind::RefreshBuff { key: "force", .. })
                .then_some((e.cast, e.time))
        })
        .collect();
    assert_eq!(refresh, [(second.origin.cast, second.start)]);
}

#[test]
fn force_applies_once_to_each_flow_hit_and_leaves_basic_attacks_alone() {
    // Compare the same build's pre-mitigation inputs. The recordings do
    // not establish how much a successful Force cast adds to each hit.
    for (id, hits) in [(107, 4), (108, 1), (109, 4), (174, 1)] {
        let mut base = Vec::new();
        for casts in 0..=2 {
            let mut s = practice(0, 10000, false);
            for _ in 0..casts {
                tap(&mut s, STANCE);
                tap(&mut s, FORCE);
                s.advance(5000.);
            }
            assert_eq!(s.world().has("force"), casts > 0);
            if id != 174 {
                tap(&mut s, SkillKey::new(0, 1, id));
            }
            if matches!(id, 108 | 174) {
                s.advance(91.);
                assert!(s.input("X", true));
                s.input("X", false);
            }
            s.advance(2000.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            let writes: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Write { damage_input, .. } if e.skill.id == id => {
                        Some((e.entity != 0, damage_input.unwrap().attack + 100))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(writes.len(), hits, "skill {id}");
            assert_eq!(
                writes.iter().filter(|(child, _)| *child).count(),
                usize::from(id == 109)
            );
            if casts == 0 {
                base = writes;
                continue;
            }
            for (&(child, value), &(was_child, raw)) in writes.iter().zip(&base) {
                assert_eq!(child, was_child);
                if id == 174 {
                    assert_eq!(value, raw);
                } else {
                    // Level 10 adds 400 per mille before truncating to an integer.
                    assert!(
                        (raw * 14 / 10..=(raw + 1) * 14 / 10).contains(&value),
                        "skill {id}, casts {casts}, base {raw}, boosted {value}"
                    );
                }
            }
        }
    }
}
