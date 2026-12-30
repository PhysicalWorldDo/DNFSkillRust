use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const WAVE: SkillKey = SkillKey::new(0, 1, 20);

fn wave(dir: i32, empty: bool) -> Scenario {
    let mut scene = Scenario::new(WAVE, 0).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if empty {
        json!([])
    } else {
        // The 7142 bag stays at world x=713 on both facings.
        json!([{"x":713, "y":255, "dir":1, "mode":"lock"}])
    };
    scene
}

#[test]
fn slash_follows_the_body_rate_while_the_wave_keeps_its_own_clock() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (1, true), (-1, false)] {
        let mut s = Session::new(media.clone(), wave(dir, empty)).unwrap();
        s.play_to(78.);
        let body = s.world().active().unwrap();
        let [layer] = s.world().effects() else {
            panic!("one sword arc expected")
        };
        let [fire] = s.world().objects() else {
            panic!("one ground wave expected")
        };
        assert_eq!(body.rate, 1.629);
        assert_eq!(body.stage.motion, "10");
        assert!(
            layer
                .track
                .motion
                .clock
                .path
                .ends_with("/normalwaveslash.ani")
        );
        assert_eq!(layer.depth, 1);
        assert_eq!(layer.track.pose.dir, dir);
        assert_eq!(layer.track.rate, body.rate);
        assert_eq!(layer.track.frame, 2);
        assert_eq!(fire.track.rate, 1.);
        assert_eq!(fire.track.scale, 1.91);
        assert_eq!(fire.track.pose.dir, dir);
        let origin = fire.track.pose.x;
        assert_eq!(layer.track.motion.clock.duration_ms, 150.);
        s.play_to(136.5);
        assert_eq!(s.world().effects()[0].track.frame, 4);
        s.play_to(156.);
        assert!(s.world().effects().is_empty());
        assert!(s.world().active().is_some());
        // The wave's frames travel across the screen around a stationary root.
        assert_eq!(s.world().objects()[0].track.pose.x, origin);
        s.play_to(312.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().objects()[0].track.pose.x, origin);
        s.play_to(507.);
        assert!(s.world().objects().is_empty());
        let r = s.report();
        assert_eq!(r.effects.len(), 1);
        assert_eq!(r.releases.len(), 1);
        // Five 50 ms frames truncate to 30 ms each. The release falls on
        // a collision substep and first reaches the canvas at 156 ms.
        assert_eq!(r.releases[0].0, 151.125);
        assert_eq!(r.end, [(253.5, 20, "complete".into())]);
    }
}

#[test]
fn one_wave_write_and_impact_sounds_only_on_the_bag_in_front() {
    let media = crate::media();
    for (dir, empty, hit) in [(1, false, true), (1, true, false), (-1, false, false)] {
        let mut s = Session::new(media.clone(), wave(dir, empty)).unwrap();
        s.play_to(750.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.begin, [(0., 20)]);
        assert_eq!(r.objects, [(63.375, 20001)]);
        assert_eq!(r.removals, [(409.5, 20001)]);
        let id = s
            .events()
            .iter()
            .find(|e| matches!(e.kind, EventKind::Register { object: 20001, .. }))
            .unwrap()
            .entity;
        let mut voices = vec![(0., "SM_WAVE".into()), (0., "WAVE_CREATE".into())];
        if hit {
            assert_eq!(r.contacts, [(68.25, "1".into())]);
            assert_eq!(r.hits, [(68.25, "1".into(), "attack".into(), 0)]);
            voices.extend([(68.25, "FLAMES_HIT".into()), (68.25, "WAVE_HIT".into())]);
        } else {
            assert!(r.contacts.is_empty() && r.hits.is_empty());
        }
        assert_eq!(r.voices, voices);
        for e in s.events() {
            if matches!(e.kind, EventKind::Write { .. } | EventKind::Accept { .. }) {
                assert_eq!((e.skill, e.entity), (WAVE, id));
            }
        }
    }
}

#[test]
fn the_wave_uses_independent_power_and_only_its_own_damage_modifiers() {
    let media = crate::media();
    // The 7142 scripted power is captured before the locked HP review.
    // Set the observed stat_plus explicitly to isolate the skill formula.
    let power = |level: u32, passives: serde_json::Value| {
        let mut scene = wave(1, false);
        scene.options["level"] = level.into();
        scene.options["passives"] = passives;
        scene.options["stats"] = json!({"independentBonus":190});
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(507.);
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    damage_input: Some(input),
                    ..
                } => Some(input),
                _ => None,
            })
            .collect();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].attack, 0);
        assert!(!writes[0].light);
        writes[0].power.unwrap()
    };
    let normal = power(51, json!({}));
    assert_eq!(normal, 1_036_342.);
    assert!(power(1, json!({})) < normal);
    assert!(power(70, json!({})) > normal);
    for id in ["91", "261", "38"] {
        assert!(power(51, json!({(id):0})) < normal);
    }
    // 112 is present in the nested calculation for 174, not the wave.
    assert_eq!(power(51, json!({"112":0,"239":0,"4":0})), normal);
}

