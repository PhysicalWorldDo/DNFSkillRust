//! The 7142 lightsabre captures establish the linked slash, not the rank of
//! Weapon Wielder's Zenith. The level and toggle cases use the practice preset.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::{rule::Request, world::Actor};
use dnf_skills::profile::prepare_actor;
use serde_json::json;

const EXPERT: SkillKey = SkillKey::new(0, 1, 27);
const SLASH: SkillKey = SkillKey::new(0, 1, 67);
const MASTERIES: [u32; 5] = [4, 12, 13, 14, 15];

#[test]
fn expert_rebuilds_all_five_ranks_from_base_without_stacking() {
    let mut actor = Actor {
        weapon: "light".into(),
        ..Default::default()
    };
    // Base mastery is 1. The first learned level grants two more, then one each.
    for (level, variant, expected) in [
        (20, 0, 22),
        (20, 1, 1),
        (1, 0, 3),
        (2, 0, 4),
        (30, 0, 32),
        (30, 1, 1),
        (0, 0, 1),
        (0, 1, 1),
        (20, 0, 22),
    ] {
        let request = Request {
            key: EXPERT,
            level,
            variant,
            linked: false,
            finish: false,
        };
        prepare_actor(&mut actor, request);
        assert_eq!(actor.passives[&27], if variant == 1 { 0 } else { level });
        assert_eq!(
            MASTERIES.map(|id| actor.passives[&id]),
            [expected; 5],
            "level {level}, variant {variant}"
        );
        assert_eq!((actor.passives[&33], actor.passives[&67]), (10, 1));
        assert_eq!(actor.weapon, "light");
    }
}

fn demo(level: u32, variant: u32, weapon: &str) -> Scenario {
    let mut scene = Scenario::new(EXPERT, variant).unwrap();
    scene.options["weapon"] = weapon.into();
    scene.options["level"] = level.into();
    scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock"}]);
    scene
}

#[test]
fn zero_level_and_disabled_preserve_the_slash_without_unlocking_shock() {
    let media = crate::media();
    for (level, variant, shock) in [(0, 0, false), (20, 1, false), (1, 0, true), (20, 0, true)] {
        let mut scene = demo(level, variant, "light");
        scene.options["mp"] = 6.into();
        let mut session = Session::new(media.clone(), scene).unwrap();
        assert!(!session.press_skill(EXPERT, variant));
        session.play_to(600.);
        let r = session.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        let (request, _, end) = session.world().last_cast().unwrap();
        assert_eq!((request.key, request.level), (SLASH, 1));
        assert!(request.linked && end == Some("complete"));
        assert_eq!(r.begin, [(0., 67)]);
        assert_eq!(r.costs, [(0., 6, 0, Some(0.))]);
        assert_eq!(session.world().ready_at(27), None);
        assert_eq!(r.contacts.len(), 2);
        assert_eq!(r.objects, [(r.contacts[0].0, 20029)]);
        assert_eq!(r.hits.len(), 2);
        assert!(
            r.hits
                .iter()
                .all(|(_, id, key, _)| id == "1" && key == "attack1")
        );
        // The default practice seed procs shock on the second contact at rank 3+.
        if shock {
            assert_eq!(r.states, [(r.contacts[1].0, "shock".into())]);
        } else {
            assert!(r.states.is_empty(), "level {level}, variant {variant}");
        }
        assert_eq!(
            session.world().targets()[0].statuses.contains_key("shock"),
            shock
        );
        assert!(session.world().objects().is_empty());
        let ranks = session.world().actor().passives.clone();
        session.reset();
        assert_eq!(session.world().actor().passives, ranks);
        assert!(session.events().is_empty() && session.world().targets()[0].statuses.is_empty());
        assert!(session.press_skill(SLASH, 0));
        session.advance(39.);
        session.input("A", false);
        session.advance(600.);
        assert_eq!(session.report().contacts, r.contacts);
        assert_eq!(session.report().states, r.states);
    }
}

#[test]
fn expert_rank_drives_the_equipped_weapons_mastery_threshold() {
    let media = crate::media();
    // The heavy sword wind needs rank 3. Katana wounds start at rank 10.
    for (weapon, level, variant, mastery, rank) in [
        ("heavy", 0, 0, 14, 1),
        ("heavy", 1, 0, 14, 3),
        ("heavy", 20, 1, 14, 1),
        ("katana", 7, 0, 13, 9),
        ("katana", 8, 0, 13, 10),
        ("katana", 8, 1, 13, 1),
    ] {
        let mut scene = demo(level, variant, weapon);
        scene.options["seed"] = 9678.into();
        let mut session = Session::new(media.clone(), scene).unwrap();
        assert_eq!(session.world().actor().weapon, weapon);
        assert_eq!(session.world().actor().passives[&mastery], rank);
        session.play_to(800.);
        let r = session.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.begin, [(0., 67)]);
        assert!(!r.contacts.is_empty());
        if weapon == "heavy" && rank == 3 {
            assert_eq!(r.objects, [(0., 20098)]);
            assert_eq!(r.contacts.len(), 2);
        } else {
            assert!(r.objects.is_empty());
            assert_eq!(r.contacts.len(), 1);
        }
        if weapon == "katana" && rank == 10 {
            assert_eq!(r.states, [(r.contacts[0].0, "wound".into())]);
        } else {
            assert!(r.states.is_empty());
        }
    }
}

#[test]
fn free_casts_use_the_prepared_short_sword_and_blunt_ranks() {
    let media = crate::media();
    // The first slash of 67 does not distinguish these two mastery thresholds.
    // Use Draw Sword's additional wave and Backstep Cutter's ground wave.
    for (weapon, skill, object, threshold) in [("short", 9, 20067, 5), ("blunt", 49, 20059, 1)] {
        for (level, variant, wave) in [
            (threshold - 1, 0, false),
            (threshold, 0, true),
            (threshold, 1, false),
        ] {
            let mut scene = demo(level, variant, weapon);
            scene.options["targets"] = json!([]);
            let mut session = Session::new(media.clone(), scene).unwrap();
            assert!(session.press_skill(SkillKey::new(0, 1, skill), 0));
            session.advance(39.);
            session.input("A", false);
            session.advance(2000.);
            let r = session.report();
            assert_eq!(r.begin, [(0., skill)]);
            assert!(r.refused.is_empty() && r.contacts.is_empty());
            assert_eq!(r.objects.iter().any(|&(_, id)| id == object), wave);
            assert!(session.world().active().is_none() && session.world().objects().is_empty());
        }
    }
}
