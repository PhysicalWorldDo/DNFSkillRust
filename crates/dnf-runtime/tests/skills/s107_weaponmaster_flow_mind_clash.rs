//! Flowing Stance - Clash. The 7142 captures are direct light-sword requests.
//! Weapon swaps, button holds, stance links and assisted inputs are Rust controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const CLASH: SkillKey = SkillKey::new(0, 1, 107);

fn scene(variant: u32) -> Scenario {
    let mut sc = Scenario::new(CLASH, variant).unwrap();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn attack_inputs(s: &Session) -> Vec<i64> {
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                key, damage_input, ..
            } if e.skill == CLASH && key == "attack1" => {
                Some(damage_input.expect("missing Clash coefficient").attack)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn light_sword_matches_the_four_main_scalar_inputs_on_a_locked_target() {
    for variant in [0, 1] {
        let mut s = start(scene(variant));
        s.play_to(1100.);
        let r = s.report();
        assert_eq!(r.hits.len(), 4);
        assert!(
            r.hits
                .iter()
                .all(|h| h.1 == "1" && h.2 == "attack1" && h.3 == 0)
        );
        // Attack 71, group 7. Both independent 7142 casts have raw_6=56954
        // four times. The locked target reads back its entire HP after each hit.
        assert_eq!(attack_inputs(&s), [56954; 4]);
        assert_eq!(s.world().targets()[0].hp, 4_675_375_616);
    }
}

#[test]
fn clash_scale_survives_disabling_112_and_stacks_once_with_flowing_stance_force() {
    for (rank, ordinary, boosted) in [(0, 43123, 60412), (1, 51767, 72514), (7, 56954, 79776)] {
        let mut sc = scene(0);
        sc.options["passives"]["112"] = rank.into();
        let mut s = start(sc);
        s.play_to(1100.);
        assert_eq!(attack_inputs(&s), [ordinary; 4]);
        // Select Force, enter the stance, cast Force and link to Clash.
        // The selected skill is still 110 when Clash resolves its damage.
        s.reset();
        assert!(s.select(SkillKey::new(0, 1, 110), 0));
        assert!(s.input("linked", true));
        s.input("linked", false);
        s.advance(78.);
        assert!(s.input("A", true));
        s.input("A", false);
        s.advance(390.);
        assert!(s.world().has("force"));
        assert!(s.input("linked", true));
        s.input("linked", false);
        s.advance(1100.);
        assert_eq!(
            s.report().begin.iter().map(|b| b.1).collect::<Vec<_>>(),
            [105, 110, 107]
        );
        assert_eq!(attack_inputs(&s), [boosted; 4]);
        assert!(s.report().refused.is_empty());
    }
}

#[test]
fn facing_away_or_removing_the_target_preserves_the_slide_without_hit_stop() {
    for variant in [0, 1] {
        for (dir, empty, end, x) in [
            (1, false, 663., 677.),
            (-1, false, 604.5, 549.),
            (1, true, 604.5, 677.),
        ] {
            let mut sc = scene(variant);
            sc.options["dir"] = dir.into();
            if empty {
                sc.options["targets"] = json!([]);
            }
            let mut s = start(sc);
            s.play_to(1100.);
            let r = s.report();
            let hits = dir == 1 && !empty;
            assert_eq!(r.end, [(end, 107, "complete".into())]);
            assert_eq!(&r.actor[..3], &[x, 255., 0.]);
            assert_eq!(r.motions.len(), 1);
            assert!(r.motions[0].1.ends_with("/flowmindone.ani"));
            assert_eq!(r.motions[0].2, 1.188);
            assert_eq!(r.contacts.len(), if hits { 4 } else { 0 });
            assert_eq!(r.hits.len(), r.contacts.len());
            assert!(r.voices.iter().any(|(_, v)| v == "FLOW_MIND_ONE"));
            assert!(r.refused.is_empty() && r.missing.is_empty() && r.objects.is_empty());
            assert!(s.world().active().is_none());
        }
    }
}

#[test]
fn a_shortcut_follow_up_and_the_assisted_slash_share_a_single_cast_cost() {
    for weapon in ["short", "heavy", "blunt", "katana", "light"] {
        for (variant, press, hold) in [
            (0, false, false),
            (0, true, false),
            (0, false, true),
            (1, false, false),
        ] {
            let mut sc = scene(variant);
            sc.options["weapon"] = weapon.into();
            // Isolate the weapon's direct attacks from 112's separate objects.
            sc.options["passives"]["112"] = 0.into();
            let mut s = start(sc);
            assert!(s.press_skill(CLASH, variant));
            s.advance(39.);
            if !hold {
                s.input("A", false);
            }
            s.advance(253.5);
            if press {
                assert!(s.press_skill(CLASH, variant));
                s.input("A", false);
            }
            s.advance(975.);
            s.input("A", false);
            let r = s.report();
            let slash = matches!(weapon, "short" | "heavy") && (variant == 1 || press || hold);
            assert_eq!(r.begin, [(0., 107)]);
            assert_eq!(r.motions.len(), 1 + usize::from(slash), "{weapon}");
            assert_eq!(
                r.hits.iter().filter(|h| h.2 == "attack2").count(),
                usize::from(slash)
            );
            if slash {
                assert!(r.motions[1].1.ends_with("/flowmindoneadd.ani"));
            }
            if matches!(weapon, "short" | "heavy" | "blunt") {
                assert_eq!(attack_inputs(&s), [68508; 2], "{weapon}");
            }
            assert_eq!(r.costs.len(), 1);
            assert!(r.objects.is_empty() && r.refused.is_empty() && r.missing.is_empty());
            assert!(s.world().active().is_none());
        }
    }
}

#[test]
fn stance_link_cannot_bypass_the_clash_cost_or_cooldown() {
    let mut sc = scene(0);
    sc.options["mp"] = 420.into();
    let mut s = start(sc);
    assert!(s.press_skill(SkillKey::new(0, 1, 105), 0));
    s.input("A", false);
    s.advance(156.);
    assert!(s.input("linked", true));
    s.input("linked", false);
    s.advance(975.);
    assert_eq!(attack_inputs(&s), [56954; 4]);
    assert_eq!(s.world().actor().mp, 200);
    assert!(!s.press_skill(CLASH, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
    assert_eq!(s.world().actor().mp, 200);
    s.advance(6500.);
    assert!(s.press_skill(CLASH, 0));
    s.input("A", false);
    s.advance(7410.);
    assert_eq!(s.world().actor().mp, 0);
    assert!(!s.press_skill(CLASH, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "mp");
    assert_eq!(s.report().costs.len(), 3);
    assert_eq!(s.world().cooldown(107), 0.);
    s.reset();
    assert_eq!(s.world().actor().mp, 420);
    assert!(s.press_skill(CLASH, 0));
}

#[test]
fn optional_slash_creates_only_its_weapon_objects_and_cleans_up_after_recovery() {
    for (weapon, object, initial) in [("short", 109061806, 1), ("heavy", 109061919, 0)] {
        for follow in [false, true] {
            let mut sc = scene(0);
            sc.options["weapon"] = weapon.into();
            let mut s = start(sc);
            s.play_to(292.5);
            assert_eq!(s.report().objects.len(), initial);
            if follow {
                assert!(s.press_skill(CLASH, 0));
                s.input("A", false);
            }
            s.play_to(1850.);
            let r = s.report();
            let count = initial + usize::from(follow);
            assert_eq!(r.objects.len(), count);
            assert_eq!(r.removals.len(), count);
            assert!(r.objects.iter().chain(&r.removals).all(|e| e.1 == object));
            assert_eq!(r.hits.iter().any(|h| h.2 == "attack2"), follow);
            assert!(s.world().objects().is_empty() && s.world().active().is_none());
            assert!(!s.press_skill(CLASH, 0));
            assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
            assert_eq!(s.report().costs.len(), 1);
        }
    }
}

#[test]
fn the_airborne_shortcut_rejects_bludgeons_without_spending_mp() {
    for weapon in ["light", "short", "heavy", "katana", "blunt"] {
        let mut sc = scene(0);
        sc.options["weapon"] = weapon.into();
        let mut s = start(sc);
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.advance(175.5);
        assert!(s.world().actor().pose.z > 0.);
        let can_dive = weapon != "blunt";
        assert_eq!(s.press_skill(CLASH, 0), can_dive);
        s.input("A", false);
        s.advance(1852.5);
        let r = s.report();
        assert_eq!(r.actor[2], 0.);
        assert_eq!(r.costs.len(), usize::from(can_dive));
        if can_dive {
            assert!(
                r.motions
                    .iter()
                    .any(|m| m.1.ends_with("/flowmindonejumpattack.ani"))
            );
            assert!(r.refused.is_empty());
        } else {
            assert_eq!(r.refused.last().unwrap().1, "groundOnly");
            assert_eq!(s.world().cooldown(107), 0.);
            assert_eq!(s.world().actor().mp, 10000);
            assert!(r.objects.is_empty() && r.hits.is_empty());
        }
        assert!(r.missing.is_empty() && s.world().active().is_none());
    }
}
