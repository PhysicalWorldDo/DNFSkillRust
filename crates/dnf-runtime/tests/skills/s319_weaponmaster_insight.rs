//! In 7142 Triple Slash reads 91/112/261/38. The preset never emitted a
//! Subitism modifier. Removing 112 or learning 319 is a local exercise.
use dnf_catalog::{SkillKey, SkillKind, six_profession_catalog};
use dnf_runtime::{Scenario, Session};
use dnf_sim::{damage::DamageInput, world::EventKind};
use serde_json::json;

const INSIGHT: SkillKey = SkillKey::new(0, 1, 319);
const TRIPLE: SkillKey = SkillKey::new(0, 1, 8);
const BASIC: SkillKey = SkillKey::new(0, 1, 174);

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn exercise(variant: u32) -> Scenario {
    let mut scene = Scenario::new(INSIGHT, variant).unwrap();
    scene.options["targets"] =
        json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4_675_375_616_i64}]);
    scene
}

fn single_write(s: &Session, owner: SkillKey, name: &str) -> DamageInput {
    let mut writes = s.events().iter().filter_map(|event| {
        let EventKind::Write {
            key, damage_input, ..
        } = &event.kind
        else {
            return None;
        };
        assert_eq!((event.skill, key.as_str()), (owner, name));
        Some(damage_input.expect("missing attack input"))
    });
    let input = writes.next().expect("missing settlement");
    assert!(writes.next().is_none());
    input
}

#[test]
fn subitism_has_no_cast_even_though_an_awakening_uses_motion_slot_319() {
    let row = six_profession_catalog().find(INSIGHT).unwrap();
    assert_eq!(row.kind, SkillKind::Passive);
    assert_eq!(
        (row.required, row.level, row.maximum, row.action),
        (95, 0, 50, None)
    );
    assert_eq!(row.controls().tags, ["实机未学", "三觉前", "局部试学"]);
    assert_eq!(row.controls().selected, 0);
    assert!(Scenario::new(INSIGHT, 3).is_err());
    let mut s = start(exercise(0));
    let awakening = SkillKey::new(0, 1, 114);
    assert!(s.media().resolve(INSIGHT, "319").is_none());
    assert!(
        s.media()
            .resolve(awakening, "319")
            .unwrap()
            .id
            .ends_with("/newcertainexterminationbody_body.ani")
    );
    for v in 0..3 {
        assert_eq!(row.controls().demonstration(v), Some(TRIPLE.id));
        assert!(!s.press_skill(INSIGHT, v));
    }
    assert!(s.events().is_empty() && s.world().active().is_none());
    assert_eq!(s.world().cooldown(319), 0.);
}

#[test]
fn each_demo_keeps_the_opening_cut_and_fixed_target() {
    // The rear edge reaches the same world-space bag even when facing left.
    // Only the preset's 27633 was read back as raw_6 in the native hit.
    for (v, neo, rank, attack) in [(0, 7, 0, 27633), (1, 0, 0, 20910), (2, 0, 1, 21960)] {
        for (dir, empty) in [(1, false), (-1, false), (1, true)] {
            let mut scene = exercise(v);
            scene.options["dir"] = dir.into();
            if empty {
                scene.options["targets"] = json!([]);
            }
            let mut s = start(scene);
            s.play_to(78.);
            let a = s.world().actor();
            assert_eq!(
                [112, 319, 324, 329].map(|i| a.passives[&i]),
                [neo, rank, 0, 0]
            );
            let req = s.world().active().unwrap().request();
            assert_eq!(
                (req.key, req.variant, req.level, req.linked),
                (TRIPLE, 0, 52, true)
            );
            s.play_to(780.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 8)]);
            assert_eq!(r.motions.len(), 1);
            assert!(r.motions[0].1.ends_with("/tripleslash1.ani"));
            assert_eq!(r.motions[0].2, 1.629);
            assert_eq!(r.costs, [(0., 91, 0, Some(5400.))]);
            assert_eq!(
                r.end,
                [(if empty { 355.875 } else { 419.25 }, 8, "complete".into())]
            );
            assert!(r.objects.is_empty() && r.refused.is_empty() && r.missing.is_empty());
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
            if empty {
                assert!(r.contacts.is_empty() && r.hits.is_empty());
            } else {
                assert_eq!(s.world().targets()[0].pose.x, 713.);
                assert_eq!(r.contacts, [(43.875, "1".into())]);
                assert_eq!(r.hits, [(43.875, "1".into(), "attack1".into(), 0)]);
                assert_eq!(single_write(&s, TRIPLE, "attack1").attack, attack);
            }
        }
    }
}

