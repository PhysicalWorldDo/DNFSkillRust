use dnf_runtime::{Input, Scenario, Session};
use serde_json::json;

fn scene(variant: u32) -> Scenario {
    let mut s = Scenario::new("0:1:68".parse().unwrap(), variant).unwrap();
    s.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    s
}

#[test]
fn light_sword_demo_keeps_manual_hit_stops_and_recovery() {
    let media = crate::media();
    // Two 7142 casts: the fifth settlement was at 359.073 and 356.794 ms.
    // The light sword cannot add a downswing, even in the guided scenario.
    for variant in [0, 1] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        // Finish the world update containing the 355.875 ms collision substep.
        s.play_to(370.5);
        let r = s.report();
        assert_eq!(r.objects, [(351., 25536)]);
        assert_eq!(r.motions[1].0, 351.);
        assert!(r.motions[1].1.ends_with("chargecrashupper.ani"));
        assert_eq!(
            r.hits
                .iter()
                .map(|h| (h.0, h.2.as_str()))
                .collect::<Vec<_>>(),
            [
                (19.5, "attack1"),
                (68.25, "attack1"),
                (131.625, "attack1"),
                (195., "attack1"),
                (355.875, "attack2"),
            ]
        );
        assert!(r.hits.iter().all(|h| h.1 == "1" && h.3 == 0));
        assert_eq!(s.world().targets()[0].pose.z, 0.);
        s.play_to(625.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().objects().len(), 1);
        let x = s.world().actor().pose.x;
        s.input("left", true);
        s.play_to(725.);
        s.input("left", false);
        assert!(s.world().actor().pose.x < x);
        s.play_to(1100.);
        let r = s.report();
        assert_eq!(r.end, [(624., 68, "complete".into())]);
        assert_eq!(r.removals, [(955.5, 25536)]);
        assert_eq!(r.contacts.len(), 5);
        assert_eq!(r.hits.len(), 5);
        assert_eq!(r.motions.len(), 2);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn empty_and_rear_target_skip_all_five_pauses_but_keep_the_blade() {
    let media = crate::media();
    for variant in [0, 1] {
        for dir in [1, -1] {
            let mut sc = scene(variant);
            sc.options["dir"] = dir.into();
            if dir == 1 {
                sc.options["targets"] = json!([]);
            }
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(1000.);
            let r = s.report();
            assert!(r.contacts.is_empty() && r.hits.is_empty());
            assert_eq!(r.actor[0], 613. + f64::from(dir) * 188.);
            assert_eq!(r.objects, [(214.5, 25536)]);
            assert_eq!(r.end[0].0, 424.125);
            assert_eq!(r.removals, [(819., 25536)]);
        }
    }
}

#[test]
fn downswing_requires_the_right_mastery_and_an_input_or_the_demo() {
    let media = crate::media();
    for (weapon, mastery) in [("heavy", "14"), ("blunt", "15")] {
        for (rank, variant, tap, finish) in [
            (6, 0, Some(120.), false),
            (6, 1, None, false),
            (7, 0, None, false),
            (7, 0, Some(120.), true),
            (7, 0, Some(400.), true),
            (7, 1, None, true),
        ] {
            let mut sc = scene(variant);
            sc.options["weapon"] = weapon.into();
            sc.options["passives"][mastery] = rank.into();
            if let Some(ms) = tap {
                sc.inputs.push(Input::new(ms, "A", true));
                sc.inputs.push(Input::new(ms + 39., "A", false));
            }
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(1800.);
            let r = s.report();
            assert_eq!(
                r.motions.len(),
                if finish { 3 } else { 2 },
                "{weapon} {rank} {variant} {tap:?}"
            );
            if finish {
                assert!(r.motions[2].1.ends_with("chargecrashfinish.ani"));
            }
            assert_eq!(r.hits.iter().any(|h| h.2 == "attack3"), finish);
            assert_eq!(
                r.objects.iter().any(|o| o.1 == 20059),
                finish && weapon == "blunt"
            );
            assert_eq!(r.costs.len(), 1);
            assert!(r.refused.is_empty() && r.missing.is_empty());
        }
    }
}

#[test]
fn disabling_state_of_limit_removes_only_the_blade_on_the_lock_target() {
    let media = crate::media();
    let mut sc = scene(1);
    sc.options["passives"]["239"] = 0.into();
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(1100.);
    let r = s.report();
    assert!(r.objects.is_empty() && r.removals.is_empty());
    assert_eq!(r.hits.len(), 5);
    assert_eq!(r.costs, [(0., 453, 0, Some(9000.))]);
    assert!(!s.press_skill(s.scene().key, 1));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.report().costs, r.costs);
    s.reset();
    assert_eq!(s.world().cooldown(68), 0.);
    assert_eq!(s.world().actor().mp, 10000);
    assert!(s.press_skill(s.scene().key, 1));
}

#[test]
fn holding_a_keeps_weapon_specific_hits_and_downswing_eligibility() {
    let media = crate::media();
    for (weapon, dash, upper, finish) in [
        ("light", 4, 1, false),
        ("short", 2, 1, false),
        ("katana", 2, 2, false),
        ("heavy", 2, 1, true),
        ("blunt", 2, 1, true),
    ] {
        let mut sc = scene(0);
        sc.options["weapon"] = weapon.into();
        sc.inputs[1].time = 1000.;
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(1600.);
        let r = s.report();
        assert_eq!(r.motions.len(), if finish { 3 } else { 2 });
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack1").count(), dash);
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack2").count(), upper);
    }
}

#[test]
fn mobile_target_is_pushed_into_the_blade_then_launched_by_the_uppercut() {
    let media = crate::media();
    for enabled in [false, true] {
        let mut sc = scene(1);
        sc.options["targets"][0]["mode"] = "mobile".into();
        if !enabled {
            sc.options["passives"]["239"] = 0.into();
        }
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(300.);
        let target = &s.world().targets()[0];
        assert!(target.pose.x > 713.);
        assert_eq!(target.pose.z, 0.);
        s.play_to(460.);
        let target = &s.world().targets()[0];
        assert!(target.pose.z > 0. && target.velocity[2] > 0.);
        let r = s.report();
        assert_eq!(r.hits.iter().any(|h| h.2 == "attack_sol"), enabled);
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack2").count(), 1);
        s.play_to(1300.);
        assert_eq!(s.world().targets()[0].pose.z, 0.);
    }
}

#[test]
fn insufficient_mp_rejects_before_movement_or_cooldown() {
    let media = crate::media();
    let mut sc = scene(1);
    sc.options["mp"] = 452.into();
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(1100.);
    let r = s.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.costs.is_empty() && r.begin.is_empty() && r.objects.is_empty());
    assert_eq!(s.world().cooldown(68), 0.);
    assert_eq!(s.world().actor().mp, 452);
    assert_eq!(s.world().actor().pose.x, 613.);
}
