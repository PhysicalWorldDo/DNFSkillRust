//! 7142 supplied Triple Slash with 112 at rank 7 and no 329 modifier.
//! Learning 329 and removing 112 below are local practice controls.
use dnf_catalog::{SkillKind, six_profession_catalog};
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const CLOSER: SkillKey = SkillKey::new(0, 1, 329);
const SLASH: SkillKey = SkillKey::new(0, 1, 8);

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn demo(variant: u32) -> Scenario {
    let mut scene = Scenario::new(CLOSER, variant).unwrap();
    scene.options["targets"] =
        json!([{"mode":"lock","x":713,"y":255,"dir":1,"hp":4_675_375_616_i64}]);
    scene
}

// The locked bag has zero net loss for every coefficient, including a wrong one.
fn coefficient(s: &Session, owner: SkillKey, name: &str) -> (i64, Option<f32>) {
    let mut writes = s.events().iter().filter_map(|e| {
        let EventKind::Write {
            key,
            target,
            net,
            damage_input,
            ..
        } = &e.kind
        else {
            return None;
        };
        assert_eq!(
            (e.skill, key.as_str(), target.as_str(), *net),
            (owner, name, "1", 0)
        );
        let input = damage_input.expect("missing damage input");
        Some((input.attack, input.power))
    });
    let single = writes.next().expect("missing settlement");
    assert!(writes.next().is_none());
    single
}

#[test]
fn all_three_demos_keep_the_same_manual_level_52_slash() {
    let row = six_profession_catalog().find(CLOSER).unwrap();
    assert_eq!(
        (row.kind, row.level, row.maximum),
        (SkillKind::Passive, 0, 11)
    );
    assert_eq!(row.controls().tags, ["实机未学", "三觉前", "局部试学"]);
    assert!(Scenario::new(CLOSER, 3).is_err());
    // Native group 2 starts at 10208.0752. The 91/112/261/38 contributions
    // are 485/320/100/260 per mille, yielding 27633.6797 before truncation.
    for (variant, neo, closer, attack) in [(0, 7, 0, 27633), (1, 0, 0, 20910), (2, 0, 1, 21960)] {
        assert_eq!(row.controls().demonstration(variant), Some(8));
        let mut s = start(demo(variant));
        assert!(!s.press_skill(CLOSER, variant));
        assert!(!s.press_skill(SkillKey::new(0, 3, 8), 0));
        assert!(!s.press_skill(SkillKey::new(1, 2, 8), 0));
        assert_eq!(s.world().selection().key, CLOSER);
        let a = s.world().actor();
        assert_eq!(a.weapon, "light");
        assert_eq!(
            [112, 319, 324, 329].map(|id| a.passives[&id]),
            [neo, 0, 0, closer]
        );
        s.play_to(78.);
        let req = s.world().active().unwrap().request();
        assert_eq!(
            (req.key, req.level, req.variant, req.linked),
            (SLASH, 52, 0, true)
        );
        s.play_to(800.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 8)]);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/tripleslash1.ani"));
        assert_eq!(r.costs, [(0., 91, 0, Some(5400.))]);
        assert_eq!(r.contacts, [(43.875, "1".into())]);
        assert_eq!(coefficient(&s, SLASH, "attack1"), (attack, None));
        assert!(r.objects.is_empty() && r.missing.is_empty() && r.refused.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        assert_eq!(s.world().cooldown(329), 0.);
        assert!(!s.press_skill(SLASH, 0));
        assert_eq!(s.report().refused[0].1, "cooldown");
        s.reset();
        assert_eq!(s.world().actor().passives[&329], closer);
        assert!(s.press_skill(SLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(761.);
        assert_eq!(coefficient(&s, SLASH, "attack1"), (attack, None));
    }
}

#[test]
fn trial_rank_changes_basic_and_advanced_attacks_once() {
    // Zero in the trial demo selects rank one. Rank two distinguishes
    // One Step Closer (+55) from Subitism (+65) despite their equal first row.
    for (level, rank, slash, basic) in [
        (0, 1, 21960, 5767),
        (1, 1, 21960, 5767),
        (2, 2, 22065, 5795),
        (11, 11, 23011, 6046),
    ] {
        let mut scene = demo(2);
        scene.options["level"] = level.into();
        let mut s = start(scene.clone());
        s.play_to(800.);
        assert_eq!(s.world().actor().passives[&329], rank);
        assert_eq!(coefficient(&s, SLASH, "attack1"), (slash, None));

        scene.options["passives"] = json!({"4":0}); // Keep the independent shock roll out of X.
        let mut s = start(scene);
        assert!(s.input("X", true));
        s.advance(39.);
        s.input("X", false);
        s.advance(761.);
        assert_eq!(
            coefficient(&s, SkillKey::new(0, 1, 174), "attack"),
            (basic, None)
        );
        assert!(s.report().costs.is_empty());
    }
}

#[test]
fn manual_slash_distinguishes_the_four_passives() {
    for (neo, subitism, choice, closer, attack) in [
        (0, 0, 0, 0, 20910),
        (0, 0, 0, 2, 22065),
        (0, 2, 0, 0, 22276),
        (0, 0, 2, 0, 20910),
        (0, 2, 0, 2, 23506),
        (7, 0, 0, 2, 27633),
    ] {
        let mut scene = Scenario::new(SLASH, 0).unwrap();
        scene.options["targets"] = json!([{"mode":"lock","x":713,"y":255}]);
        scene.options["passives"] = json!({"112":neo,"319":subitism,"324":choice,"329":closer});
        let mut s = start(scene);
        s.play_to(800.);
        assert_eq!(coefficient(&s, SLASH, "attack1"), (attack, None));
    }
}

#[test]
fn ghost_slash_and_the_failed_bloodlust_grab_do_not_gain_the_bonus() {
    for (id, key) in [(5, "attack"), (31, "boom1fail")] {
        let owner = SkillKey::new(0, 1, id);
        let mut results = Vec::new();
        for variant in [1, 2] {
            let mut s = start(demo(variant));
            assert!(s.press_skill(owner, 0));
            s.advance(39.);
            s.input("A", false);
            s.advance(1250.);
            let input = coefficient(&s, owner, key);
            assert!(input.0 > 0 || input.1.is_some_and(|power| power > 0.));
            results.push(input);
        }
        assert_eq!(results[0], results[1], "{key}");
    }
}

#[test]
fn turning_leaves_the_bag_on_the_right_and_an_empty_room_has_no_write() {
    for (dir, x, hit) in [
        (-1, Some(713), true),
        (-1, Some(735), false),
        (1, None, false),
    ] {
        let mut scene = demo(0);
        scene.options["dir"] = dir.into();
        if let Some(x) = x {
            scene.options["targets"][0]["x"] = x.into();
        } else {
            scene.options["targets"] = json!([]);
        }
        let mut s = start(scene);
        s.play_to(800.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 8)]);
        assert_eq!(r.contacts.len(), usize::from(hit));
        assert_eq!(r.hits.len(), usize::from(hit));
        if hit {
            assert_eq!(coefficient(&s, SLASH, "attack1"), (27633, None));
        }
    }
}
