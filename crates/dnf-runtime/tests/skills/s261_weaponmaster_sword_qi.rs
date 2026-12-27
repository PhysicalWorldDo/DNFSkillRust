//! Sword Qi Master (0:1:261). The 7142 lightsabre preset emits +100 at
//! rank 5 into 174 for Upper Slash and Secret Sword Art. Other ranks,
//! disabling the passive and moving the bag are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const QI: SkillKey = SkillKey::new(0, 1, 261);
const SLASH: SkillKey = SkillKey::new(0, 1, 67);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);
const DRAW: SkillKey = SkillKey::new(0, 1, 9);
const BAG_HP: i64 = 4_675_375_616;

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn demo(variant: u32) -> Scenario {
    let mut s = Scenario::new(QI, variant).unwrap();
    s.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":BAG_HP}]);
    s
}

fn release_and_finish(s: &mut Session, key: &str) {
    s.advance(39.);
    s.input(key, false);
    s.advance(546.);
}

fn attacks(s: &Session) -> Vec<(u32, i64)> {
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write { damage_input, .. } => {
                Some((e.skill.id, damage_input.expect("attack coefficient").attack))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn toggling_qi_keeps_both_hits_of_one_slash_and_its_other_passives() {
    // 174 ends at 4075.2561. Group 4 uses 0.278499991 of this value
    // before the -100 offset. Both native resolutions carry raw_6=1034.
    for (variant, rank, attack) in [(0, 5, 1034), (1, 0, 931)] {
        let mut scene = demo(variant);
        scene.options["mp"] = 12.into();
        let mut s = start(scene);
        assert!(!s.press_skill(QI, variant));
        assert!(s.events().is_empty());
        s.replay();
        let ranks = &s.world().actor().passives;
        assert_eq!([91, 112, 261, 38].map(|k| ranks[&k]), [23, 7, rank, 10]);
        let r = s.report();
        assert_eq!(r.begin, [(0., 67)]);
        assert_eq!(r.costs, [(0., 6, 0, Some(0.))]);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 20029);
        assert_eq!(attacks(&s), [(67, attack); 2]);
        assert!(
            r.hits
                .iter()
                .all(|h| h.1 == "1" && h.2 == "attack1" && h.3 == 0)
        );
        assert_eq!(s.world().targets()[0].hp, BAG_HP);
        assert!(r.buffs.is_empty() && r.refused.is_empty() && r.missing.is_empty());
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert_eq!(s.world().cooldown(261), 0.);

        s.drain_events();
        assert!(s.input("A", true));
        release_and_finish(&mut s, "A");
        assert_eq!(attacks(&s), [(67, attack); 2]);
        assert_eq!(s.world().actor().mp, 0);
        s.drain_events();
        assert!(!s.input("A", true));
        let denied = s.report();
        assert_eq!(denied.refused[0].1, "mp");
        assert!(denied.objects.is_empty() && denied.hits.is_empty() && denied.costs.is_empty());
        s.reset();
        assert_eq!(s.world().actor().passives[&261], rank);
        assert!(s.press_skill(SLASH, 0));
        release_and_finish(&mut s, "A");
        assert_eq!(attacks(&s), [(67, attack); 2]);
        let manual = s.report();
        assert_eq!(manual.contacts, r.contacts);
        assert_eq!(manual.motions, r.motions);
        assert_eq!(manual.effects, r.effects);
        assert_eq!(manual.releases, r.releases);
        assert_eq!(manual.voices, r.voices);
    }
}

#[test]
fn basic_and_upper_slash_use_the_rank_once_before_the_attack_offset() {
    // X uses the attack table's +81%. Upper Slash reads 174 without
    // that bonus. Its observed rank-5 damage_apply is 1785.24902.
    for (variant, level, basic, upper) in [
        (0, 5, 7276, 1785),
        (0, 1, 6739, 1648),
        (0, 15, 8617, 2128),
        (0, 0, 6605, 1613),
        (1, 5, 6605, 1613),
    ] {
        let mut scene = demo(variant);
        scene.options["level"] = level.into();
        let mut s = start(scene);
        assert!(s.input("X", true));
        release_and_finish(&mut s, "X");
        assert_eq!(attacks(&s), [(174, basic)]);
        assert!(s.press_skill(UPPER, 0));
        release_and_finish(&mut s, "A");
        assert_eq!(attacks(&s), [(174, basic), (46, upper)]);
        assert_eq!(s.world().targets()[0].hp, BAG_HP);
    }
}

#[test]
fn dash_and_jump_use_qi_once_in_the_nested_basic_coefficient() {
    // basic-run-b and basic-air-b: 261 modifies 174, then 482 applies
    // 344.7 or 734.7. Only the rank-5 inputs were observed in 7142.
    let dash = vec![
        Input::new(0., "right", true),
        Input::new(46.013, "right", false),
        Input::new(95.565, "right", true),
        Input::new(162.113, "X", true),
        Input::new(207.508, "X", false),
        Input::new(307.461, "right", false),
    ];
    let jump = vec![
        Input::new(0., "jump", true),
        Input::new(53.521, "jump", false),
        Input::new(157.088, "X", true),
        Input::new(202.227, "X", false),
    ];
    for (inputs, owner, on, off) in [(dash, 174, 1304, 1177), (jump, 17, 2894, 2621)] {
        for (variant, attack) in [(0, on), (1, off)] {
            let mut scene = demo(variant);
            scene.inputs = inputs.clone();
            let mut s = start(scene);
            s.play_to(1600.);
            assert_eq!(s.world().actor().passives[&174], 1);
            assert_eq!(attacks(&s), [(owner, attack)]);
            let r = s.report();
            assert_eq!(r.contacts.len(), 1);
            assert!(r.costs.is_empty() && r.missing.is_empty() && r.refused.is_empty());
        }
    }
}

#[test]
fn draw_vp1_and_its_shockwave_each_use_qi_on_their_own_coefficient() {
    // Native group 9 (Draw) and group 0 (Deft Grip) resolve independently.
    // Switching off 261 in practice removes 1.10 before subtracting 100.
    for (variant, draw, wave) in [(0, 349_715, 12_305), (1, 317_913, 11_177)] {
        for (dir, empty) in [(1, false), (-1, false), (1, true)] {
            let mut scene = demo(variant);
            scene.options["dir"] = dir.into();
            if empty {
                scene.options["targets"] = json!([]);
            }
            let mut s = start(scene);
            assert!(s.press_skill(DRAW, 1));
            release_and_finish(&mut s, "A");
            s.advance(975.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 9)]);
            assert!(r.missing.is_empty() && r.refused.is_empty());
            if empty {
                assert!(r.hits.is_empty() && r.objects.iter().all(|o| o.1 != 25952));
            } else {
                assert_eq!(s.world().targets()[0].pose.x, 713.);
                assert_eq!(r.objects.iter().filter(|o| o.1 == 25952).count(), 1);
                if dir == 1 {
                    assert_eq!(attacks(&s), [(9, draw), (246, wave)]);
                } else {
                    assert_eq!(attacks(&s), [(9, draw)]);
                }
            }
        }
    }
}

