//! 7142 Weapon Master, level 51, light sword. A turn leaves the bag at x=713.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const CROSS: SkillKey = SkillKey::new(0, 1, 64);
const UPPER: SkillKey = SkillKey::new(0, 1, 46);

fn practice(dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(CROSS, 0).unwrap();
    scene.options["dir"] = json!(dir);
    scene.options["targets"] = if bag {
        json!([{"x":713, "y":255, "dir":1, "id":"bag", "mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn only_the_two_body_attacks_and_the_cross_settle_on_the_front_bag() {
    let mut s = practice(1, true);
    s.replay();
    let r = s.report();
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert_eq!(r.contacts.len(), 3);
    assert_eq!(r.hits.len(), 3);
    assert!(r.states.is_empty());
    assert_eq!(r.targets, [("bag".into(), 0)]);
    let wave = s
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Register { object: 20028, .. }))
        .unwrap();
    assert_ne!(wave.entity, 0);
    let hits: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| {
            if let EventKind::Write {
                key, target, net, ..
            } = &e.kind
            {
                assert_eq!(
                    (e.skill, e.cast, target.as_str(), *net),
                    (CROSS, wave.cast, "bag", 0)
                );
                Some((e.entity, key.as_str(), e.time))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        hits,
        [
            (0, "attack", 63.375),
            (0, "attack", 277.875),
            (wave.entity, "finish", 497.25)
        ]
    );
    assert_eq!(r.costs, [(0., 196, 0, Some(5400.))]);
    assert_eq!(s.world().actor().hp, 10000);
    assert_eq!(
        r.voices
            .iter()
            .filter(|(_, cue)| cue == "GORECROSS_CROSS")
            .count(),
        1
    );
}

#[test]
fn measured_independent_bonus_and_passive_sources_apply_to_both_damage_keys() {
    let source = practice(1, true);
    let run = |scene: Scenario| {
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        s.replay();
        let power: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    damage_input: Some(input),
                    ..
                } => input.power,
                _ => None,
            })
            .collect();
        (power, s.report().costs[0].3)
    };
    let mut scene = source.scene().clone();
    let (default_power, _) = run(scene.clone());
    scene.options["stats"] = json!({"independentBonus":190});
    let (power, cooldown) = run(scene.clone());
    // Native damage_apply before the bag's HP lock, not final HP loss.
    assert_eq!(power, [146_937.58, 146_937.58, 340_433.44]);
    assert_eq!(cooldown, Some(5400.));
    let stats = source.world().actor().stats;
    eprintln!(
        "independent bonus {}: {default_power:?}, measured 190: {power:?}",
        stats.independent_bonus
    );
    assert_eq!(default_power.len(), power.len());
    for (default, measured) in default_power.iter().zip(&power) {
        let predicted = measured / (stats.independent_base + 190.)
            * (stats.independent_base + stats.independent_bonus);
        assert!((default - predicted).abs() <= f32::EPSILON * predicted);
    }
    // 112 belongs to the separate 174 vector. Only 91, 261 and 38
    // appear in skill 64's vector. These toggles are model controls.
    let mut other = scene.clone();
    other.options["passives"] = json!({"33":0, "112":0});
    assert_eq!(run(other), (power.clone(), Some(6000.)));
    for id in ["91", "261", "38"] {
        let mut changed = scene.clone();
        changed.options["passives"] = json!({(id):0});
        let (reduced, _) = run(changed);
        assert_eq!(reduced.len(), 3);
        assert!(reduced.iter().zip(&power).all(|(a, b)| a < b), "{id}");
    }
}

