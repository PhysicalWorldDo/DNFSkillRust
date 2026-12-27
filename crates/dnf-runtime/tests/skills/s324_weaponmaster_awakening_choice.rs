//! Clues to Awakening (0:1:324). The 7142 Tempest recordings have 112
//! at rank 7 and no 324 modifier. Other choices are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::{REGISTRY, linked, registered};
use serde_json::json;

const CHOICE: SkillKey = SkillKey::new(0, 1, 324);

fn scene(variant: u32) -> Scenario {
    let mut sc = Scenario::new(CHOICE, variant).unwrap();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

#[test]
fn only_the_two_predecessors_are_selectable() {
    let skill = registered(CHOICE).unwrap();
    assert_eq!((skill.level, skill.maximum), (0, 50));
    assert_eq!(skill.controls().selected, 0);
    assert_eq!(
        skill.controls().demo.as_deref(),
        Some([86, 86, 86, 245].as_slice())
    );
    assert!(Scenario::new(CHOICE, 4).is_err());
}

#[test]
fn demos_pay_only_for_their_primary_and_reset_to_the_chosen_preset() {
    let media = crate::media();
    for (variant, neo, rank, owner, mp, cubes, cd) in [
        (0, 7, 0, 86, 2758, 5, 135000.),
        (1, 0, 0, 86, 2758, 5, 135000.),
        (2, 0, 1, 86, 2758, 5, 135000.),
        (3, 0, 1, 245, 2665, 10, 170000.),
    ] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        assert!(!s.press_skill(CHOICE, variant));
        assert!(s.events().is_empty());
        // Handling Sword's finish outlives the summoning action and its
        // 8 s control window. Run the passive's entire demonstration.
        s.replay();
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().active().is_none() && !s.world().has("swords"));
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert_eq!(r.effects.len(), r.releases.len());
        assert_eq!(r.begin, [(0., owner)]);
        assert_eq!(r.costs, [(0., mp, cubes, Some(cd))]);
        assert_eq!(s.world().ready_at(owner), Some(cd));
        for id in [86, 245, 114, 324] {
            if id != owner {
                assert_eq!(s.world().ready_at(id), None);
            }
        }
        assert!(!s.input("A", true));
        assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
        assert_eq!(s.report().costs, r.costs);
        s.reset();
        let levels = &s.world().actor().passives;
        assert_eq!((levels[&112], levels[&324]), (neo, rank));
        assert_eq!((levels[&319], levels[&329]), (0, 0));
        assert_eq!(s.world().selection().variant, variant);
        assert!(s.events().is_empty() && s.world().objects().is_empty());
        assert_eq!(s.world().ready_at(owner), None);
        assert!(s.input("A", true));
        assert_eq!(s.report().begin, r.begin);
    }
}

#[test]
fn trying_a_choice_still_requires_the_primary_resources_even_in_an_empty_room() {
    let media = crate::media();
    for (variant, owner, mp, cubes) in [(2, 86, 2758, 5), (3, 245, 2665, 10)] {
        for (mana, items, reason) in [
            (mp - 1, cubes, Some("mp")),
            (mp, cubes - 1, Some("cubes")),
            (mp, cubes, None),
        ] {
            let mut sc = scene(variant);
            sc.options["targets"] = json!([]);
            sc.options["mp"] = mana.into();
            sc.options["cubes"] = items.into();
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.replay();
            let r = s.report();
            let actor = s.world().actor();
            assert!(r.contacts.is_empty() && r.hits.is_empty());
            assert_eq!(s.world().ready_at(324), None);
            if let Some(reason) = reason {
                assert_eq!(r.refused, [(0., reason.into())]);
                assert!(r.begin.is_empty() && r.objects.is_empty() && r.costs.is_empty());
                assert_eq!(s.world().ready_at(owner), None);
                assert_eq!((actor.mp, actor.cubes), (mana, items));
            } else {
                assert!(r.refused.is_empty());
                assert_eq!(r.begin, [(0., owner)]);
                assert_eq!((actor.mp, actor.cubes), (0, 0));
                assert!(s.world().cooldown(owner) > 0.);
            }
        }
    }
}

fn writes(s: &Session, owner: u32) -> Vec<(&str, i64)> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                key,
                damage_input,
                net,
                ..
            } = &e.kind
            else {
                return None;
            };
            assert_eq!(e.skill, SkillKey::new(0, 1, owner));
            assert_eq!(*net, 0);
            // Percent inputs are truncated after subtracting 100.
            Some((
                key.as_str(),
                damage_input.expect("awakening attack").attack + 100,
            ))
        })
        .collect()
}

