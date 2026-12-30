//! Same 7142 room, same 304 and 312 shortcuts. Marker times are relative
//! to state_enter. Compare HP-locked numbers independently from contact.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn trial(id: u32, body: &str) -> Scenario {
    variant(id, 0, body)
}

fn variant(id: u32, vp: u32, body: &str) -> Scenario {
    let mut scene = Scenario::new(SkillKey::new(14, 5, id), vp).unwrap();
    scene.options["x"] = 600.into();
    scene.options["targets"] = json!([{"body":body,"dx":100}]);
    scene
}

fn start(scene: Scenario) -> Session {
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn check_take(mut s: Session, hits: &[f64], idle: Option<f64>) {
    s.play_to(3000.);
    let events: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                amount,
                net,
                damage_input: Some(_),
                ..
            } => {
                assert_eq!((*amount, *net), (1, 0));
                Some(e.time)
            }
            _ => None,
        })
        .collect();
    assert_eq!(events.len(), hits.len(), "{events:?}");
    for (actual, reference) in events.iter().zip(hits) {
        assert!((actual - reference).abs() <= 10., "{events:?} {hits:?}");
    }
    let end = s.report().end[0].0;
    if let Some(idle) = idle {
        assert!((end - idle).abs() <= 10., "{end} {idle}");
    }
    let target = &s.world().targets()[0];
    assert_eq!(target.hp, target.start_hp);
    assert!(target.statuses.is_empty());
}

#[test]
fn nugol_holds_in_place_on_the_lift_and_restarts_after_the_uppercut() {
    // WORM124x01. The text first appears at +282.53 ms. The held Stay
    // cell and the lingering text have different end times.
    let mut s = start(trial(312, "kingNugol"));
    s.play_to(220.);
    let t = &s.world().targets()[0];
    assert!(t.fixed && !t.grabbable());
    assert!(t.statuses.is_empty());
    s.play_to(380.);
    let t = &s.world().targets()[0];
    assert_eq!(t.state, "held");
    assert!(t.statuses.contains_key("grab"));
    assert_eq!((t.pose.x, t.pose.z), (700., 0.));
    assert_eq!(t.pose.dir, -1);
    s.play_to(690.);
    assert!(s.world().targets()[0].statuses.is_empty());
    s.play_to(1100.);
    assert_eq!(s.world().targets()[0].state, "idle");
    assert_eq!(s.world().targets()[0].pose.x, 700.);
    // WORM124x01 exits at 1295.8896 ms, 11.8896 ms after the 4 ms
    // replay. Only the hits and the hold are verified by this sample.
    check_take(s, &[111.4692, 263.4955, 604.8774], None);
}

#[test]
fn fatal_impact_repeated_and_vp_one_trigger_on_the_second_strike() {
    // WORM269x00/01, WORM266x00. All three first show the held IMG 9
    // at the lift, not the slam. IMG 11 returns after the uppercut.
    for (vp, hits, idle) in [
        (0, [109.7858, 264.5101, 608.6739], 1289.9071),
        (0, [107.8883, 259.9104, 606.3626], 1286.7089),
        (1, [115.4675, 261.5656, 602.8619], 1288.1066),
    ] {
        let mut s = start(variant(312, vp, "kingNugol"));
        s.play_to(180.);
        assert!(s.world().targets()[0].statuses.is_empty());
        for at in [316., 476., 576.] {
            s.play_to(at);
            let t = &s.world().targets()[0];
            assert_eq!(t.state, "held", "{vp} {at}");
            assert_eq!(t.training_motion().unwrap().1, 0);
            assert_eq!((t.pose.x, t.pose.z), (700., 0.));
        }
        s.play_to(968.);
        let t = &s.world().targets()[0];
        assert_eq!(t.training_motion().unwrap().1, 2);
        assert!(t.statuses.is_empty());
        check_take(s, &hits, Some(idle));
    }
}

#[test]
fn fatal_impact_vp_one_uses_the_same_lift_clock_on_the_bag_dragon_and_worm() {
    // C02, C24, C25, UI3, ICE148 and WORM266. The first punch has a
    // different reach, but the next two bodies use the regular ANI.
    for (body, hits, idle) in [
        ("bag", [111.5565, 263.2661, 613.0805], 1289.5306),
        ("bag", [117.3756, 263.8683, 603.3720], 1287.5985),
        ("bag", [111.5226, 267.0712, 606.2822], 1290.5427),
        ("bag", [109.3178, 260.8113, 607.4916], 1288.0166),
        ("skasaTraining", [114.3261, 267.2952, 612.4609], 1299.5165),
        ("kingNugol", [115.4675, 261.5656, 602.8619], 1288.1066),
    ] {
        let mut sc = variant(312, 1, body);
        sc.options["targets"][0]["mode"] = "lock".into();
        check_take(start(sc), &hits, Some(idle));
    }
}

