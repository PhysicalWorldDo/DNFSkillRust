//! Latent Power is a passive on the fixed 7142 character. The four tiers
//! and rank overrides below are local practice controls.
use dnf_catalog::{SkillKind, six_profession_catalog};
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const POTENTIAL: SkillKey = SkillKey::new(0, 1, 501);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);
const BASIC: SkillKey = SkillKey::new(0, 1, 174);

fn demo(variant: u32) -> Scenario {
    let mut scene = Scenario::new(POTENTIAL, variant).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    scene
}

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn attacks(s: &Session, owner: SkillKey) -> Vec<i64> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                damage_input, net, ..
            } = &e.kind
            else {
                return None;
            };
            assert_eq!((e.skill, *net), (owner, 0));
            Some(damage_input.expect("missing attack coefficient").attack)
        })
        .collect()
}

#[test]
fn each_tier_demonstrates_the_same_active_without_a_standalone_cast() {
    let skill = six_profession_catalog().find(POTENTIAL).unwrap();
    assert_eq!(skill.kind, SkillKind::Passive);
    assert_eq!((skill.level, skill.maximum, skill.action), (1, 1, Some(-1)));
    assert_eq!(skill.controls().tags, ["二觉", "一觉", "转职", "关闭对照"]);
    for tier in 0..4 {
        assert_eq!(skill.controls().demonstration(tier), Some(UPPER.id));
    }
    assert!(Scenario::new(POTENTIAL, 4).is_err());
}

#[test]
fn tier_deltas_apply_once_to_a_full_panel_and_only_cap_current_resources() {
    for (tier, hp, mp, speed) in [
        (0, 10000, 10000, 162.9),
        (1, 9400, 9400, 159.9),
        (2, 9050, 9100, 158.9),
        (3, 8500, 8700, 158.9),
    ] {
        for (start_hp, start_mp) in [(10000, 10000), (5900, 2700)] {
            let mut scene = demo(tier);
            scene.options["hp"] = start_hp.into();
            scene.options["mp"] = start_mp.into();
            let mut s = start(scene);
            assert!(!s.press_skill(POTENTIAL, tier));
            s.advance(195.);
            assert!(s.events().is_empty());
            for _ in 0..2 {
                let a = s.world().actor();
                assert_eq!((a.max_hp, a.max_mp, a.speed), (hp, mp, speed));
                assert_eq!((a.hp, a.mp), (start_hp.min(hp), start_mp.min(mp)));
                assert_eq!(a.passives[&501], u32::from(tier != 3));
                assert_eq!(
                    [46, 174, 112, 319, 329].map(|id| a.passives[&id]),
                    [10, 1, 7, 0, 0]
                );
                assert!(s.input("A", true));
                let req = s.world().active().unwrap().request();
                assert!(req.linked);
                assert_eq!((req.key, req.level, req.variant), (UPPER, 10, 0));
                s.input("A", false);
                s.advance(585.);
                assert_eq!(s.report().motions[0].2, speed / 100.);
                s.reset();
            }
        }
    }
}

#[test]
fn preset_uses_the_recorded_upper_slash_vector_once_then_releases_the_arc() {
    let mut s = start(demo(0));
    s.replay();
    let r = s.report();
    // The two 7142 right-hand bags both read 174 = 1500 with modifiers
    // 485, 320, 100 and 260. Group 0 of 46 applies 1785.24902 once.
    assert_eq!(r.begin, [(0., UPPER.id)]);
    assert_eq!(r.contacts, [(63.375, "1".into())]);
    assert_eq!(r.hits, [(63.375, "1".into(), "attack1".into(), 0)]);
    assert_eq!(attacks(&s, UPPER), [1785]);
    assert_eq!(r.costs, [(0., 0, 0, Some(1800.))]);
    assert_eq!(r.end, [(399.75, UPPER.id, "complete".into())]);
    assert_eq!(r.actor[0], 645.);
    assert_eq!(r.effects.len(), 1);
    assert!(r.effects[0].1.ends_with("/upperslash1.ani"));
    assert_eq!(r.releases, [(399.75, r.effects[0].1.clone())]);
    assert!(r.missing.is_empty() && r.refused.is_empty() && r.objects.is_empty());
    assert!(s.world().effects().is_empty() && s.world().active().is_none());
    s.reset();
    assert!(s.press_skill(UPPER, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(546.);
    assert_eq!(attacks(&s, UPPER), [1785]);
    assert_eq!(s.report().voices, r.voices);
    assert_eq!(s.report().hits, r.hits);
    assert_eq!(s.report().releases, r.releases);
}

#[test]
fn the_active_rank_is_independent_of_the_passive_and_the_basic_attack() {
    let mut basic = Vec::new();
    for (rank, attack) in [(1, 674), (10, 1785)] {
        let mut scene = demo(0);
        scene.options["passives"] = json!({"46":rank});
        let mut s = start(scene);
        s.play_to(39.);
        assert_eq!(s.world().active().unwrap().request().level, rank);
        s.play_to(585.);
        assert_eq!(attacks(&s, UPPER), [attack]);
        s.reset();
        assert!(s.input("X", true));
        s.advance(45.);
        s.input("X", false);
        s.advance(540.);
        let r = s.report();
        assert_eq!(r.begin, [(0., BASIC.id)]);
        assert_eq!(r.hits.len(), 1);
        assert_eq!(r.hits[0].2, "attack");
        assert!(r.costs.is_empty() && r.objects.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
        basic.extend(attacks(&s, BASIC));
        assert_eq!(s.world().cooldown(UPPER.id), 0.);
    }
    assert_eq!(basic.len(), 2);
    assert_eq!(basic[0], basic[1]);
}

#[test]
fn the_full_preset_does_not_add_the_panel_bonus_again_on_each_hit() {
    // Amplify the trial result to avoid the bag's minimum damage hiding
    // a second application of the panel stats. These are local HP deltas.
    let mut damage = Vec::new();
    for key in [UPPER, POTENTIAL] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["stats"] = json!({
            "variation":0, "targetFactor":1, "finalFactor":1, "secondary":0
        });
        scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"bag"}]);
        let mut s = start(scene);
        s.play_to(1950.);
        assert!(s.input("A", true));
        s.input("A", false);
        s.advance(585.);
        let stats = s.world().actor().stats;
        assert_eq!((stats.strength, stats.physical), (5130., 705.));
        let r = s.report();
        assert_eq!(r.hits.len(), 2);
        assert!(r.hits[0].3 > 1);
        assert_eq!(r.hits[0].3, r.hits[1].3);
        damage.push(r.hits[0].3);
    }
    assert_eq!(damage[0], damage[1]);
}