#[test]
fn every_chosen_attack_scales_once_without_changing_hits_or_timing() {
    let media = crate::media();
    for (choice, owner, route) in [(2, 86, 0), (3, 245, 1)] {
        // Match the demo's primary and its inputs with both passives off.
        let mut sc = scene(choice);
        sc.key = SkillKey::new(0, 1, owner);
        sc.options["variant"] = route.into();
        sc.options["passives"] = json!({"112":0, "324":0});
        let mut off = Session::new(media.clone(), sc).unwrap();
        off.replay();
        let baseline = off.report();
        let base = writes(&off, owner);
        for key in ["attack1", "attack2", "attack3"] {
            assert!(base.iter().any(|&(k, _)| k == key), "{owner} {key}");
        }
        // 324's own rows progress through 11 up to 50. A zero-rank
        // character trying either choice uses the first row.
        for (rank, factor) in [
            (0, 1.05),
            (1, 1.05),
            (2, 1.08),
            (10, 1.32),
            (11, 1.35),
            (12, 1.38),
            (50, 2.52),
        ] {
            let mut sc = scene(choice);
            sc.options["level"] = rank.into();
            let mut on = Session::new(media.clone(), sc).unwrap();
            on.replay();
            assert_eq!(on.world().actor().passives[&324], rank.max(1));
            let result = on.report();
            assert_eq!(result.hits, baseline.hits);
            assert_eq!(result.contacts, baseline.contacts);
            assert_eq!(result.objects, baseline.objects);
            assert_eq!(result.removals, baseline.removals);
            assert_eq!(result.releases, baseline.releases);
            let scaled = writes(&on, owner);
            assert_eq!(scaled.len(), base.len());
            for (&(key, original), (k, actual)) in base.iter().zip(scaled) {
                assert_eq!(k, key);
                let error = actual as f64 - original as f64 * factor;
                // One truncation per input, plus f32 rounding.
                assert!(
                    error.abs() < factor + 0.1,
                    "{owner} {key} rank {rank}: {original} -> {actual}"
                );
            }
        }
    }
}

// Keep 324 selected while checking other owners. Pressing a different
// shortcut would replace the selection before the coefficient is read.
fn coefficient(s: &Session, id: u32, variant: u32, key: &str) -> i64 {
    let req = linked(s.world(), id, Some(variant)).unwrap();
    REGISTRY
        .damage_input(s.world(), req, key, 0.)
        .unwrap()
        .attack
}

#[test]
fn unlearned_and_pre_neo_differ_by_the_recorded_112_modifier() {
    let media = crate::media();
    let preset = Session::new(media.clone(), scene(0)).unwrap();
    let before = Session::new(media, scene(1)).unwrap();
    let mut ranks = preset.world().actor().passives.clone();
    assert_eq!(ranks[&324], 0);
    assert_eq!(ranks.insert(112, 0), Some(7));
    assert_eq!(ranks, before.world().actor().passives);

    // 7142, 245 followed by 114. The 15 piercing sword computations
    // repeat one key. The five Neo keys belong to 114, even with swords
    // in the room. These are truncated damage_compute values, not HP.
    for (owner, key, recorded) in [
        (245, "attack1", 19_857),
        (114, "attack1", 583_257),
        (114, "attack2", 762_751),
        (114, "attack3", 104_605),
        (114, "attack4", 143_495),
        (114, "attack5", 1_794_845),
    ] {
        let current = coefficient(&preset, owner, 0, key);
        assert_eq!(current, recorded, "{owner} {key}");
        let neutral = coefficient(&before, owner, 0, key);
        assert!(((current + 100) as f64 - (neutral + 100) as f64 * 1.32).abs() < 2.);
    }
}

#[test]
fn choice_cannot_buff_the_other_awakening_or_either_neo_link() {
    let media = crate::media();
    let off = Session::new(media.clone(), scene(1)).unwrap();
    for (choice, other) in [(2, 245), (3, 86)] {
        let on = Session::new(media.clone(), scene(choice)).unwrap();
        for (id, variant, count) in [(other, 0, 3), (114, 0, 5), (114, 1, 5)] {
            for n in 1..=count {
                let key = format!("attack{n}");
                assert_eq!(
                    coefficient(&on, id, variant, &key),
                    coefficient(&off, id, variant, &key),
                    "choice {choice} vs {id} {key}"
                );
            }
        }
    }
}