#[test]
fn cross_moves_away_from_the_caster_and_survives_recovery_with_or_without_a_hit() {
    // Observed destroy requests from the two independent casts per condition.
    for (dir, bag, hits, spawn, last, x, destroy) in [
        (1, true, 3, 492.375, 858., 754., [875.271, 874.196]),
        (-1, true, 1, 429., 741., 472., [753.287, 752.085]),
        (1, false, 0, 365.625, 663., 754., [688.021, 689.045]),
    ] {
        let mut s = practice(dir, bag);
        s.play_to(spawn - 19.5);
        assert_eq!(s.world().effects().len(), 1);
        assert!(s.world().objects().is_empty());
        if dir < 0 {
            // Registration coincides with the end of a world step here.
            // Neither a blank frame nor an extra collision is allowed.
            s.play_to(spawn);
            let wave = &s.world().objects()[0].track;
            assert_eq!((wave.frame, wave.pose.x, wave.active_ms), (0, 528., 0.));
            assert!(s.world().effects().is_empty());
            assert_eq!(s.report().contacts.len(), 1);
        }
        s.play_to(spawn + 39.);
        assert!(s.world().effects().is_empty());
        let wave = &s.world().objects()[0].track;
        assert_eq!(wave.request().key, CROSS);
        assert_eq!(wave.object, Some(20028));
        assert_eq!(wave.from.x, 613. + 85. * f64::from(dir));
        assert_eq!((wave.pose.y, wave.pose.z, wave.pose.dir), (255., 82., dir));
        assert!((wave.pose.x - wave.from.x) * f64::from(dir) > 0.);
        assert!(wave.scale > 1.56 && wave.scale < 1.75);
        if hits == 3 {
            // The first object tick hits at x699. During the 60 ms hit
            // stop the cross stays there even though its owner advances.
            assert_eq!(wave.pose.x, 699.);
            assert!(wave.freeze > 0.);
            assert!(s.world().active().unwrap().freeze <= 0.);
        } else {
            assert_eq!(wave.freeze, 0.);
        }
        s.play_to(last);
        assert!(s.world().active().is_none());
        let wave = &s.world().objects()[0].track;
        assert_eq!(wave.pose.x, x);
        assert!((1.752..=1.758).contains(&wave.scale));
        s.play_to(3500.);
        let r = s.report();
        assert_eq!(r.objects, [(spawn, 20028)]);
        assert_eq!(r.releases, [(spawn, r.effects[0].1.clone())]);
        assert_eq!(r.removals.len(), 1);
        assert_eq!(r.removals[0].1, 20028);
        for at in destroy {
            assert!((r.removals[0].0 - at).abs() <= 19.5);
        }
        assert_eq!(r.contacts.len(), hits);
        assert_eq!(r.hits.len(), hits);
        if dir < 0 {
            assert_eq!(r.hits[0], (92.625, "bag".into(), "attack".into(), 0));
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn manual_reentry_respects_resources_and_the_cooldown() {
    let mut s = practice(1, true);
    let mut scene = s.scene().clone();
    scene.options["mp"] = json!(195);
    let mut poor = Session::new(s.media().clone(), scene).unwrap();
    assert!(!poor.press_skill(CROSS, 0));
    assert_eq!(poor.report().refused, [(0., "mp".into())]);
    assert!(poor.report().costs.is_empty() && poor.world().objects().is_empty());
    assert_eq!(poor.world().cooldown(64), 0.);
    assert!(s.press_skill(CROSS, 0));
    s.input("A", false);
    s.advance(300.);
    assert!(!s.press_skill(UPPER, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "busy");
    s.advance(700.);
    assert!(!s.press_skill(CROSS, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
    assert_eq!(s.report().costs.len(), 1);
    s.advance(4500.);
    assert!(s.press_skill(CROSS, 0));
    s.advance(550.);
    assert_eq!(s.report().objects.len(), 2);
    s.reset();
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.world().cooldown(64), 0.);
    assert_eq!(s.world().actor().mp, 10000);
}

#[test]
fn turning_after_recovery_keeps_the_cross_on_its_original_course() {
    let mut s = practice(1, true);
    assert!(s.press_skill(CROSS, 0));
    s.input("A", false);
    s.advance(600.);
    assert!(s.world().active().is_none());
    assert!(s.input("left", true));
    s.advance(250.);
    assert!(s.input("left", false));
    assert!(s.world().actor().pose.x < 613.);
    let wave = &s.world().objects()[0].track;
    assert_eq!((wave.pose.dir, wave.pose.x), (1, 754.));
    s.advance(50.);
    assert!(s.world().objects().is_empty());
    assert!(s.press_skill(UPPER, 0));
    s.advance(1200.);
    assert_eq!(
        s.report().begin.iter().map(|v| v.1).collect::<Vec<_>>(),
        [64, 46]
    );
    assert!(s.world().active().is_none());
}

#[test]
fn recorded_upper_slash_after_recovery_owns_only_the_fourth_hit() {
    // Use the actual input_queued edges, not the nominal 900 ms observation.
    for (press, hit, idle) in [
        (1014.212, 1076.606, 1409.827),
        (983.460, 1047.797, 1379.378),
    ] {
        let mut s = practice(1, true);
        s.play_to(press);
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
        assert!(s.press_skill(UPPER, 0));
        s.input("A", false);
        s.advance(1500.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.removals.len(), 1);
        assert!(r.removals[0].0 < r.begin[1].0);
        let owners: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| matches!(e.kind, EventKind::Write { .. }).then_some(e.skill))
            .collect();
        assert_eq!(owners, [CROSS, CROSS, CROSS, UPPER]);
        assert_eq!(r.hits[3].2, "attack1");
        assert!((r.hits[3].0 - hit).abs() <= 19.5);
        assert!((r.end[1].0 - idle).abs() <= 19.5);
        assert_eq!(s.world().actor().pose.x, 645.);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn simulated_cancel_cannot_spawn_a_late_cross_or_revoke_an_existing_one() {
    // A training interrupt tests cleanup only. It is not a 7142 cancel input.
    for (at, count) in [(200., 0), (525., 1)] {
        let mut s = practice(1, true);
        s.play_to(at);
        assert!(s.input("cancel", true));
        assert_eq!(s.world().objects().len(), count);
        assert!(s.press_skill(UPPER, 0));
        s.advance(1500.);
        let r = s.report();
        assert_eq!(r.end[0].2, "cancelled");
        assert_eq!(r.objects.iter().filter(|o| o.1 == 20028).count(), count);
        assert_eq!(r.removals.iter().filter(|o| o.1 == 20028).count(), count);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