#[test]
fn trial_rank_scales_both_manual_inputs_before_settlement() {
    // Use the measured group 2 weight and the independent 81% attack1.atk
    // bonus on X. Rank two separates 319 (+65) from 329 (+55).
    for (v, level, rank, factor) in [
        (0, 2, 0, 1.32),
        (1, 2, 0, 1.0),
        (2, 0, 1, 1.05),
        (2, 1, 1, 1.05),
        (2, 2, 2, 1.065),
        (2, 50, 50, 1.785),
    ] {
        let mut scene = exercise(v);
        scene.options["level"] = level.into();
        // A nonlocked bag without the trial floor exposes the actual write.
        scene.options["targets"][0]["mode"] = "bag".into();
        scene.options["stats"] = json!({"targetFactor":1,"finalFactor":0,"variation":0});
        let mut s = start(scene);
        for (owner, key, base) in [
            (TRIPLE, "attack1", 10208.0752),
            (BASIC, "attack", 1500. * 1.81),
        ] {
            s.reset();
            assert_eq!(s.world().actor().passives[&319], rank);
            let button = if owner == TRIPLE {
                assert!(s.press_skill(TRIPLE, 0));
                "A"
            } else {
                assert!(s.input("X", true));
                "X"
            };
            s.advance(39.);
            s.input(button, false);
            s.advance(741.);
            let input = single_write(&s, owner, key);
            let expected = (base * 1.485 * 1.10 * 1.26 * factor - 100.) as i64;
            assert_eq!(input.attack, expected);
            assert!(input.power.is_none());
            let target = &s.world().targets()[0];
            assert!(target.hp < target.start_hp);
            assert_eq!(
                target.start_hp - target.hp,
                s.world().actor().stats.resolve(input, 0, false)
            );
        }
    }
}

#[test]
fn neo_gate_and_excluded_attacks_ignore_even_maximum_subitism() {
    // Hold the owner and 112 fixed. Change only 319. Bloodlust settles
    // through the grab-failure object, so compare its independent power too.
    for (id, neo, key) in [(8, 7, "attack1"), (5, 0, "attack"), (31, 0, "boom1fail")] {
        let owner = SkillKey::new(0, 1, id);
        let mut results = vec![];
        for rank in [0, 50] {
            let mut scene = Scenario::new(owner, 0).unwrap();
            scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
            scene.options["passives"] = json!({"112":neo,"319":rank});
            let mut s = start(scene);
            assert_eq!(s.world().actor().passives[&319], rank);
            s.play_to(1560.);
            let d = single_write(&s, owner, key);
            assert!(d.attack > 0 || d.power.is_some_and(|p| p > 0.));
            results.push((d.attack, d.power));
        }
        assert_eq!(results[0], results[1], "{owner}");
        if owner == TRIPLE {
            assert_eq!(results[0], (27633, None));
        }
    }
}

#[test]
fn trial_level_survives_reset_without_waiving_the_carriers_cost() {
    let mut scene = exercise(2);
    scene.options["mp"] = 91.into();
    let mut s = start(scene);
    s.play_to(780.);
    assert_eq!(s.world().actor().mp, 0);
    assert_eq!(s.world().cooldown(319), 0.);
    for (delay, reason) in [(0., "cooldown"), (5500., "mp")] {
        s.advance(delay);
        assert!(!s.input("A", true));
        s.input("A", false);
        assert_eq!(s.report().refused.last().unwrap().1, reason);
        assert_eq!(s.report().costs.len(), 1);
        assert_eq!(single_write(&s, TRIPLE, "attack1").attack, 21960);
    }
    s.reset();
    assert!(s.events().is_empty());
    assert_eq!(s.world().actor().mp, 91);
    assert_eq!(s.world().cooldown(8), 0.);
    s.replay();
    assert_eq!(single_write(&s, TRIPLE, "attack1").attack, 21960);
    assert_eq!(s.world().actor().passives[&319], 1);
}