#[test]
fn other_branches_and_asura_without_thunder_keep_the_normal_wave() {
    let media = crate::media();
    for branch in 2..=5 {
        let mut scene = Scenario::new(SkillKey::new(0, branch, 20), 0).unwrap();
        scene.options["targets"] = json!([]);
        if branch == 4 {
            scene.options["passives"] = json!({"230":0});
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(97.5);
        let arc = &s.world().effects()[0].track;
        assert!(arc.motion.clock.path.ends_with("/normalwaveslash.ani"));
        assert_eq!(arc.rate, if branch == 5 { 1.605 } else { 1. });
        assert_eq!(s.world().objects()[0].track.object, Some(20001));
        if branch == 5 {
            assert_eq!(s.world().objects()[0].track.rate, 1.);
            s.play_to(500.);
            let report = s.report();
            assert!((report.releases[0].0 - 171.).abs() < 19.5);
            assert!((report.end[0].0 - 255.).abs() < 19.5);
            assert!(report.hits.is_empty());
        }
    }
}

#[test]
fn advancing_attack_boxes_reach_the_far_bag_once_without_a_sword_hit() {
    let media = crate::media();
    let mut scene = wave(1, true);
    scene.options["targets"] = json!([
        {"id":"near","x":633,"mode":"lock"},
        {"id":"far","x":1163,"mode":"lock"},
        {"id":"outside","x":1203,"mode":"lock"}
    ]);
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(78.);
    let fire = &s.world().objects()[0].track;
    let source = fire.origin.entity;
    let x = fire.pose.x;
    assert_eq!(fire.frame, 0);
    s.play_to(156.);
    let fire = &s.world().objects()[0].track;
    assert_eq!(fire.frame, 1);
    assert_eq!(fire.pose.x, x);
    s.play_to(750.);
    let r = s.report();
    assert_eq!(r.contacts, [(68.25, "near".into()), (146.25, "far".into())]);
    assert_eq!(r.hits.len(), 2);
    for e in s.events() {
        if let EventKind::Write { key, .. } = &e.kind {
            assert_eq!(e.entity, source);
            assert_eq!(key, "attack");
        }
    }
    assert!(s.world().objects().is_empty());
}

#[test]
fn manual_cost_cooldown_recast_and_reset_leave_no_delayed_wave() {
    let media = crate::media();
    let mut scene = wave(1, false);
    scene.inputs.clear();
    scene.options["mp"] = 125.into();
    let mut low = Session::new(media.clone(), scene.clone()).unwrap();
    assert!(!low.press_skill(WAVE, 0));
    low.advance(507.);
    assert_eq!(low.report().refused, [(0., "mp".into())]);
    assert_eq!(low.world().actor().mp, 125);
    assert_eq!(low.world().cooldown(20), 0.);
    assert!(low.report().objects.is_empty() && low.report().costs.is_empty());

    scene.options["mp"] = 252.into();
    let mut s = Session::new(media, scene).unwrap();
    assert!(s.press_skill(WAVE, 0));
    s.input("A", false);
    s.advance(273.);
    assert!(s.world().active().is_none());
    assert_eq!(s.world().objects().len(), 1);
    assert!(s.input("right", true));
    let x = s.world().actor().pose.x;
    s.advance(78.);
    s.input("right", false);
    assert!(s.world().actor().pose.x > x);
    assert!(!s.press_skill(WAVE, 0));
    s.input("A", false);
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.report().costs, [(0., 126, 0, Some(2700.))]);
    s.advance(2400.);
    assert_eq!(s.report().objects.len(), 1);
    assert!(s.press_skill(WAVE, 0));
    s.input("A", false);
    s.advance(78.);
    assert_eq!(s.world().actor().mp, 0);
    assert_eq!(s.report().objects.len(), 2);
    s.reset();
    s.advance(507.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.report().hits.is_empty() && s.report().voices.is_empty());
    assert_eq!(s.world().actor().mp, 252);
    assert_eq!(s.world().cooldown(20), 0.);
}
