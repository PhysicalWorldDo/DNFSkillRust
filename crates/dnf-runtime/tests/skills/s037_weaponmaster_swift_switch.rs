//! Fixed lightsabre recordings cover Secret Sword Art without a switch.
//! Switches, rank changes and the Deft Grip hurt preset are Rust practice cases.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const SWIFT: SkillKey = SkillKey::new(0, 1, 37);
const SLASH: SkillKey = SkillKey::new(0, 1, 67);
const GRIP: SkillKey = SkillKey::new(0, 1, 246);

fn scene(key: SkillKey, variant: u32) -> Scenario {
    let mut scene = Scenario::new(key, variant).unwrap();
    scene.options["targets"] = json!([]);
    scene.options["mp"] = 6.into();
    scene.options["cubes"] = 0.into();
    scene
}

fn tap(s: &mut Session, button: &str) -> bool {
    let accepted = s.input(button, true);
    s.input(button, false);
    accepted
}

#[test]
fn slash_without_a_switch_keeps_the_lightsabre_follow_up_on_67() {
    let media = crate::media();
    for (key, variant) in [(SLASH, 0), (SWIFT, 0), (SWIFT, 1)] {
        for (dir, hit) in [(1, true), (-1, true), (1, false)] {
            let mut scene = scene(key, variant);
            scene.options["dir"] = dir.into();
            if hit {
                scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
            }
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(!s.press_skill(SWIFT, 0));
            assert!(tap(&mut s, "A"));
            s.advance(700.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 67)]);
            assert_eq!(r.motions[0].2, 1.629);
            assert!(r.motions[0].1.ends_with("weaponcombolight1.ani"));
            assert!(r.refused.is_empty() && r.missing.is_empty() && r.buffs.is_empty());
            assert_eq!(s.world().var("switchAt"), 0.);
            assert_eq!(r.objects.len(), usize::from(hit));
            if hit {
                assert_eq!(r.objects[0], (r.contacts[0].0, 20029));
            }
            assert_eq!(r.hits.len(), if hit { 2 } else { 0 });
            for e in s.events() {
                if matches!(e.kind, EventKind::Register { .. } | EventKind::Write { .. }) {
                    assert_eq!(e.skill, SLASH);
                }
            }
        }
    }
}

#[test]
fn demo_switch_is_free_and_only_the_slash_pays_mp() {
    let media = crate::media();
    for (variant, level, enabled) in [(0, 1, true), (1, 1, false), (0, 0, false)] {
        let mut scene = scene(SWIFT, variant);
        scene.options["level"] = level.into();
        // Selecting this passive explicitly isolates it from the higher passive.
        scene.options["passives"] = json!({"246":1});
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(0.);
        let w = s.world();
        assert_eq!(w.actor().passives[&246], 0);
        assert_eq!(w.actor().passives[&37], u32::from(enabled));
        assert_eq!(w.actor().weapon, "short");
        assert_eq!((w.actor().hp, w.actor().mp, w.actor().cubes), (10000, 6, 0));
        assert_eq!(w.has("weaponSwitch"), enabled);
        assert_eq!(w.var("switchAt"), if enabled { 5000. } else { 10000. });
        assert!(w.ready_at(37).is_none() && w.objects().is_empty());
        s.play_to(1200.);
        let r = s.report();
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("weaponcomboshort1.ani"));
        assert_eq!(r.motions[0].2, if enabled { 1.554 } else { 1.479 });
        assert_eq!(r.costs, [(r.motions[0].0, 6, 0, Some(0.))]);
        assert_eq!(s.world().actor().mp, 0);
        assert_eq!(r.objects, [(r.motions[0].0, 20149)]);
        assert!(r.hits.is_empty() && r.refused.is_empty() && r.missing.is_empty());
        assert!(
            s.events()
                .iter()
                .any(|e| e.skill == SLASH && matches!(e.kind, EventKind::Cost { .. }))
        );
    }
}

#[test]
fn switch_lockout_and_buff_expiry_are_separate_and_refresh_does_not_stack() {
    let media = crate::media();
    let mut scene = scene(SWIFT, 0);
    scene.options["mp"] = 12.into();
    let mut s = Session::new(media, scene).unwrap();
    assert!(tap(&mut s, "linked"));
    let first = s.world().buffs()["weaponSwitch"];
    assert_eq!(first.origin.request.key, SWIFT);
    assert_eq!((first.start, first.until), (0., 10000.));
    s.advance(4992.);
    assert!(!tap(&mut s, "linked"));
    assert_eq!(s.report().refused, [(4992., "cooldown".into())]);
    assert_eq!(s.world().actor().weapon, "short");
    assert_eq!(
        s.world().buffs()["weaponSwitch"].origin.cast,
        first.origin.cast
    );
    s.advance(19.5);
    assert!(tap(&mut s, "linked"));
    let next = s.world().buffs()["weaponSwitch"];
    assert_ne!(first.origin.cast, next.origin.cast);
    assert_eq!((next.start, next.until), (5011.5, 15011.5));
    assert!(s.events().iter().any(|e| e.cast == next.origin.cast
        && matches!(
            e.kind,
            EventKind::RefreshBuff {
                key: "weaponSwitch",
                ..
            }
        )));
    s.advance(9984.);
    assert!(s.world().has("weaponSwitch"));
    assert!(tap(&mut s, "A"));
    assert_eq!(s.report().motions[0].2, 1.704);
    s.advance(19.5);
    assert!(!s.world().has("weaponSwitch"));
    s.advance(600.);
    assert!(tap(&mut s, "A"));
    assert_eq!(s.report().motions[1].2, 1.629);
}

