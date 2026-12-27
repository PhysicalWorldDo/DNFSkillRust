//! 7142 Weapon Master, lightsabre. The bag is locked, so check the input
//! to settlement separately from the net HP change. Rank changes, disabling
//! the passive and changing equipment are Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const BASIC: SkillKey = SkillKey::new(0, 1, 174);

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn training(variant: u32) -> Scenario {
    let mut scene = Scenario::new(BASIC, variant).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    scene
}

fn dash([up, run, attack, release, stop]: [f64; 5]) -> Vec<Input> {
    vec![
        Input::new(0., "right", true),
        Input::new(up, "right", false),
        Input::new(run, "right", true),
        Input::new(attack, "X", true),
        Input::new(release, "X", false),
        Input::new(stop, "right", false),
    ]
}

fn jump([up, attack, release]: [f64; 3]) -> Vec<Input> {
    vec![
        Input::new(0., "jump", true),
        Input::new(up, "jump", false),
        Input::new(attack, "X", true),
        Input::new(release, "X", false),
    ]
}

fn writes(s: &Session) -> Vec<(u32, &str, i64)> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                key, damage_input, ..
            } = &e.kind
            else {
                return None;
            };
            let input = damage_input.expect("expected a resolved damage input");
            Some((e.skill.id, key.as_str(), input.attack))
        })
        .collect()
}

fn one_contact(s: &Session, native_ms: f64) {
    let r = s.report();
    assert_eq!(r.contacts.len(), 1);
    let [(at, target, _, net)] = r.hits.as_slice() else {
        panic!("expected one settlement: {:?}", r.hits);
    };
    assert!((*at - native_ms).abs() <= 19.5);
    assert_eq!((target.as_str(), *net), ("1", 0));
    assert_eq!(s.world().targets()[0].hp, 4_675_375_616);
    assert!(r.refused.is_empty() && r.missing.is_empty() && r.costs.is_empty());
    assert!(s.world().active().is_none() && s.world().objects().is_empty());
}

#[test]
fn dash_uses_grow_type_one_before_the_single_basic_write() {
    // 482 index 3, coefficient 344.7. Both scalar lanes read 1304.
    for (edges, hit) in [
        ([46.303, 97.072, 161.086, 205.217, 305.312], 272.553),
        ([46.013, 95.565, 162.113, 207.508, 307.461], 275.530),
    ] {
        let mut scene = training(0);
        scene.inputs = dash(edges);
        let mut s = start(scene);
        s.play_to(1600.);
        one_contact(&s, hit);
        assert!(s.report().motions[0].1.ends_with("/dashattack.ani"));
        assert_eq!(writes(&s), [(174, "dash_attack", 1304)]);
    }
}

#[test]
fn first_jump_uses_grow_type_one_without_an_extra_ring_write() {
    // 482 index 4, coefficient 734.7. The first swing belongs to the
    // Rust air action (17). The native HP request carries key_raw 174.
    for (edges, hit) in [
        ([51.111, 160.708, 201.019], 261.305),
        ([53.521, 157.088, 202.227], 254.772),
    ] {
        let mut scene = training(0);
        scene.inputs = jump(edges);
        let mut s = start(scene);
        s.play_to(1600.);
        one_contact(&s, hit);
        let r = s.report();
        assert_eq!(r.objects, [(r.hits[0].0, 20059)]);
        assert_eq!(r.removals.len(), 1);
        assert_eq!(writes(&s), [(17, "jump_attack", 2894)]);
    }
}

#[test]
fn training_rank_and_disabled_control_change_one_factor_only() {
    for (variant, level, rank, run, air, upper, standing) in [
        (0, 1, 1, 1304, 2894, 1785, 7276),
        (0, 2, 2, 1386, 3067, 1894, 7704),
        (1, 2, 0, 836, 1896, 1156, 4817),
    ] {
        let mut preset = training(variant);
        preset.options["level"] = level.into();
        for (inputs, owner, key, attack) in [
            (
                dash([46.303, 97.072, 161.086, 205.217, 305.312]),
                174,
                "dash_attack",
                run,
            ),
            (jump([51.111, 160.708, 201.019]), 17, "jump_attack", air),
            (preset.inputs.clone(), 46, "attack1", upper),
            (
                vec![Input::new(0., "X", true), Input::new(45., "X", false)],
                174,
                "attack",
                standing,
            ),
        ] {
            let mut scene = preset.clone();
            scene.inputs = inputs;
            let mut s = start(scene);
            assert!(!s.press_skill(BASIC, variant));
            s.play_to(1600.);
            assert_eq!(s.world().actor().passives[&174], rank);
            assert_eq!(writes(&s), [(owner, key, attack)]);
            assert!(s.report().refused.is_empty());
            s.reset();
            assert!(s.events().is_empty() && s.world().objects().is_empty());
            assert_eq!(s.world().actor().passives[&174], rank);
            s.play_to(1600.);
            assert_eq!(writes(&s), [(owner, key, attack)]);
        }
    }
}

