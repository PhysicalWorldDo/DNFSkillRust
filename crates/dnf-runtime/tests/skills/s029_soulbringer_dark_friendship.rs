//! 7142 exposed refreshes for 29 but no rank read or incoming elemental hit.
//! The on/off comparison and Shift below are Rust practice controls.
use dnf_catalog::SkillKind;
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use dnf_skills::registry::registered;
use serde_json::json;

const FRIENDSHIP: SkillKey = SkillKey::new(0, 2, 29);
const SLASH: SkillKey = SkillKey::new(0, 2, 5);

#[test]
fn both_notes_describe_the_slash_demo_and_its_resistance_limit() {
    let skill = registered(FRIENDSHIP).unwrap();
    assert_eq!(skill.kind, SkillKind::Passive);
    let controls = skill.controls();
    assert_eq!(controls.selected, 0);
    assert_eq!(controls.tags.len(), 2);
    assert_eq!(controls.notes.len(), 2);
    for (variant, note) in controls.notes.iter().enumerate() {
        assert_eq!(controls.demonstration(variant as u32), Some(SLASH.id));
        // The legacy HUD maps A to V for passives and Q to Z.
        assert!(note.contains('A') && note.contains("鬼斩"), "{note}");
        assert!(
            !note.contains(['Q', 'Z']),
            "unexpected linked input: {note}"
        );
        assert!(note.contains("无法") && note.contains("自身抗性"), "{note}");
    }
    assert!(controls.notes[1].contains("关闭"));
}

#[test]
fn reserved_z_does_not_advertise_an_incoming_attack() {
    let controls = registered(FRIENDSHIP).unwrap().controls();
    // Removing the label would route a standing Z to Upward Slash (46).
    let link = controls.link.as_deref().unwrap();
    assert!(!link.trim().is_empty());
    assert_eq!(controls.linked(0), None);
    assert_eq!(controls.linked(1), None);
    assert!(link.contains("不触发受击"), "Z {link}");
}

#[test]
fn linked_with_or_without_down_cannot_damage_the_actor_or_start_a_cast() {
    let media = crate::media();
    for variant in [0, 1] {
        let mut scene = Scenario::new(FRIENDSHIP, variant).unwrap();
        scene.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert!(!s.press_skill(FRIENDSHIP, variant));
        let initial = s.report();
        for down in [false, true] {
            if down {
                s.input("down", true);
            }
            assert!(!s.input("linked", true));
            s.input("linked", false);
            if down {
                s.input("down", false);
            }
            s.advance(39.);
            let r = s.report();
            assert_eq!(r.actor, initial.actor);
            assert!(r.begin.is_empty() && r.costs.is_empty() && r.objects.is_empty());
            assert_eq!(s.world().ready_at(FRIENDSHIP.id), None);
            assert!(
                !s.events()
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::Incoming { .. }))
            );
        }

        // Positive control for the separate, untyped training hit.
        let hp = s.world().actor().hp;
        assert!(s.input("shift", true));
        s.input("shift", false);
        let lost = hp - s.world().actor().hp;
        assert!(lost > 0);
        assert!(
            s.events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Incoming { accepted } if accepted == lost))
        );
        s.reset();
        assert_eq!(s.report().actor, initial.actor);
    }
}

// A locked target reports zero net HP loss even if an outgoing modifier changes.
fn slash_inputs(s: &Session) -> Vec<(i64, bool)> {
    s.events()
        .iter()
        .filter_map(|event| match &event.kind {
            EventKind::Write { damage_input, .. } => {
                assert_eq!(event.skill, SLASH);
                let input = damage_input.unwrap();
                Some((input.attack, input.light))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn toggling_only_friendship_preserves_ghost_slash_in_replay_and_after_reset() {
    let media = crate::media();
    let [enabled, disabled] = [(0, 1), (1, 0)].map(|(variant, rank)| {
        let mut scene = Scenario::new(FRIENDSHIP, variant).unwrap();
        scene.options["targets"] =
            json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let mut other_levels = s.world().actor().passives.clone();
        assert_eq!(other_levels.remove(&FRIENDSHIP.id), Some(rank));

        s.replay();
        let demo = s.report();
        assert!(demo.missing.is_empty() && demo.refused.is_empty());
        assert_eq!(demo.begin, [(0., SLASH.id)]);
        assert_eq!(
            demo.hits.iter().map(|h| h.2.as_str()).collect::<Vec<_>>(),
            ["awakeattack", "awakedrive"]
        );
        assert_eq!(s.world().ready_at(FRIENDSHIP.id), None);
        let inputs = slash_inputs(&s);
        assert_eq!(inputs.len(), 2);

        s.reset();
        assert_eq!(s.world().actor().passives[&FRIENDSHIP.id], rank);
        assert!(s.press_skill(SLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(1500.);
        let manual = s.report();
        assert_eq!(manual.hits, demo.hits);
        assert_eq!(manual.costs, demo.costs);
        assert_eq!(slash_inputs(&s), inputs);
        (other_levels, inputs)
    });
    assert_eq!(enabled, disabled);
}
