//! The 7142 preset held a lightsabre with Equip Lightsabre 10 and mastery 22.
//! Equipment changes, rank boundaries and finite budgets are Rust practice cases.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const LICENSE: SkillKey = SkillKey::new(0, 1, 33);
const SLASH: SkillKey = SkillKey::new(0, 1, 8);
const SWITCH: SkillKey = SkillKey::new(0, 1, 37);

fn empty_scene(key: SkillKey, variant: u32) -> Scenario {
    let mut scene = Scenario::new(key, variant).unwrap();
    scene.options["targets"] = json!([]);
    scene
}

#[test]
fn license_demo_only_starts_the_linked_slash_even_when_facing_away() {
    let media = crate::media();
    // Hit call, return to idle and Slash1 release relative to input_queued in two
    // independent takes. The bag stays at world x=713 for both directions.
    for (dir, contacts, returns, releases) in [
        (
            1,
            Some([47.435, 42.844]),
            [417.487, 419.401],
            [282.168, 276.671],
        ),
        (1, None, [355.181, 354.717], [216.307, 217.243]),
        (
            -1,
            Some([45.718, 46.529]),
            [416.943, 413.077],
            [279.032, 276.798],
        ),
    ] {
        let mut scene = empty_scene(LICENSE, 0);
        scene.options["dir"] = dir.into();
        if contacts.is_some() {
            scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().weapon, "light");
        assert_eq!(s.world().actor().passives[&33], 10);
        assert_eq!(s.world().actor().passives[&4], 22);
        assert!(!s.press_skill(LICENSE, 0));
        s.play_to(78.);
        let body = s.world().active().unwrap();
        assert_eq!(body.request().key, SLASH);
        assert!(body.request().linked);
        assert_eq!(body.request().level, 52);
        assert_eq!(body.rate, 1.629);
        assert_eq!(s.world().effects().len(), 2);
        for fx in s.world().effects() {
            assert_eq!(fx.track.rate, body.rate);
        }
        s.play_to(1000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 8)]);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/tripleslash1.ani"));
        assert_eq!(r.contacts.len(), usize::from(contacts.is_some()));
        assert_eq!(r.hits.len(), r.contacts.len());
        if let Some(observed) = contacts {
            for t in observed {
                assert!((r.contacts[0].0 - t).abs() <= s.world().base_step());
            }
            assert_eq!(
                r.hits[0],
                (r.contacts[0].0, "1".into(), "attack1".into(), 0)
            );
        }
        assert_eq!(r.costs, [(0., 91, 0, Some(5400.))]);
        assert_eq!(s.world().ready_at(33), None);
        for e in s.events() {
            if matches!(
                e.kind,
                EventKind::Cost { .. } | EventKind::Accept { .. } | EventKind::Write { .. }
            ) {
                assert_eq!(e.skill, SLASH);
            }
        }
        assert!(r.missing.is_empty() && r.refused.is_empty() && r.objects.is_empty());
        assert!(r.states.is_empty() && r.buffs.is_empty());
        assert_eq!(r.end.len(), 1);
        assert_eq!(r.releases.len(), 2);
        for t in returns {
            assert!((r.end[0].0 - t).abs() <= s.world().base_step());
        }
        for (at, _) in r.releases {
            for t in releases {
                assert!((at - t).abs() <= s.world().base_step());
            }
        }
        assert!((r.actor[0] - (613. + f64::from(dir) * 244.)).abs() <= 1.);
        assert!(s.world().effects().is_empty() && s.world().active().is_none());
    }
}

#[test]
fn unequipped_demo_and_learned_short_sword_are_distinct_loadouts() {
    let media = crate::media();
    // The second demonstration changes both the rank and the weapon.
    // Enter 8 directly to change just one at a time.
    for (key, variant, weapon, license, equipped) in [
        (LICENSE, 1, "light", 0, "short"),
        (SLASH, 0, "light", 0, "short"),
        (SLASH, 0, "short", 0, "short"),
        (SLASH, 0, "short", 10, "short"),
        (SLASH, 0, "light", 10, "light"),
    ] {
        let mut scene = empty_scene(key, variant);
        scene.options["weapon"] = weapon.into();
        if key == SLASH {
            scene.options["passives"] = json!({"33":license});
        }
        scene.options["mp"] = 182.into();
        scene.options["cubes"] = 0.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        let (rate, cd) = if equipped == "light" {
            (1.629, 5400.)
        } else {
            (1.479, 6000.)
        };
        assert_eq!(s.world().actor().weapon, equipped);
        assert_eq!(s.world().actor().passives[&33], license);
        assert_eq!(s.world().actor().passives[&4], 22);
        s.play_to(78.);
        assert_eq!(s.world().active().unwrap().rate, rate);
        assert_eq!(s.world().cooldown(8), 0.);
        s.play_to(800.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 8)]);
        assert_eq!(r.costs, [(0., 91, 0, Some(cd))]);
        assert_eq!(s.world().ready_at(8), Some(r.end[0].0 + cd));
        assert!(r.missing.is_empty() && r.refused.is_empty() && r.hits.is_empty());
        assert!(!s.press_skill(SLASH, 0));
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.world().actor().mp, 91);
        s.advance(cd);
        assert!(s.press_skill(SLASH, 0));
        s.input("A", false);
        s.advance(800.);
        assert_eq!(s.world().actor().mp, 0);
        assert_eq!(s.report().costs.len(), 2);
        s.advance(cd);
        assert!(!s.press_skill(SLASH, 0));
        assert_eq!(s.report().refused[1].1, "mp");
        assert_eq!(s.world().cooldown(8), 0.);
        assert_eq!(s.report().costs.len(), 2);
        s.reset();
        assert_eq!(s.world().actor().weapon, equipped);
        assert_eq!(s.world().actor().mp, 182);
        assert!(s.events().is_empty());
    }
}