#[test]
fn vp_one_attracts_a_goblin_to_the_grip_point_even_from_the_farther_start() {
    // GOB272 and GOB273. Only the second cast starts at the grip point.
    // GOB272 exits at 1278.9664, outside the shared fixed-step window
    // for ICE148. Retain its hits as independent observations.
    for (dx, hits, idle) in [
        (100, [112.5942, 260.1570, 599.9141], None),
        (60, [112.3535, 261.6283, 607.5388], Some(1287.0021)),
    ] {
        for dir in [1, -1] {
            let mut scene = variant(312, 1, "mechanicalGoblin");
            scene.options["dir"] = dir.into();
            scene.options["targets"][0]["dx"] = dx.into();
            let mut s = start(scene);
            s.play_to(140.);
            let t = &s.world().targets()[0];
            let grip = 600. + f64::from(dir) * 60.;
            assert_eq!(t.pose.x, grip);
            assert_eq!(t.pose.z, 0.);
            assert!(t.statuses.is_empty());
            s.play_to(452.);
            let t = &s.world().targets()[0];
            assert_eq!(t.state, "held");
            assert_eq!((t.pose.x, t.pose.z), (grip, 40.));
            s.play_to(1200.);
            let t = &s.world().targets()[0];
            assert_eq!(t.state, "air");
            assert!(t.statuses.is_empty() && t.pose.z > 146.);
            check_take(s, &hits, idle);
        }
    }
}

#[test]
fn aggressive_fatal_impact_holds_the_worm_only_between_lift_and_uppercut() {
    // REDWORM271. There is no fourth, missed-lift clip in this route.
    let mut sc = trial(312, "kingNugol");
    sc.inputs.clear();
    let mut s = start(sc);
    assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
    s.input("A", false);
    s.advance(4100.);
    assert!(s.press_skill(SkillKey::new(14, 5, 312), 0));
    s.input("A", false);
    s.advance(170.);
    assert!(s.world().targets()[0].statuses.is_empty());
    s.advance(224.);
    let t = &s.world().targets()[0];
    assert_eq!(t.state, "held");
    assert_eq!(t.training_motion().unwrap().1, 0);
    s.advance(392.);
    assert!(s.world().targets()[0].statuses.is_empty());
}

#[test]
fn grounded_nugol_cannot_be_dragged_by_normal_combination() {
    let mut s = start(trial(304, "kingNugol"));
    for ms in [120., 340., 500., 720., 1010., 1240., 1650.] {
        s.play_to(ms);
        let t = &s.world().targets()[0];
        assert_eq!((t.pose.x, t.pose.z), (700., 0.));
        assert_eq!(t.pose.dir, -1);
        assert!(t.statuses.is_empty());
    }
    // WORM124x00. No control notification during any of these hits.
    check_take(s, &[42.2403, 381.6244, 761.5612], Some(1132.5992));
}

#[test]
fn only_the_susceptible_fixture_is_held() {
    let mut scene = trial(312, "kingNugol");
    scene.options["targets"] = json!([
        {"body":"kingNugol","dx":100},
        {"body":"kingNugol","dx":100,"controlImmune":true},
        {"body":"skasaTraining","dx":100},
        {"mode":"lock","dx":100},
        {"body":"mechanicalGoblin","dx":100}
    ]);
    let mut s = start(scene);
    s.play_to(412.);
    let t = s.world().targets();
    assert!(t[0].statuses.contains_key("grab"));
    assert!(t[1..].iter().all(|t| t.statuses.is_empty()));
    s.reset();
    assert!(s.world().targets().iter().all(|t| t.statuses.is_empty()));
    let mut scene = trial(312, "kingNugol");
    scene.options["targets"][0]["calibration"] = "cn7142".into();
    assert!(Session::new(MEDIA.clone(), scene).is_err());
    let mut other = Scenario::new(SkillKey::new(1, 1, 12), 0).unwrap();
    other.options["targets"] = json!([{"body":"kingNugol","dx":100}]);
    assert!(Session::new(MEDIA.clone(), other).is_err());
}