#[test]
fn qi_changes_net_damage_on_an_unlocked_practice_bag() {
    let mut damage = [0; 2];
    for variant in [0, 1] {
        let mut scene = demo(variant);
        scene.options["targets"][0]["mode"] = "bag".into();
        scene.options["passives"] = json!({"4":0});
        scene.options["stats"] = json!({"variation":0,"targetFactor":1,"finalFactor":0});
        let mut s = start(scene);
        s.play_to(585.);
        let r = s.report();
        assert_eq!(r.hits.len(), 2);
        assert!(r.states.is_empty());
        assert_eq!(r.hits[0].3, r.hits[1].3);
        let net = BAG_HP - s.world().targets()[0].hp;
        assert_eq!(net, 2 * r.hits[0].3);
        damage[variant as usize] = net;
    }
    assert!(damage[0] > damage[1] && damage[1] > 0);
}

#[test]
fn qi_keeps_the_same_contact_boundary_and_cannot_add_a_whiff_follow_up() {
    // Practice bag spans x-53 to x+54. Include touching edges, the next
    // integer outside each edge, and a room with no target at all.
    for (key, inside, count) in [("X", 194, 1), ("A", 191, 2)] {
        for (dir, distance) in [(1, inside), (-1, inside + 1)] {
            let x = 613 + dir * distance;
            for (target, expected) in [(Some(x), count), (Some(x + dir), 0), (None, 0)] {
                for variant in [0, 1] {
                    let mut scene = demo(variant);
                    scene.options["dir"] = dir.into();
                    if let Some(target) = target {
                        scene.options["targets"][0]["x"] = target.into();
                    } else {
                        scene.options["targets"] = json!([]);
                    }
                    let mut s = start(scene);
                    assert!(s.input(key, true));
                    release_and_finish(&mut s, key);
                    let r = s.report();
                    assert_eq!(r.contacts.len(), expected, "{key} v{variant} x={target:?}");
                    assert_eq!(r.hits.len(), expected);
                    assert_eq!(r.objects.len(), usize::from(expected == 2));
                    assert!(r.refused.is_empty() && r.missing.is_empty());
                    assert!(s.world().active().is_none() && s.world().objects().is_empty());
                }
            }
        }
    }
}
