//! 7142 selected group 3 on both Ghost Slash damage keys. The recordings
//! expose Crown at Lv7 but no Drive rank or key duration. Rank switches,
//! pre-Crown charging and key releases below are Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::rule::Rules;
use dnf_skills::registry::{REGISTRY, linked};
use serde_json::json;

const SLASH: SkillKey = SkillKey::new(0, 2, 5);
const DRIVE: SkillKey = SkillKey::new(0, 2, 6);

fn scene(variant: u32, crown: u32) -> Scenario {
    let mut sc = Scenario::new(DRIVE, variant).unwrap();
    sc.options["passives"] = json!({"341": crown});
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

#[test]
fn drive_switch_survives_reset_and_applies_to_the_active_shortcut() {
    let media = crate::media();
    for (variant, rank, expected) in [
        (0, 1, vec!["awakeattack", "awakedrive"]),
        (1, 0, vec!["attack"]),
    ] {
        let mut s = Session::new(media.clone(), scene(variant, 7)).unwrap();
        let initial_events = s.events().len();
        assert!(!s.press_skill(DRIVE, variant));
        assert_eq!(s.events().len(), initial_events);
        s.replay();
        let demo = s.report();
        assert!(demo.missing.is_empty() && demo.refused.is_empty());
        assert_eq!(demo.begin, [(0., 5)]);
        assert_eq!(
            demo.hits.iter().map(|h| h.2.as_str()).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(s.world().ready_at(6), None);

        s.reset();
        let levels = &s.world().actor().passives;
        assert_eq!((levels[&6], levels[&341]), (rank, 7));
        assert!(s.press_skill(SLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(2000.);
        assert_eq!(s.report().hits, demo.hits);
    }
}

// Probe the selected damage table independently of whether a follow-up
// input was supplied. A coefficient here is no evidence of a landed hit.
fn coefficient(s: &Session, key: &str) -> Option<i64> {
    let w = s.world();
    let slash = linked(w, SLASH.id, Some(0)).unwrap();
    REGISTRY
        .damage_input(w, slash, key, 0.)
        .map(|input| input.attack)
}

#[test]
fn only_the_learned_drive_group_exposes_the_three_ghost_keys_before_crown() {
    let media = crate::media();
    let keys = [
        "attack",
        "drivek",
        "drives",
        "driveb",
        "awakeattack",
        "awakedrive",
    ];
    for (variant, crown, expected) in [
        (1, 0, &keys[..1]),
        (1, 7, &keys[..1]),
        (0, 0, &keys[..4]),
        (0, 7, &keys[4..]),
    ] {
        let s = Session::new(media.clone(), scene(variant, crown)).unwrap();
        let available: Vec<_> = keys
            .into_iter()
            .filter(|key| coefficient(&s, key).is_some())
            .collect();
        assert_eq!(available, expected, "variant {variant}, crown {crown}");
    }
}

#[test]
fn increasing_drive_rank_only_enhances_the_pre_crown_follow_up_keys() {
    let media = crate::media();
    for crown in [0, 7] {
        let mut sc = scene(0, crown);
        let low = Session::new(media.clone(), sc.clone()).unwrap();
        sc.options["level"] = 5.into();
        let high = Session::new(media.clone(), sc).unwrap();
        assert_eq!(high.world().actor().passives[&6], 5);
        if crown == 0 {
            assert_eq!(coefficient(&low, "attack"), coefficient(&high, "attack"));
            for key in ["drivek", "drives", "driveb"] {
                assert!(coefficient(&high, key).unwrap() > coefficient(&low, key).unwrap());
            }
        } else {
            // Lv59 Slash column 2 supplies the 20% on awakeattack. The
            // two observed group-3 inputs are truncated before resolution.
            for s in [&low, &high] {
                assert_eq!(coefficient(s, "awakeattack"), Some(92284));
                assert_eq!(coefficient(s, "awakedrive"), Some(82253));
            }
        }
    }
}

#[test]
fn holding_slash_delays_release_only_with_drive_and_without_crown() {
    let media = crate::media();
    for (variant, crown) in [(0, 0), (0, 7), (1, 0), (1, 7)] {
        let mut s = Session::new(media.clone(), scene(variant, crown)).unwrap();
        let mut first_hit = |held_ms| {
            s.reset();
            assert!(s.press_skill(SLASH, 0));
            s.advance(held_ms);
            s.input("A", false);
            s.advance(2000.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert!(s.world().active().is_none());
            r.hits.first().expect("Ghost Slash should reach the bag").0
        };
        let tap = first_hit(39.);
        let held = first_hit(670.);
        if variant == 0 && crown == 0 {
            assert!(held > tap);
        } else {
            assert_eq!(tap, held, "variant {variant}, crown {crown}");
        }
    }
}
