//! The 7142 preset exercised Upper Slash with a lightsabre (weapon 5).
//! Short swords, mastery ranks and extra presses below are training inputs.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const MASTERY: SkillKey = SkillKey::new(0, 1, 12);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);

fn scene(key: SkillKey, variant: u32) -> Scenario {
    let mut scene = Scenario::new(key, variant).unwrap();
    // The target stays on the right even when the player turns away.
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    scene
}

// The locked bag has zero net damage. Inspect each attack's input before
// settlement and check that both belong to the same Upper Slash cast.
fn attacks(s: &Session) -> Vec<i64> {
    let cast = s
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Begin { .. }))
        .unwrap();
    assert_eq!(cast.skill, UPPER);
    let mut values = vec![];
    for e in s.events() {
        if let EventKind::Write {
            target,
            key,
            damage_input,
            net,
            ..
        } = &e.kind
        {
            assert_eq!((e.skill, e.cast, e.entity), (UPPER, cast.cast, cast.entity));
            assert_eq!(target, "1");
            assert_eq!(key, &format!("attack{}", values.len() + 1));
            assert_eq!(*net, 0);
            values.push(
                damage_input
                    .expect("missing Upper Slash coefficient")
                    .attack,
            );
        }
    }
    values
}

#[test]
fn lightsabre_upper_slash_has_no_short_sword_follow_up() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = scene(UPPER, 0);
        scene.options["dir"] = dir.into();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().weapon, "light");
        assert!(s.press_skill(UPPER, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(3500.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 46)]);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/attack3.ani"));
        assert!(r.effects.iter().all(|(_, p)| !p.contains("shortweapon")));
        assert!(r.refused.is_empty() && r.missing.is_empty() && r.objects.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        if dir == 1 && !empty {
            assert_eq!(r.contacts.len(), 1);
            // 7142 accepted hit_result relative to input_queued, two takes.
            for t in [62.685, 59.652] {
                assert!((r.contacts[0].0 - t).abs() <= 19.5);
            }
            // Both group-0 receipts go from coefficient_end 1885.24902 to
            // damage_apply 1785.24902. DamageInput stores the latter as i64.
            assert_eq!(attacks(&s), [1785]);
        } else {
            assert!(r.contacts.is_empty() && r.hits.is_empty());
        }
    }
}

#[test]
fn mastery_demo_keeps_the_short_sword_and_redirects_only_to_manual_upper_slash() {
    let media = crate::media();
    for variant in [0, 1] {
        let mut s = Session::new(media.clone(), scene(MASTERY, variant)).unwrap();
        assert_eq!(s.world().actor().weapon, "short");
        assert_eq!(s.world().actor().passives[&12] > 0, variant == 0);
        assert!(!s.press_skill(MASTERY, variant));
        s.play_to(1200.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 46)]);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(attacks(&s).len(), 1);
        assert!(r.refused.is_empty() && r.missing.is_empty());
        // The opening weapon layer also exists with the mastery disabled.
        assert!(
            r.effects
                .iter()
                .any(|(_, p)| p.ends_with("/shortweaponupperslash.ani"))
        );
        assert!(
            r.effects
                .iter()
                .all(|(_, p)| !p.ends_with("/shortweaponupperslashafter.ani"))
        );
        s.reset();
        assert!(s.events().is_empty());
        assert_eq!(s.world().cooldown(46), 0.);
        s.play_to(125.);
        assert_eq!(s.input("A", true), variant == 0);
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 46)]);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(attacks(&s).len(), if variant == 0 { 2 } else { 1 });
        assert_eq!(
            r.voices.iter().any(|(_, v)| v == "SM_UPPERSLASH_ADD"),
            variant == 0
        );
        assert_eq!(
            r.effects
                .iter()
                .any(|(_, p)| p.ends_with("/shortweaponupperslashafter.ani")),
            variant == 0
        );
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn short_sword_training_uses_distinct_mastery_columns_for_each_strike() {
    let media = crate::media();
    let run = |weapon: &str, rank, variant| {
        let mut scene = scene(UPPER, variant);
        scene.options["weapon"] = weapon.into();
        scene.options["passives"] = json!({"12": rank});
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().passives[&12], rank);
        s.play_to(1200.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        attacks(&s)
    };
    let base = run("short", 0, 1);
    assert_eq!(base.len(), 1);
    assert_eq!(run("short", 2, 1), base);
    let light = run("light", 0, 1);
    assert_eq!(light.len(), 1);
    assert_eq!(run("light", 3, 1), light);
    // The imported mastery rows store columns 14 and 15 in thousandths.
    // The unmodified coefficient is truncated once when stored in DamageInput.
    for (rank, columns) in [(3, [694, 351]), (22, [827, 522])] {
        let both = run("short", rank, 1);
        assert_eq!(both.len(), 2);
        assert_eq!(run("short", rank, 0), both[..1]);
        for (value, bonus) in both.into_iter().zip(columns) {
            let scale = |n: i64| n * (1000 + bonus) / 1000;
            assert!((scale(base[0] + 100)..=scale(base[0] + 101)).contains(&(value + 100)));
        }
    }
}

#[test]
fn manual_second_press_requires_the_weapon_rank_and_an_open_first_stage() {
    let media = crate::media();
    for (weapon, rank, second, empty, rejection) in [
        ("light", 3, 125., false, Some("busy")),
        ("short", 2, 125., false, Some("busy")),
        ("short", 3, 825., false, Some("cooldown")),
        ("short", 3, 125., true, None),
        ("short", 3, 125., false, None),
    ] {
        let mut scene = scene(UPPER, 0);
        scene.options["weapon"] = weapon.into();
        scene.options["passives"] = json!({"12": rank});
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert!(s.press_skill(UPPER, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(second - 39.);
        assert_eq!(s.press_skill(UPPER, 0), rejection.is_none());
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        let stages = if rejection.is_none() { 2 } else { 1 };
        assert_eq!(r.begin, [(0., 46)]);
        assert_eq!(r.costs.len(), 1);
        assert!(r.refused.iter().map(|(_, why)| why.as_str()).eq(rejection));
        assert_eq!(r.motions.len(), stages);
        assert_eq!(r.contacts.len(), if empty { 0 } else { stages });
        assert_eq!(attacks(&s).len(), r.contacts.len());
        assert!(r.objects.is_empty() && r.missing.is_empty());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());

        // A buffered extra press must not carry over to the next cast.
        s.advance(1000.);
        assert!(s.press_skill(UPPER, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(1000.);
        let next = s.report();
        assert_eq!(next.begin.len(), 2);
        assert_eq!(next.costs.len(), 2);
        assert_eq!(next.motions.len(), stages + 1);
        assert_eq!(next.hits.len(), r.hits.len() + usize::from(!empty));
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}
