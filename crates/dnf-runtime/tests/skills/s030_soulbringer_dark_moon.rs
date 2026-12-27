//! 7142 identifies skill 30 with action 110. The recordings do not supply
//! its learned rank, the actor's elemental bonus or an ally's resistance.
//! The two selections and stat overrides below are Rust practice controls.
use dnf_catalog::SkillKind;
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::{damage::TrialStats, world::EventKind};
use dnf_skills::registry::registered;
use serde_json::json;

const MOON: SkillKey = SkillKey::new(0, 2, 30);
const SLASH: SkillKey = SkillKey::new(0, 2, 5);

fn scene(variant: u32) -> Scenario {
    let mut sc = Scenario::new(MOON, variant).unwrap();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    sc
}

#[test]
fn dark_moon_help_separates_own_elemental_attack_and_allied_resistance() {
    let skill = registered(MOON).unwrap();
    assert_eq!(skill.kind, SkillKind::Passive);
    assert_eq!(skill.action, Some(110));
    let controls = skill.controls();
    assert_eq!(controls.notes.len(), 2);
    for note in &controls.notes {
        assert!(note.contains('A') && note.contains("鬼斩"), "{note}");
        assert!(!note.contains(['Q', 'Z']), "{note}");
    }
    let note = &controls.notes[0];
    assert!(
        note.contains("自身") && (note.contains("属强") || note.contains("强化")),
        "{note}"
    );
    assert!(
        note.contains("队友") && (note.contains("暗抗") || note.contains("暗属性抗性")),
        "{note}"
    );
    assert!(
        note.contains(['未', '待']) || note.contains("无法"),
        "{note}"
    );
    assert!(controls.notes[1].contains("关闭") && controls.notes[1].contains("暗月降临"));
}

#[test]
fn dark_moon_reserves_z_without_advertising_ghost_liberation() {
    let controls = registered(MOON).unwrap().controls();
    for variant in [0, 1] {
        assert_eq!(controls.demonstration(variant), Some(SLASH.id));
        assert_eq!(controls.linked(variant), None);
    }
    // Dropping the label entirely would route bare Z to Upward Slash.
    let link = controls.link.as_deref().unwrap();
    assert!(!link.trim().is_empty());
    assert_ne!(link, "鬼神解放");
}

#[test]
fn dark_moon_switch_changes_only_its_rank_and_survives_reset() {
    let media = crate::media();
    let rank = registered(MOON).unwrap().level;
    assert!(rank > 0);
    for affinity in [0, registered(SkillKey::new(0, 2, 29)).unwrap().level] {
        let mut on = scene(0);
        let mut off = scene(1);
        for sc in [&mut on, &mut off] {
            sc.options["passives"] = json!({"29":affinity});
        }
        let enabled = Session::new(media.clone(), on).unwrap();
        let mut expected = enabled.world().actor().passives.clone();
        assert_eq!(expected[&29], affinity);
        assert_eq!(expected.insert(MOON.id, 0), Some(rank));
        let mut disabled = Session::new(media.clone(), off).unwrap();
        assert_eq!(disabled.world().actor().passives, expected);
        disabled.replay();
        disabled.reset();
        assert_eq!(disabled.world().actor().passives, expected);
    }
}

#[test]
fn dark_moon_demo_and_manual_input_only_cast_ghost_slash() {
    let media = crate::media();
    for variant in [0, 1] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        let initial = s.events().len();
        assert!(!s.press_skill(MOON, variant));
        assert_eq!(s.events().len(), initial);
        s.replay();
        let demo = s.report();
        assert!(demo.missing.is_empty() && demo.refused.is_empty());
        assert_eq!(demo.begin, [(0., SLASH.id)]);
        assert_eq!(demo.hits.len(), 2);
        assert!(demo.hits.iter().all(|hit| hit.3 == 0));

        s.reset();
        assert!(!s.input("linked", true));
        s.input("linked", false);
        assert!(s.input("A", true));
        s.advance(39.);
        s.input("A", false);
        assert!(!s.input("linked", true));
        s.input("linked", false);
        s.advance(1000.);
        let manual = s.report();
        assert_eq!(manual.begin, demo.begin);
        assert_eq!(manual.hits, demo.hits);
        assert_eq!(manual.costs, demo.costs);
        assert!(manual.refused.is_empty() && s.world().active().is_none());
        assert_eq!(s.world().ready_at(MOON.id), None);
    }
}

#[test]
fn dark_moon_does_not_turn_an_enemy_or_empty_lane_into_an_ally() {
    let media = crate::media();
    let mut slash = Scenario::new(SLASH, 0).unwrap();
    slash.options["targets"] = scene(0).options["targets"].clone();
    let mut reference = Session::new(media.clone(), slash).unwrap();
    reference.play_to(1000.);
    for variant in [0, 1] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        s.play_to(1000.);
        let bag = s.report();
        assert_eq!(bag.targets.len(), 1);
        assert_eq!(bag.states, reference.report().states);
        assert!(!bag.hits.is_empty());
        assert!(bag.hits.iter().all(|hit| hit.1 == bag.targets[0].0));

        let mut empty = scene(variant);
        empty.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), empty).unwrap();
        s.play_to(1000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., SLASH.id)]);
        assert!(r.targets.is_empty() && r.contacts.is_empty());
        assert!(r.hits.is_empty() && r.states.is_empty());
    }
}

#[test]
fn dark_moon_keeps_actor_stat_input_separate_from_slash_coefficients() {
    let media = crate::media();
    // Use an unlocked bag and neutral training scales to expose the existing
    // actor stat path. Doubling the test input models no native skill value.
    let probe = |variant, factor| {
        let mut sc = scene(variant);
        sc.options["targets"][0]["mode"] = json!("bag");
        sc.options["stats"] = json!({"lightFactor":factor,"targetFactor":1.,"finalFactor":1.});
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(1000.);
        let mut inputs = Vec::new();
        let mut damage = Vec::new();
        for event in s.events() {
            if let EventKind::Write {
                key,
                damage_input,
                net,
                ..
            } = &event.kind
            {
                assert_eq!(event.skill, SLASH);
                let input = damage_input.unwrap();
                assert!(input.light);
                inputs.push((key.clone(), input.attack));
                damage.push(*net);
            }
        }
        assert_eq!(inputs.len(), 2);
        (inputs, damage)
    };
    let base = TrialStats::default().light_factor;
    let (reference, _) = probe(1, base);
    for variant in [0, 1] {
        let (inputs, damage) = probe(variant, base);
        let (raised_inputs, raised_damage) = probe(variant, base * 2.);
        assert_eq!(inputs, reference);
        assert_eq!(raised_inputs, inputs);
        assert!(damage.iter().zip(raised_damage).all(|(&a, b)| b > a));
    }
}