#[test]
fn mastery_unlocks_extra_cuts_while_license_changes_the_cooldown() {
    let media = crate::media();
    for (license, cd) in [(1, 5940.), (10, 5400.)] {
        for (mastery, cuts) in [(4, 5), (5, 7)] {
            let mut scene = empty_scene(SLASH, 0);
            scene.options["passives"] = json!({"33":license,"4":mastery});
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert_eq!(s.world().actor().weapon, "light");
            assert!(s.press_skill(SLASH, 0));
            s.advance(4000.);
            s.input("A", false);
            let r = s.report();
            assert_eq!(
                r.motions.len(),
                cuts,
                "license {license}, mastery {mastery}"
            );
            assert_eq!(r.costs, [(0., 91, 0, Some(cd))]);
            assert_eq!(r.end.len(), 1);
            assert!(r.missing.is_empty() && r.refused.is_empty() && r.hits.is_empty());
        }
    }
}

fn switch(s: &mut Session) -> bool {
    assert!(s.select(SWITCH, 0));
    let ok = s.input("linked", true);
    s.input("linked", false);
    ok
}

#[test]
fn only_the_license_allows_switching_from_short_sword_to_lightsabre() {
    let media = crate::media();
    for (license, mastery, allowed) in [(0, 22, false), (10, 0, true)] {
        let mut scene = empty_scene(SWITCH, 0);
        scene.options["weapon"] = "short".into();
        scene.options["passives"] = json!({"33": license, "4": mastery});
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(switch(&mut s), allowed);
        assert_eq!(s.world().has("weaponSwitch"), allowed);
        assert_eq!(
            s.world().actor().weapon,
            if allowed { "light" } else { "short" }
        );
        if !allowed {
            assert_eq!(s.report().refused, [(0., "state".into())]);
            assert_eq!(s.world().var("switchAt"), 0.);
        }
        assert!(s.report().costs.is_empty());
        assert!(s.press_skill(SLASH, 0));
        let cd = if allowed { 5400. } else { 6000. };
        assert_eq!(s.report().costs, [(0., 91, 0, Some(cd))]);
    }
}

#[test]
fn reequipping_changes_future_slashes_but_preserves_the_running_cooldown() {
    let media = crate::media();
    let mut scene = empty_scene(SWITCH, 0);
    scene.options["mp"] = 182.into();
    let mut s = Session::new(media, scene).unwrap();
    assert!(switch(&mut s));
    assert_eq!(s.world().actor().weapon, "short");
    assert_eq!(s.world().actor().passives[&33], 10);
    assert!(s.press_skill(SLASH, 0));
    s.input("A", false);
    s.advance(78.);
    assert!(!switch(&mut s));
    assert_eq!(s.report().refused[0].1, "busy");
    s.advance(900.);
    let short_ready = s.world().ready_at(8).unwrap();
    assert_eq!(short_ready, s.report().end.last().unwrap().0 + 6000.);
    assert!(!switch(&mut s));
    assert_eq!(s.report().refused[1].1, "cooldown");
    s.advance(4100.);
    assert!(switch(&mut s));
    assert_eq!(s.world().actor().weapon, "light");
    assert_eq!(s.world().ready_at(8), Some(short_ready));
    assert!(!s.press_skill(SLASH, 0));
    assert_eq!(s.report().refused[2].1, "cooldown");
    assert_eq!(s.world().actor().mp, 91);
    s.advance(1500.);
    assert!(s.press_skill(SLASH, 0));
    s.input("A", false);
    s.advance(800.);
    let r = s.report();
    assert_eq!(r.motions.len(), 2);
    // Swift Weapon Switch gives 7.5 extra speed to both casts.
    assert_eq!((r.motions[0].2, r.motions[1].2), (1.554, 1.704));
    assert_eq!(r.costs.len(), 2);
    assert_eq!((r.costs[0].3, r.costs[1].3), (Some(6000.), Some(5400.)));
    assert_eq!(s.world().actor().mp, 0);
    assert_eq!(s.world().ready_at(33), None);
    s.reset();
    assert_eq!(s.world().actor().weapon, "light");
    assert_eq!(s.world().actor().speed, 162.9);
    assert!(!s.world().has("weaponSwitch"));
    assert_eq!(s.world().ready_at(8), None);
}

#[test]
fn license_discount_excludes_awakenings_and_enhanced_backstep() {
    let media = crate::media();
    for (id, cd) in [(86, 135000.), (245, 170000.), (114, 270000.)] {
        let key = SkillKey::new(0, 1, id);
        let mut s = Session::new(media.clone(), empty_scene(key, 0)).unwrap();
        assert!(s.press_skill(key, 0));
        assert_eq!(s.world().ready_at(id), Some(cd));
    }
    let mut s = Session::new(media, empty_scene(LICENSE, 0)).unwrap();
    s.play_to(78.);
    assert!(s.input("down", true));
    assert!(s.input("jump", true));
    assert_eq!(s.world().active().unwrap().skill(), 170);
    assert_eq!(s.world().cooldown(170), 40000.);
    assert_eq!(s.world().cooldown(8), 5400.);
    assert!(s.world().effects().is_empty());
}
