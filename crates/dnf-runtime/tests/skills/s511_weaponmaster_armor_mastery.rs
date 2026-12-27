//! 7142 refreshes 511 on entry and return even when Upper Slash misses.
//! Armor slots and rank were not reported. The three loadouts, level zero
//! and forced critical rolls below are independent practice controls.
use dnf_catalog::{SkillKey, SkillKind};
use dnf_runtime::{Scenario, Session};
use dnf_sim::{
    rule::Request,
    world::{Actor, EventKind},
};
use dnf_skills::{profile::prepare_actor, registry::registered};
use serde_json::json;

const ARMOR: SkillKey = SkillKey::new(0, 1, 511);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);
const BASIC: SkillKey = SkillKey::new(0, 1, 174);

fn scene(variant: u32) -> Scenario {
    let mut s = Scenario::new(ARMOR, variant).unwrap();
    s.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4_675_375_616_i64}]);
    s.options["mp"] = 0.into();
    s.options["cubes"] = 0.into();
    s
}

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn three_pieces_and_no_armor_are_both_learned_presets() {
    let skill = registered(ARMOR).unwrap();
    assert_eq!(skill.kind, SkillKind::Passive);
    assert_eq!((skill.level, skill.maximum), (1, 1));
    assert_eq!(skill.controls().tags, ["五件轻甲", "三件轻甲", "未穿戴"]);
    assert!(Scenario::new(ARMOR, 3).is_err());
    let mut actor = Actor {
        weapon: "light".into(),
        ..Default::default()
    };
    for (variant, level) in [(0, 1), (1, 1), (2, 1), (0, 0), (2, 0), (1, 1)] {
        prepare_actor(
            &mut actor,
            Request {
                key: ARMOR,
                level,
                variant,
                linked: false,
                finish: false,
            },
        );
        assert_eq!(actor.passives[&511], level);
        assert_eq!((actor.passives[&46], actor.passives[&174]), (10, 1));
        assert_eq!(actor.weapon, "light");
    }
}

#[test]
fn the_demo_uses_the_upper_slash_coefficient_before_the_critical_roll() {
    // The two right-facing casts had scalar_check.result 1 and 0 with
    // raw_6 = 1785 in both. Each had one resolution and unchanged bag HP.
    for variant in 0..3 {
        for critical in [true, false] {
            let mut demo = scene(variant);
            demo.options["criticalChance"] = u8::from(critical).into();
            let mut s = start(demo);
            assert!(!s.press_skill(ARMOR, variant));
            s.play_to(0.);
            let request = s.world().active().unwrap().request();
            assert_eq!(
                (request.key, request.level, request.variant),
                (UPPER, 10, 0)
            );
            assert!(request.linked);
            s.play_to(600.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 46)]);
            assert_eq!(r.costs, [(0., 0, 0, Some(1800.))]);
            assert_eq!(r.contacts, [(63.375, "1".into())]);
            assert_eq!(r.hits, [(63.375, "1".into(), "attack1".into(), 0)]);
            let hit = s
                .events()
                .iter()
                .find(|e| matches!(e.kind, EventKind::Write { .. }))
                .unwrap();
            let EventKind::Write {
                critical: rolled,
                damage_input: Some(input),
                ..
            } = &hit.kind
            else {
                panic!("missing upper slash damage input");
            };
            assert_eq!((hit.skill, input.attack, *rolled), (UPPER, 1785, critical));
            assert_eq!(s.world().actor().pose.x, 645.);
            assert_eq!(s.world().targets()[0].hp, 4_675_375_616);
            assert_eq!(s.world().ready_at(511), None);
            assert!(r.missing.is_empty() && r.refused.is_empty() && r.objects.is_empty());
        }
    }
}

#[test]
fn missing_the_fixed_bag_or_swinging_in_an_empty_room_never_triggers_a_second_attack() {
    for variant in 0..3 {
        for (dir, empty, end_x) in [(-1, false, 581.), (1, true, 645.)] {
            let mut demo = scene(variant);
            demo.options["dir"] = dir.into();
            if empty {
                demo.options["targets"] = json!([]);
            }
            let mut s = start(demo);
            s.play_to(3500.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 46)]);
            assert_eq!(r.end, [(336.375, 46, "complete".into())]);
            assert_eq!(s.world().actor().pose.x, end_x);
            assert_eq!(s.world().actor().passives[&511], 1);
            assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn manual_demo_and_basic_attack_have_separate_costs_and_reset_together() {
    for (variant, level) in [(0, 1), (1, 1), (2, 1), (2, 0)] {
        let mut manual = scene(variant);
        manual.options["level"] = level.into();
        let mut s = start(manual);
        // V enters the passive's demonstration through the session's A input.
        assert!(s.input("A", true));
        s.advance(39.);
        s.input("A", false);
        s.advance(546.);
        assert!(!s.input("A", true));
        s.input("A", false);
        assert_eq!(s.report().refused, [(585., "cooldown".into())]);
        assert_eq!(s.world().ready_at(46), Some(1800.));
        assert_eq!(s.world().ready_at(511), None);
        assert!(s.input("X", true));
        assert_eq!(s.world().active().unwrap().request().key, BASIC);
        s.advance(39.);
        s.input("X", false);
        s.advance(600.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 46), (585., 174)]);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(s.world().actor().passives[&511], level);
        s.reset();
        assert_eq!(s.world().selection().key, ARMOR);
        assert_eq!(s.world().selection().variant, variant);
        assert_eq!(s.world().actor().passives[&511], level);
        assert!(s.world().ready_at(46).is_none() && s.events().is_empty());
        assert!(s.press_skill(UPPER, 0));
        s.input("A", false);
        s.advance(600.);
        assert_eq!(s.report().contacts, [(63.375, "1".into())]);
    }
}
