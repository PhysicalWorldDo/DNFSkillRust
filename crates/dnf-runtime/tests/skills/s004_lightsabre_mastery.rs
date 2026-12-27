//! The 7142 observations cover the linked slash. The preset has no mastery
//! switch, so the rank and shock checks exercise the Rust training rules.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const MASTERY: SkillKey = SkillKey::new(0, 1, 4);
const SLASH: SkillKey = SkillKey::new(0, 1, 67);

#[test]
fn lightsabre_mastery_demo_keeps_the_linked_slash_when_disabled() {
    let media = crate::media();
    for variant in [0, 1] {
        let mut scene = Scenario::new(MASTERY, variant).unwrap();
        scene.options["targets"] = json!([{"x":713,"mode":"lock"}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        let actor = s.world().actor();
        assert_eq!(actor.weapon, "light");
        assert_eq!(actor.passives[&33], 10);
        assert_eq!(actor.passives[&4], if variant == 0 { 22 } else { 0 });
        assert!(!s.press_skill(MASTERY, variant));
        s.play_to(500.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin, [(0., 67)]);
        assert_eq!(r.costs, [(0., 6, 0, Some(0.))]);
        assert_eq!(r.contacts.len(), 2);
        assert_eq!(r.objects, [(r.contacts[0].0, 20029)]);
        let target = &s.world().targets()[0];
        if variant == 0 {
            // With the catalog seed, the extra strike procs shock on this bag.
            let second = r.contacts[1].0;
            assert_eq!(r.states, [(second, "shock".into())]);
            assert_eq!(target.statuses["shock"], second + 1500.);
            let object = s
                .events()
                .iter()
                .find(|e| matches!(e.kind, EventKind::Register { object: 20029, .. }))
                .unwrap();
            let shock = s
                .events()
                .iter()
                .find(|e| {
                    matches!(
                        &e.kind,
                        EventKind::Status { target: id, name: "shock", .. } if id == &target.id
                    )
                })
                .unwrap();
            assert_eq!(shock.skill, SLASH);
            assert_eq!((shock.cast, shock.entity), (object.cast, object.entity));
        } else {
            assert!(r.states.is_empty() && !target.statuses.contains_key("shock"));
        }
        s.reset();
        assert!(s.events().is_empty() && s.world().targets()[0].statuses.is_empty());
        s.play_to(2000.);
        assert_eq!(s.report().states, r.states);
        assert!(s.world().targets()[0].statuses.is_empty());
    }
}

#[test]
fn lightsabre_mastery_free_slash_checks_rank_weapon_target_and_roll() {
    let media = crate::media();
    // Select 67 directly so the mastery demonstration cannot override the weapon.
    // Roll on the first contact, even when the weapon has no second strike.
    let first_hit = 0x25ce;
    for (rank, weapon, immune, seed, shock) in [
        (2, "light", false, first_hit, false),
        (3, "light", false, first_hit, true),
        (3, "heavy", false, first_hit, false),
        (3, "light", true, first_hit, false),
        (3, "light", false, 2, false),
    ] {
        let mut scene = Scenario::new(SLASH, 0).unwrap();
        scene.options["weapon"] = weapon.into();
        scene.options["passives"] = json!({"4":rank});
        scene.options["targets"] = json!([{"x":713,"mode":"lock","controlImmune":immune}]);
        scene.options["seed"] = seed.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().passives[&4], rank);
        assert_eq!(s.world().actor().weapon, weapon);
        assert!(s.press_skill(SLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(800.);
        let r = s.report();
        assert!(
            r.refused.is_empty() && r.missing.is_empty() && !r.contacts.is_empty(),
            "{weapon} {rank}"
        );
        if shock {
            assert_eq!(r.states, [(r.contacts[0].0, "shock".into())]);
        } else {
            assert!(r.states.iter().all(|(_, name)| name != "shock"));
        }
        assert_eq!(
            s.world().targets()[0].statuses.contains_key("shock"),
            shock,
            "{weapon} {rank} {immune} {seed}"
        );
    }
}

#[test]
fn lightsabre_mastery_single_press_reaches_the_same_bag_later_when_facing_left() {
    let media = crate::media();
    // World x=713 stays fixed. The wider box on the next frame reaches behind.
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = Scenario::new(MASTERY, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            json!([])
        } else {
            json!([{"x":713,"mode":"lock"}])
        };
        let mut s = Session::new(media.clone(), scene).unwrap();
        let pose = s.world().actor().pose;
        s.play_to(3500.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 67)]);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("weaponcombolight1.ani"));
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose, pose);
        if empty {
            assert!(
                r.contacts.is_empty()
                    && r.objects.is_empty()
                    && r.hits.is_empty()
                    && r.states.is_empty()
            );
        } else {
            assert_eq!(r.contacts.len(), 2);
            assert_eq!(r.hits.len(), 2);
            assert!(
                r.hits
                    .iter()
                    .all(|(_, id, key, net)| id == "1" && key == "attack1" && *net == 0)
            );
            assert_eq!(r.objects, [(r.contacts[0].0, 20029)]);
            // Two independent 7142 takes. Pair Accept with accepted hit_result
            // relative to input_queued, before the separate hit_summary events.
            let takes = if dir == 1 {
                [[72.334, 130.444], [77.222, 132.208]]
            } else {
                [[108.364, 161.796], [110.910, 165.153]]
            };
            for pair in takes {
                for ((time, _), observed) in r.contacts.iter().zip(pair) {
                    assert!((time - observed).abs() <= 19.5);
                }
            }
        }
    }
}
