//! 7142 Upper Slash read 186 during refresh even on a miss. Its two hit
//! samples differ at scalar_check but agree on locked HP. Neither reveals
//! the learned rank or the chance contributed by 186. Forced rolls and
//! alternate loadouts below are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const FOCUS: SkillKey = SkillKey::new(0, 1, 186);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);
const BASIC: SkillKey = SkillKey::new(0, 1, 174);
const HP: i64 = 4_675_375_616;

fn demo(variant: u32) -> Scenario {
    let mut scene = Scenario::new(FOCUS, variant).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":HP}]);
    scene
}

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn one_hit(s: &Session, owner: SkillKey) -> (bool, i64, i64) {
    let mut hits = s.events().iter().filter_map(|e| {
        let EventKind::Write {
            target,
            before,
            after,
            net,
            critical,
            damage_input,
            ..
        } = &e.kind
        else {
            return None;
        };
        assert_eq!(e.skill, owner);
        assert_eq!(target, "1");
        assert_eq!((*before, *after), (HP, HP - *net));
        assert_eq!(s.world().targets()[0].hp, *after);
        Some((*critical, damage_input.unwrap().attack, *net))
    });
    let first = hits.next().expect("missing settlement");
    assert!(hits.next().is_none());
    first
}

#[test]
fn toggle_changes_only_the_selected_rank_and_preserves_the_upper_slash_demo() {
    for (variant, level, effective) in [(0, 0, 0), (0, 1, 1), (0, 10, 10), (0, 20, 20), (1, 10, 0)]
    {
        let mut scene = demo(variant);
        scene.options["level"] = level.into();
        let mut s = start(scene);
        assert!(!s.press_skill(FOCUS, variant));
        assert!(s.events().is_empty());
        s.replay();
        let ranks = &s.world().actor().passives;
        assert_eq!(ranks[&186], effective);
        assert_eq!(
            [174, 91, 112, 261, 38].map(|id| ranks[&id]),
            [1, 23, 7, 5, 10]
        );
        let r = s.report();
        assert_eq!(r.begin, [(0., 46)]);
        assert_eq!(r.contacts.len(), 1);
        assert_eq!(r.hits[0].2, "attack1");
        assert_eq!(one_hit(&s, UPPER).1, 1785);
        assert_eq!(r.hits[0].3, 0);
        assert!(r.refused.is_empty() && r.missing.is_empty());
        s.reset();
        assert_eq!(s.world().actor().passives[&186], effective);
        assert!(s.events().is_empty() && s.world().active().is_none());
    }
}

#[test]
fn forced_rolls_survive_the_toggle_and_lock_only_suppresses_net_damage() {
    for variant in [0, 1] {
        for (key, owner) in [("A", UPPER), ("X", BASIC)] {
            let mut damage = [0; 2];
            let mut coefficient = None;
            for (i, net) in damage.iter_mut().enumerate() {
                for mode in ["lock", "bag"] {
                    let mut scene = demo(variant);
                    scene.options["criticalChance"] = i.into();
                    scene.options["targets"][0]["mode"] = mode.into();
                    scene.options["stats"] =
                        json!({"variation":0,"targetFactor":1,"finalFactor":1});
                    let mut s = start(scene);
                    assert!(s.input(key, true));
                    s.advance(39.);
                    s.input(key, false);
                    s.advance(546.);
                    let (critical, attack, amount) = one_hit(&s, owner);
                    assert_eq!(critical, i == 1);
                    assert_eq!(*coefficient.get_or_insert(attack), attack);
                    if mode == "lock" {
                        assert_eq!(amount, 0);
                    } else {
                        *net = amount;
                    }
                }
            }
            assert!(damage[0] > 0 && damage[1] > damage[0]);
        }
    }
}

#[test]
fn seeded_rolls_on_both_sides_of_the_practice_threshold_repeat_after_reset() {
    // First hit-domain check is 0.07910 for seed 12 and 0.16981 for seed 13.
    for (seed, chance, expected) in [(12, 0.07, false), (12, 0.08, true), (13, 0.08, false)] {
        for weapon in ["light", "katana"] {
            let mut scene = demo(0);
            scene.options["seed"] = seed.into();
            scene.options["criticalChance"] = chance.into();
            scene.options["weapon"] = weapon.into();
            let mut s = start(scene);
            for _ in 0..2 {
                s.play_to(585.);
                assert_eq!(s.world().actor().weapon, weapon);
                assert_eq!(s.world().actor().passives[&186], 10);
                assert_eq!(one_hit(&s, UPPER), (expected, 1785, 0));
                s.reset();
            }
        }
    }
}

#[test]
fn linked_attacks_keep_their_own_attack_tables_when_the_passive_is_toggled() {
    // Check the actual installed ATK tag. This doesn't resolve class conversion
    // or establish which critical stat the client consumed.
    for variant in [0, 1] {
        for (owner, slot, tag) in [
            (BASIC, "attackInfo1", "physic"),
            (UPPER, "10", "physic"),
            (SkillKey::new(0, 1, 5), "0", "magic"),
            (SkillKey::new(0, 1, 77), "52", "magic"),
        ] {
            let mut s = start(demo(variant));
            let button = if owner == BASIC { "X" } else { "A" };
            assert!(if owner == BASIC {
                s.input(button, true)
            } else {
                s.press_skill(owner, 0)
            });
            s.advance(39.);
            s.input(button, false);
            s.advance(741.);
            let path = s
                .events()
                .iter()
                .find_map(|e| match &e.kind {
                    EventKind::Install {
                        slot: actual, path, ..
                    } if e.skill == owner && actual == slot => Some(path),
                    _ => None,
                })
                .expect("missing owner attack table");
            let atk = s.media().scripts.attack(path).unwrap();
            let mut fields = atk.properties.iter().take_while(|e| e.tag != "pvp");
            assert!(fields.any(|e| e.tag == "attack type"));
            assert_eq!(fields.next().unwrap().tag, tag);
            assert_eq!(
                s.world().actor().passives[&186],
                if variant == 0 { 10 } else { 0 }
            );
            assert_eq!(one_hit(&s, owner).2, 0);
        }
    }
}

#[test]
fn empty_room_and_turning_away_cannot_produce_a_critical_write() {
    for variant in [0, 1] {
        for empty in [false, true] {
            let mut scene = demo(variant);
            scene.options["criticalChance"] = 1.into();
            if empty {
                scene.options["targets"] = json!([]);
            } else {
                scene.options["dir"] = (-1).into();
            }
            let mut s = start(scene);
            s.play_to(585.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 46)]);
            assert!(r.contacts.is_empty() && r.hits.is_empty());
            if !empty {
                assert_eq!(s.world().targets()[0].pose.x, 713.);
                assert_eq!(s.world().targets()[0].hp, HP);
            }
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
        }
    }
}