#[test]
fn deft_grip_precedes_swift_switch_except_for_hurt_and_disabled_presets() {
    let media = crate::media();
    for (variant, owner, bonus, duration, lockout) in [
        (0, GRIP, 15., 15000., 4500.),
        (1, SWIFT, 7.5, 10000., 5000.),
        (2, SWIFT, 7.5, 10000., 5000.),
    ] {
        let mut s = Session::new(media.clone(), scene(GRIP, variant)).unwrap();
        assert!(tap(&mut s, "linked"));
        let w = s.world();
        let buff = w.buffs()["weaponSwitch"];
        assert_eq!(buff.origin.request.key, owner);
        assert_eq!(
            (buff.until, w.var("switchSpeed"), w.var("switchAt")),
            (duration, bonus, lockout)
        );
        assert_eq!(w.actor().hp, if variant == 1 { 9900 } else { 10000 });
        let waves: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| {
                matches!(e.kind, EventKind::Register { object: 25952, .. }).then_some(e.skill)
            })
            .collect();
        assert_eq!(waves, if owner == GRIP { vec![GRIP] } else { vec![] });
        s.refresh_cooldowns();
        assert_eq!(s.world().var("switchAt"), 0.);
        assert_eq!(s.world().buffs()["weaponSwitch"].until, duration);
        s.reset();
        assert_eq!(s.world().actor().weapon, "light");
        assert_eq!(s.world().actor().hp, 10000);
        assert!(!s.world().has("weaponSwitch") && s.world().objects().is_empty());
    }
}

#[test]
fn fallback_needs_swift_switch_and_cannot_bypass_the_lightsabre_license() {
    let media = crate::media();
    for variant in [1, 2] {
        let mut scene = scene(GRIP, variant);
        scene.options["passives"] = json!({"37":0});
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert!(tap(&mut s, "linked"));
        assert_eq!(s.world().actor().weapon, "short");
        assert!(!s.world().has("weaponSwitch") && s.world().objects().is_empty());
        assert_eq!(s.world().var("switchAt"), 10000.);
        s.advance(9984.);
        assert!(!tap(&mut s, "linked"));
        s.advance(19.5);
        assert!(tap(&mut s, "linked"));
        assert_eq!(s.world().actor().weapon, "light");
    }

    let mut locked = scene(SWIFT, 0);
    locked.options["passives"] = json!({"33":0});
    let mut s = Session::new(media, locked).unwrap();
    assert_eq!(s.world().actor().weapon, "short");
    assert!(!tap(&mut s, "linked"));
    assert_eq!(s.report().refused, [(0., "state".into())]);
    assert_eq!(s.world().actor().weapon, "short");
    assert_eq!(s.world().var("switchAt"), 0.);
    assert!(!s.world().has("weaponSwitch"));
}

#[test]
fn busy_switch_and_unaffordable_slash_leave_the_other_action_intact() {
    let media = crate::media();
    let mut s = Session::new(media.clone(), scene(SWIFT, 0)).unwrap();
    assert!(tap(&mut s, "A"));
    s.advance(78.);
    assert!(!tap(&mut s, "linked"));
    assert_eq!(s.report().refused, [(78., "busy".into())]);
    assert_eq!(s.world().actor().weapon, "light");
    assert_eq!(s.world().var("switchAt"), 0.);
    assert!(!s.world().has("weaponSwitch"));

    let mut low = scene(SWIFT, 0);
    low.options["mp"] = 5.into();
    let mut s = Session::new(media, low).unwrap();
    s.play_to(800.);
    let r = s.report();
    assert_eq!(r.begin, [(0., 37)]);
    assert_eq!(r.refused, [(292.5, "mp".into())]);
    assert_eq!(s.world().actor().mp, 5);
    assert!(r.costs.is_empty() && r.objects.is_empty() && r.motions.is_empty());
    assert_eq!(s.world().buffs()["weaponSwitch"].until, 10000.);
}
