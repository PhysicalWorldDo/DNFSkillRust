use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

const DRIVE: SkillKey = SkillKey::new(0, 1, 8);

fn manual() -> Scenario {
    let mut scene = Scenario::new(DRIVE, 0).unwrap();
    scene.options["targets"] = json!([]);
    scene
}

#[test]
fn slash_and_move_follow_the_opening_cut_through_hit_stop() {
    let media = crate::media();
    // In 7142 the left-facing attack still overlaps the fixed right bag
    // by 1–3 units. Reversing the bag with the actor would hide that case.
    for (dir, bag, hit) in [
        (1, Some(713), true),
        (-1, Some(713), true),
        (1, None, false),
        (-1, Some(735), false),
    ] {
        let mut scene = manual();
        scene.options["dir"] = dir.into();
        if let Some(x) = bag {
            scene.options["targets"] = json!([{"mode":"lock","x":x,"y":255,"dir":1}]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(78.);
        let body = s.world().active().unwrap();
        assert_eq!(body.stage.motion, "3");
        assert_eq!(body.rate, 1.629);
        let layers = s.world().effects();
        assert_eq!(layers.len(), 2);
        for (layer, depth, path) in [
            (&layers[0], 2, "/tripleslash/slash1.ani"),
            (&layers[1], 1, "/tripleslash/move1.ani"),
        ] {
            assert!(layer.track.motion.clock.path.ends_with(path));
            assert_eq!(layer.depth, depth);
            assert_eq!(layer.track.pose.dir, dir);
            assert_eq!(layer.track.rate, body.rate);
            assert_eq!(layer.track.frame, body.frame);
        }
        s.play_to(234.);
        assert_eq!(s.world().effects().len(), if hit { 2 } else { 0 });
        s.play_to(312.);
        assert!(s.world().effects().is_empty());
        assert!(s.world().active().is_some());
        s.play_to(800.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty() && r.objects.is_empty());
        assert_eq!(r.begin, [(0., 8)]);
        assert_eq!(r.motions.len(), 1);
        assert_eq!(r.hits.len(), usize::from(hit));
        assert_eq!(r.contacts.len(), r.hits.len());
        if hit {
            assert_eq!(r.hits[0], (43.875, "1".into(), "attack1".into(), 0));
        }
        assert_eq!(r.releases.len(), 2);
        // Both first-cut layers disappear around 216 ms without a target,
        // or 279 ms with the 60 ms pause, well before the actor recovers.
        for (at, _) in r.releases {
            assert!((at - if hit { 279. } else { 216. }).abs() < 10.);
        }
        assert_eq!(
            r.end,
            [(if hit { 419.25 } else { 355.875 }, 8, "complete".into())]
        );
        assert_eq!(s.world().actor().pose.dir, dir);
        assert!((r.actor[0] - (613. + f64::from(dir) * 244.)).abs() <= 1.);
    }
}

#[test]
fn a_single_extra_press_turns_the_next_cut_then_stops() {
    let media = crate::media();
    let mut s = Session::new(media, manual()).unwrap();
    s.play_to(156.);
    let first = s.world().active().unwrap();
    assert_eq!(first.pose.dir, 1);
    assert!(s.input("left", true));
    assert!(s.press_skill(DRIVE, 0));
    s.input("A", false);
    s.advance(117.);
    assert_eq!(s.world().active().unwrap().pose.dir, 1);
    s.advance(117.);
    let second = s.world().active().unwrap();
    assert_eq!((second.index, second.pose.dir), (1, -1));
    assert!(second.pose.x < second.from.x);
    s.input("left", false);
    assert_eq!(s.world().cooldown(8), 0.);
    s.advance(500.);
    let r = s.report();
    assert_eq!(r.motions.len(), 2);
    assert_eq!(r.costs, [(0., 91, 0, Some(5400.))]);
    assert_eq!(r.actor[0], 613.);
    assert!(r.hits.is_empty() && r.refused.is_empty());
    assert!(s.world().active().is_none() && s.world().effects().is_empty());
    assert!(!s.press_skill(DRIVE, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    s.advance(5400.);
    assert!(s.press_skill(DRIVE, 0));
    assert_eq!(s.report().costs.len(), 2);
}

#[test]
fn held_shortcut_and_demo_obey_the_weapon_mastery_threshold() {
    let media = crate::media();
    // Model-only boundary checks. The automatic demo must not be used to
    // establish how many real inputs the native client accepted.
    for (weapon, mastery, rank, cuts) in [
        ("light", 4, 4, 5),
        ("light", 4, 5, 7),
        ("katana", 13, 4, 5),
        ("katana", 13, 5, 7),
        ("short", 12, 5, 5),
    ] {
        for variant in [0, 1] {
            let mut scene = Scenario::new(DRIVE, variant).unwrap();
            scene.options["weapon"] = weapon.into();
            scene.options["passives"] = json!({(mastery.to_string()): rank});
            scene.options["targets"] = json!([]);
            let mut s = Session::new(media.clone(), scene).unwrap();
            if variant == 0 {
                assert!(s.press_skill(DRIVE, 0));
                s.advance(4000.);
                s.input("A", false);
            } else {
                s.play_to(4000.);
            }
            let r = s.report();
            assert_eq!(r.motions.len(), cuts, "{weapon} {rank} {variant}");
            assert!(r.motions.last().unwrap().1.ends_with("/tripleslash5.ani"));
            assert_eq!(r.costs.len(), 1);
            assert_eq!(r.end.len(), 1);
            assert!(r.hits.is_empty() && r.missing.is_empty() && r.refused.is_empty());
            assert!(s.world().effects().is_empty());
            assert_eq!(r.actor[0], 1371.);
        }
    }
}

#[test]
fn interrupt_clears_pending_cuts_and_reset_restores_a_finite_budget() {
    let media = crate::media();
    let mut scene = manual();
    scene.options["mp"] = 91.into();
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(78.);
    assert!(s.press_skill(DRIVE, 0));
    s.input("A", false);
    assert_eq!(s.world().cooldown(8), 0.);
    assert!(s.input("interrupt", true));
    let stop = s.world().actor().pose.x;
    assert!(s.world().effects().is_empty());
    assert_eq!(s.world().cooldown(8), 5400.);
    s.advance(5500.);
    assert_eq!(s.world().actor().pose.x, stop);
    assert!(!s.press_skill(DRIVE, 0));
    let r = s.report();
    assert_eq!(r.refused[0].1, "mp");
    assert_eq!(r.motions.len(), 1);
    assert_eq!(r.costs.len(), 1);
    assert_eq!(r.releases.len(), 2);
    assert_eq!(r.end, [(78., 8, "interrupted".into())]);
    assert_eq!(s.world().cooldown(8), 0.);
    s.reset();
    assert_eq!(s.world().actor().mp, 91);
    assert_eq!(s.world().actor().pose.x, 613.);
    assert!(s.press_skill(DRIVE, 0));
}

#[test]
fn the_layers_use_the_current_speed_and_leave_on_enhanced_backstep() {
    let media = crate::media();
    let mut scene = manual();
    scene.options["speed"] = 125.into();
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(78.);
    assert_eq!(s.world().effects().len(), 2);
    for layer in s.world().effects() {
        assert_eq!(layer.track.rate, 1.25);
    }
    assert!(s.input("down", true));
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.input("down", false);
    assert_eq!(s.world().active().unwrap().skill(), 170);
    assert!(s.world().effects().is_empty());
    s.advance(1000.);
    let r = s.report();
    assert_eq!(r.end[0], (78., 8, "escape".into()));
    assert_eq!(r.releases.len(), 2);
    assert!(r.releases.iter().all(|(at, _)| *at == 78.));
    assert!(r.hits.is_empty() && r.refused.is_empty() && r.missing.is_empty());
    assert!(s.world().active().is_none());
}

#[test]
fn asura_opening_layers_inherit_the_body_rate_while_swordghost_uses_ready_a() {
    for branch in [4, 5] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut scene = Scenario::new(SkillKey::new(0, branch, 8), 0).unwrap();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if bag {
                json!([{"x":713,"y":255,"mode":"lock"}])
            } else {
                json!([])
            };
            let mut s = Session::new(crate::media(), scene).unwrap();
            s.play_to(39.);
            let body = s.world().active().unwrap();
            if branch == 4 {
                assert_eq!(body.rate, 1.422);
                let layers = s.world().effects();
                assert_eq!(layers.len(), 2);
                assert!(layers.iter().all(|e| e.track.rate == body.rate));
            } else {
                assert_eq!(body.stage.motion, "239");
                assert_eq!(body.rate, 1.605);
            }
            s.play_to(650.);
            let r = s.report();
            assert_eq!(
                r.hits.len(),
                usize::from(bag),
                "{branch}/{dir}: {:?} {:?}",
                r.end,
                r.releases
            );
            if branch == 4 {
                for (at, _) in r.releases {
                    assert!((at - if bag { 342. } else { 251. }).abs() < 19.5);
                }
            } else {
                assert_eq!(r.actor[0], 613. + f64::from(dir) * 200.);
                assert!((r.end[0].0 - if bag { 411. } else { 398. }).abs() < 19.5);
            }
        }
    }
}

#[test]
fn asura_opening_cut_does_not_extend_the_rear_box() {
    let mut scene = Scenario::new(SkillKey::new(0, 4, 8), 0).unwrap();
    scene.options["dir"] = (-1).into();
    scene.options["targets"] = json!([{"x":720,"y":255,"mode":"lock"}]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(600.);
    assert!(s.report().hits.is_empty());
}

#[test]
fn other_swordmen_keep_the_existing_layer_clock() {
    let media = crate::media();
    for branch in [2, 3] {
        let scene = Scenario::new(SkillKey::new(0, branch, 8), 0).unwrap();
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(39.);
        let effects = s
            .world()
            .effects()
            .iter()
            .filter(|e| e.track.motion.clock.path.contains("/tripleslash/"))
            .collect::<Vec<_>>();
        assert_eq!(effects.len(), 2);
        assert!(effects.iter().all(|e| e.track.rate == 1.));
    }
}