#[test]
fn strong_combination_releases_one_second_after_the_second_pull() {
    // WORM266x01, WORM270x00/01. IMG 9 is held throughout, with IMG 10
    // first visible at 1478.5, 1487.7 and 1482.4 respectively. That is
    // the second hit + 1 s + the 80 ms first cell and presentation.
    for (hits, idle) in [
        ([42.6003, 383.0611, 764.8748], 1132.0046),
        ([44.1847, 385.3215, 765.9470], 1130.1455),
        ([38.4403, 382.9273, 758.4677], 1128.5112),
    ] {
        let mut s = start(variant(304, 1, "kingNugol"));
        for at in [104., 344., 484., 752., 864., 1192., 1360.] {
            s.play_to(at);
            let t = &s.world().targets()[0];
            assert_eq!(t.state, "held", "at {at}");
            assert_eq!((t.pose.x, t.pose.z, t.pose.dir), (700., 0., -1));
            assert_eq!(t.training_motion().unwrap().1, 0);
            assert!(t.statuses.contains_key("overpower"));
        }
        s.play_to(1412.);
        let t = &s.world().targets()[0];
        assert_eq!(t.state, "idle");
        assert!(t.statuses.is_empty());
        s.play_to(1512.);
        assert_eq!(s.world().targets()[0].training_motion().unwrap().1, 1);
        check_take(s, &hits, Some(idle));
    }
}

#[test]
fn combination_takes_the_held_goblin_round_the_pivot_without_launching_it() {
    // GOB272x01. First IMG 6 facing the caster, then IMG 6 facing
    // away and IMG 7, still at +120, until IMG 0 at 1397.48 ms.
    for dir in [-1, 1] {
        let mut sc = variant(304, 1, "mechanicalGoblin");
        sc.options["dir"] = dir.into();
        let mut s = start(sc);
        for (at, facing, clip) in [
            (124., -dir, "damage1.ani"),
            (500., dir, "damage1.ani"),
            (848., dir, "damage2.ani"),
            (1360., dir, "damage2.ani"),
            (1412., dir, "stay.ani"),
        ] {
            s.play_to(at);
            let t = &s.world().targets()[0];
            assert_eq!((t.pose.x, t.pose.z), (600. + 120. * f64::from(dir), 0.));
            assert_eq!(t.pose.dir, facing, "at {at}");
            assert!(t.training_motion().unwrap().0.ends_with(clip), "at {at}");
            assert_eq!(t.statuses.contains_key("overpower"), at < 1400.);
        }
        check_take(s, &[43.7381, 380.0901, 762.4307], Some(1135.0643));
    }
}

#[test]
fn fixed_armor_and_control_immunity_do_not_turn_into_drag_or_stun() {
    for (id, vp) in [(304, 1), (309, 2)] {
        let mut sc = variant(id, vp, "kingNugol");
        sc.options["targets"] = json!([
            {"body":"kingNugol","dx":100},
            {"body":"kingNugol","dx":100,"controlImmune":true},
            {"body":"skasaTraining","dx":100},
            {"mode":"lock","dx":100}
        ]);
        let mut s = start(sc);
        s.play_to(328.);
        let t = s.world().targets();
        assert!(t[0].statuses.contains_key("overpower"), "{id}");
        assert!(!t[0].statuses.contains_key("stun"));
        assert!(t[1..].iter().all(|t| t.statuses.is_empty()));
        assert!(t.iter().all(|v| v.pose.x == 700. && v.pose.z == 0.));
    }
}

#[test]
fn violent_crush_can_overpower_the_immovable_worm_without_dragging_it() {
    // WORM266x02. IMG 9 held for 1 second, then IMG 10 at +1218 ms.
    let mut s = start(variant(309, 2, "kingNugol"));
    s.play_to(1072.);
    let t = &s.world().targets()[0];
    assert_eq!(t.state, "held");
    assert_eq!(t.training_motion().unwrap().1, 0);
    s.play_to(1236.);
    let t = &s.world().targets()[0];
    assert_eq!(t.training_motion().unwrap().1, 1);
    assert_eq!(t.state, "idle");
    check_take(s, &[116.2313], Some(462.9573));
}