#[test]
fn later_air_slashes_and_the_next_standing_swing_keep_their_own_coefficients() {
    // The 7142 delayed triple jump recorded three writes. Only action 7
    // takes its value from 482. Both later swings use skill 17's 620.
    let mut scene = training(0);
    scene.inputs = jump([52.114, 157.837, 202.292]);
    for (press, release) in [(483.565, 526.992), (807.303, 851.846)] {
        scene.inputs.push(Input::new(press, "X", true));
        scene.inputs.push(Input::new(release, "X", false));
    }
    let mut s = start(scene);
    s.play_to(1600.);
    assert_eq!(
        writes(&s),
        [
            (17, "jump_attack", 2894),
            (17, "attack1", 2426),
            (17, "attack1", 2426),
        ]
    );
    assert_eq!(s.report().objects.len(), 1);
    assert_eq!(s.report().costs.len(), 1);
    assert_eq!(s.world().actor().pose.z, 0.);
    s.drain_events();
    assert!(s.input("X", true));
    s.advance(39.);
    s.input("X", false);
    s.advance(546.);
    assert_eq!(writes(&s), [(174, "attack", 7276)]);
}

#[test]
fn different_weapons_and_branches_keep_the_table_bonus() {
    for (branch, weapon) in [(1, "katana"), (3, "light")] {
        for (inputs, key, bonus) in [
            (
                dash([46.303, 97.072, 161.086, 205.217, 305.312]),
                "attack",
                124,
            ),
            (jump([51.111, 160.708, 201.019]), "jump_attack", 117),
        ] {
            let mut scene = training(0);
            scene.key = SkillKey::new(0, branch, 174);
            scene.options["weapon"] = weapon.into();
            // Branch 3 also preloads Frenzy (+20%) and Derange (+52%).
            // Disable those alongside the passives to isolate the ATK bonus.
            scene.options["prepared"] = false.into();
            scene.options["passives"] = json!({
                "91":0, "112":0, "261":0, "38":0, "319":0, "329":0,
                "19":0, "233":0, "340":0, "321":0, "331":0
            });
            scene.inputs = inputs;
            let mut s = start(scene);
            assert!(!s.world().has("frenzy") && !s.world().has("derange"));
            s.play_to(1600.);
            let owner = if key == "attack" { 174 } else { 17 };
            assert_eq!(
                writes(&s),
                [(owner, key, 15 * (100 + bonus) - 100)],
                "{branch} {weapon}"
            );
        }
    }
}

#[test]
fn training_never_creates_a_hit_on_its_own() {
    for variant in [0, 1] {
        let preset = training(variant);
        for inputs in [
            dash([46.303, 97.072, 161.086, 205.217, 305.312]),
            jump([51.111, 160.708, 201.019]),
            preset.inputs.clone(),
        ] {
            let mut scene = preset.clone();
            scene.options["targets"] = json!([]);
            scene.inputs = inputs;
            let mut s = start(scene);
            s.play_to(1600.);
            let r = s.report();
            assert!(!r.begin.is_empty() && r.refused.is_empty() && r.missing.is_empty());
            assert!(r.hits.is_empty() && r.contacts.is_empty() && r.objects.is_empty());
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn unrelated_skills_do_not_inherit_the_training_factor() {
    for id in [5, 20] {
        let mut results = Vec::new();
        for variant in [0, 1] {
            let mut s = start(training(variant));
            assert!(s.press_skill(SkillKey::new(0, 1, id), 0));
            s.advance(39.);
            s.input("A", false);
            s.advance(1000.);
            assert_eq!(s.report().hits.len(), 1);
            for e in s.events() {
                if let EventKind::Write { damage_input, .. } = &e.kind {
                    assert_eq!(e.skill.id, id);
                    let input = damage_input.unwrap();
                    assert!(input.attack > 0 || input.power.is_some_and(|power| power > 0.));
                    results.push((input.attack, input.power));
                }
            }
        }
        assert_eq!(results[0], results[1]);
    }
}