#[test]
fn a_miss_keeps_the_active_cooldown_and_reset_removes_it() {
    for tier in 0..4 {
        for empty in [true, false] {
            let mut scene = demo(tier);
            scene.options["mp"] = 0.into();
            scene.options["cubes"] = 0.into();
            if empty {
                scene.options["targets"] = json!([]);
            } else {
                scene.options["dir"] = (-1).into();
            }
            let mut s = start(scene);
            s.play_to(585.);
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
            assert!(!s.input("A", true));
            s.input("A", false);
            assert_eq!(s.report().refused, [(585., "cooldown".into())]);
            assert_eq!(s.world().cooldown(POTENTIAL.id), 0.);
            s.advance(1365.);
            assert!(s.input("A", true));
            s.input("A", false);
            s.advance(585.);
            let r = s.report();
            assert_eq!((r.begin.len(), r.costs.len(), r.releases.len()), (2, 2, 2));
            assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
            assert!(r.missing.is_empty());
            s.reset();
            assert!(s.events().is_empty());
            assert_eq!(s.world().cooldown(UPPER.id), 0.);
            assert!(s.input("A", true));
        }
    }
}

#[test]
fn practice_z_simulates_one_incoming_hit_per_press_in_each_tier() {
    // Z is the lab's linked button. No enemy hit was recorded in the
    // fixed 7142 preset. The reference for this tool is World::incoming.
    for tier in 0..4 {
        let mut scene = demo(tier);
        scene.options["targets"] = json!([]);
        let mut s = start(scene);
        let hp = s.world().actor().hp;
        assert!(s.input("damage", true));
        s.input("damage", false);
        assert_eq!(s.world().actor().hp, hp - 100);
        s.reset();
        for n in 1..=2 {
            assert!(s.input("linked", true), "tier {tier}");
            s.advance(39.);
            s.input("linked", false);
            assert_eq!(s.world().actor().hp, hp - 100 * n);
        }
        let incoming: Vec<_> = s
            .events()
            .iter()
            .filter_map(|event| {
                if let EventKind::Incoming { accepted } = event.kind {
                    Some(accepted)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(incoming, [100, 100]);
        let r = s.report();
        assert!(r.begin.is_empty() && r.costs.is_empty() && r.hits.is_empty());
        assert!(r.objects.is_empty() && r.effects.is_empty() && r.refused.is_empty());
        assert_eq!(s.world().cooldown(POTENTIAL.id), 0.);
        s.reset();
        assert_eq!(s.world().actor().hp, hp);
        assert!(s.events().is_empty());
    }
}

#[test]
fn simulated_damage_respects_the_carriers_armor_and_current_selection() {
    let mut s = start(demo(0));
    for (key, owner, reason) in [("A", UPPER, "complete"), ("X", BASIC, "interrupted")] {
        s.reset();
        assert!(s.input(key, true));
        s.advance(39.);
        s.input(key, false);
        assert_eq!(s.world().actor().hp, 10000);
        assert!(s.input("linked", true));
        s.input("linked", false);
        s.advance(546.);
        assert_eq!(s.world().actor().hp, 9900);
        let r = s.report();
        assert_eq!(r.begin, [(0., owner.id)]);
        assert_eq!(r.end.len(), 1);
        assert_eq!(r.end[0].2, reason);
        assert_eq!(r.hits.len(), usize::from(owner == UPPER));
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
    s.reset();
    for other in [UPPER, BASIC] {
        assert!(s.select(other, 0));
        assert!(!s.input("linked", true));
        s.input("linked", false);
        assert_eq!(s.world().actor().hp, 10000);
    }
    assert!(s.select(POTENTIAL, 0));
    assert!(s.input("linked", true));
    assert_eq!(s.world().actor().hp, 9900);
}