#[test]
fn fatal_final_object_strikes_near_and_far_worm_without_a_grab() {
    // WORM274x00/01, WORM275 and WORM276. The actor had zero
    // hit_summary callbacks. Each take has one uninterrupted coloured
    // "1" track, no control popup and a continuing Stay animation.
    // The first displayed digit does not timestamp the HP calculation.
    for (dx, idle) in [
        (100., 812.1816),
        (100., 816.7594),
        (58.417, 812.8497),
        (141.833, 815.5409),
    ] {
        let mut sc = variant(312, 2, "kingNugol");
        sc.options["targets"][0]["dx"] = dx.into();
        let mut s = start(sc);
        s.play_to(2100.);
        let mut writes = 0;
        for event in s.events() {
            match &event.kind {
                EventKind::Write {
                    amount,
                    net,
                    key,
                    damage_input,
                    ..
                } => {
                    assert_eq!((*amount, *net, key.as_str()), (1, 0, "attack3"));
                    assert!(damage_input.is_some());
                    assert_ne!(event.entity, 0);
                    writes += 1;
                }
                EventKind::Status {
                    name: "overpower" | "grab",
                    ..
                } => panic!("unexpected hold"),
                _ => {}
            }
        }
        assert_eq!(writes, 1);
        assert_eq!(s.report().objects[0].1, 109137636);
        assert!((s.report().end[0].0 - idle).abs() <= 10.);
        let t = &s.world().targets()[0];
        assert_eq!(t.hp, t.start_hp);
        assert!((t.pose.x - (600. + dx)).abs() < 0.0001);
    }
}

#[test]
fn aggressive_brutal_combination_holds_just_the_first_swing_of_a_fixed_worm() {
    // WORM266x03: the ordinary first hit does not force control.
    let mut s = start(variant(311, 1, "kingNugol"));
    s.play_to(316.);
    assert!(s.world().targets()[0].statuses.is_empty());
    assert_ne!(s.world().targets()[0].training_motion().unwrap().1, 0);
    check_take(s, &[79.0672, 569.4271], Some(1002.6024));

    // WORM269x02 and REDWORM279. IMG 9 is still visible at 546/547 ms.
    // IMG 12,13,14 then appear on both takes. The control label
    // outlasts the hold and therefore cannot time the release.
    let mut sc = variant(311, 1, "kingNugol");
    sc.inputs.clear();
    let mut s = start(sc);
    assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
    s.input("A", false);
    s.advance(4100.);
    s.drain_events();
    let origin = s.world().now();
    assert!(s.press_skill(SkillKey::new(14, 5, 311), 1));
    s.input("A", false);
    for (ms, cell, held) in [
        (248., 0, true),
        (424., 0, true),
        (544., 0, false),
        (856., 3, false),
        // IMG 13 first visible at 896.32 and 897.14 ms.
        (884., 3, false),
        (904., 4, false),
        (932., 4, false),
        (1016., 5, false),
    ] {
        s.advance(ms - (s.world().now() - origin));
        let t = &s.world().targets()[0];
        assert_eq!(t.training_motion().unwrap().1, cell, "at {ms}");
        assert_eq!(t.statuses.contains_key("overpower"), held, "at {ms}");
        assert_eq!((t.pose.x, t.pose.z), (700., 0.));
    }
    let events: Vec<_> = s
        .events()
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                EventKind::Write {
                    damage_input: Some(_),
                    amount: 1,
                    net: 0,
                    ..
                }
            )
        })
        .map(|e| e.time - origin)
        .collect();
    assert_eq!(events.len(), 2);
    let idle = s
        .events()
        .iter()
        .find_map(|e| matches!(e.kind, EventKind::End { .. }).then_some(e.time - origin))
        .unwrap();
    for (hits, end) in [
        ([114.0071, 552.7956], 969.0383),
        ([105.3302, 549.4906], 972.592),
    ] {
        for (actual, expected) in events.iter().zip(hits) {
            assert!((actual - expected).abs() <= 10., "{events:?}");
        }
        assert!((idle - end).abs() <= 10., "{idle}");
    }
}

#[test]
fn aggressive_brutal_first_contact_and_layers_follow_the_same_body_marker() {
    // Hold the same pressed sequence. Level changes are controlled
    // checks of the marker's clock, not additional live measurements.
    let mut starts = vec![];
    for rank in [0, 10, 20] {
        let mut sc = variant(311, 1, "kingNugol");
        sc.options["passives"] = json!({"299":rank});
        sc.inputs.clear();
        let mut s = start(sc);
        assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
        s.input("A", false);
        s.advance(4100.);
        s.drain_events();
        let origin = s.world().now();
        assert!(s.press_skill(SkillKey::new(14, 5, 311), 1));
        s.input("A", false);
        for _ in 0..40 {
            s.advance(4.);
            let w = s.world();
            let t = w.active().unwrap();
            let layers = w
                .effects()
                .iter()
                .filter(|fx| fx.track.motion.clock.path.contains("vp1aggresivehit"))
                .count();
            if t.frame < 3 {
                assert_eq!(layers, 0);
                assert!(
                    !s.events()
                        .iter()
                        .any(|e| matches!(e.kind, EventKind::Write { .. }))
                );
            } else {
                assert_eq!(t.frame, 3);
                assert_eq!(layers, 3);
                assert!(
                    s.events()
                        .iter()
                        .any(|e| matches!(e.kind, EventKind::Write { .. }) && e.time == w.now())
                );
                starts.push(w.now() - origin);
                break;
            }
        }
    }
    assert_eq!(starts.len(), 3);
    assert!(starts[0] > starts[1] && starts[1] > starts[2], "{starts:?}");
}

#[test]
fn balrog_at_one_hundred_is_lifted_before_the_uppercut() {
    // BAL123x01. The broader damage pose intersects where the goblin's
    // second Down cel does not. The lift moves the foot by (-40, +40).
    for dir in [1, -1] {
        let mut sc = trial(312, "balrog");
        sc.options["dir"] = dir.into();
        let mut s = start(sc);
        s.play_to(444.);
        let t = &s.world().targets()[0];
        assert_eq!(t.state, "held");
        assert_eq!((t.pose.x, t.pose.z), (600. + f64::from(dir) * 60., 40.));
        assert!(
            t.training_motion()
                .unwrap()
                .0
                .ends_with("/balrog/animation/damage1.ani")
        );
        s.play_to(1200.);
        let t = &s.world().targets()[0];
        assert_eq!(t.state, "air");
        assert_eq!(t.training_motion().unwrap().1, 2);
        let dx = (t.pose.x - 600.) * f64::from(dir);
        assert!((dx - 91.).abs() <= 3., "{dx}");
        assert!((t.pose.z - 176.).abs() <= 6., "{}", t.pose.z);
        s.play_to(1800.);
        assert_eq!(s.world().targets()[0].training_motion().unwrap().1, 3);
        s.play_to(2360.);
        assert_eq!(s.world().targets()[0].training_motion().unwrap().1, 4);
        assert_eq!(s.world().targets()[0].state, "down");
        check_take(s, &[115.6870, 262.8111, 608.2350], Some(1288.3719));
    }
}

#[test]
fn balrog_uses_different_damage_poses_for_the_two_inward_strikes() {
    // BAL123x00. The settled pivots are +140 and +100. After the third
    // hit the measured horizontal speed is 281 u/s (400 from the ATK).
    let mut s = start(trial(304, "balrog"));
    for (ms, dx, facing, clip) in [
        (300., 140., -1, "damage1.ani"),
        (680., 100., 1, "damage2.ani"),
    ] {
        s.play_to(ms);
        let t = &s.world().targets()[0];
        assert_eq!(t.pose.dir, facing);
        assert!((t.pose.x - 600. - dx).abs() <= 1.);
        assert!(t.training_motion().unwrap().0.ends_with(clip));
    }
    s.play_to(1200.);
    let t = &s.world().targets()[0];
    assert_eq!(t.state, "air");
    assert!((t.pose.x - 780.).abs() <= 5., "{}", t.pose.x);
    assert!((t.pose.z - 68.).abs() <= 5., "{}", t.pose.z);
    s.play_to(1620.);
    assert_eq!(s.world().targets()[0].training_motion().unwrap().1, 3);
    check_take(s, &[37.4787, 379.7337, 757.9955], Some(1124.1385));
}

#[test]
fn repeated_balrog_casts_keep_timing_and_hit_count_despite_variable_arcs() {
    // BAL284x00..03. These intervals describe the measured apices for
    // both sessions. They do not certify a random distribution.
    for (id, hits, idle, lo, hi) in [
        (304, [41.9713, 387.1481, 759.6493], 1132.4433, 67.47, 79.13),
        (
            312,
            [114.2543, 264.4823, 609.1168],
            1288.2328,
            175.8,
            194.13,
        ),
        (304, [44.0904, 383.2592, 764.0578], 1137.1413, 67.47, 79.13),
        (
            312,
            [116.0217, 263.3215, 603.7239],
            1281.7100,
            175.8,
            194.13,
        ),
    ] {
        let mut s = start(trial(id, "balrog"));
        let mut top = 0.0_f64;
        for frame in 1..=425 {
            s.play_to(f64::from(frame) * 4.);
            top = top.max(s.world().targets()[0].pose.z);
        }
        assert!((lo..=hi).contains(&top), "{id} {top}");
        check_take(s, &hits, Some(idle));
    }
    let mut sc = trial(312, "balrog");
    sc.options["targets"][0]["calibration"] = "cn7142".into();
    assert!(Session::new(MEDIA.clone(), sc).is_err());
    let mut sc = Scenario::new(SkillKey::new(1, 1, 12), 0).unwrap();
    sc.options["targets"] = json!([{"body":"balrog","dx":100}]);
    assert!(Session::new(MEDIA.clone(), sc).is_err());
}
