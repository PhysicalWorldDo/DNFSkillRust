//! Independent CN 56.8.12.0 / 7142 / 14:5:3 measurements. These casts used
//! explicit selector writes before the skill, with a fresh bag in reach.
//! Anchor each contact to state_enter. A counter increment is not HP loss.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn observed(id: u32, vp: u32, first_clip: &str, contacts: &[f64], idle: f64) {
    let key = SkillKey::new(14, 5, id);
    let scene = Scenario::new(key, vp).unwrap();
    let mut session = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(session.select(key, vp));
    session.play_to(session.scene().until);
    let report = session.report();
    let label = format!("{key} VP{vp}");
    assert!(report.missing.is_empty(), "{label} {:?}", report.missing);
    let ([(start, _)], [(end, _, _)]) = (&report.begin[..], &report.end[..]) else {
        panic!("{label} did not start and recover once");
    };
    assert!(
        report
            .motions
            .iter()
            .any(|(_, path, _)| path.ends_with(first_clip)),
        "{label} missing {first_clip}: {:?}",
        report.motions
    );
    assert_eq!(report.contacts.len(), contacts.len(), "{label}");
    for ((time, _), expected) in report.contacts.iter().zip(contacts) {
        assert!(
            ((time - start) - expected).abs() <= 10.,
            "{label} contact {} expected {expected}",
            time - start
        );
    }
    assert!(
        ((end - start) - idle).abs() <= 10.,
        "{label} idle {} expected {idle}",
        end - start
    );
}

#[test]
fn violent_crush_opens_with_two_unenhanced_punches_after_reset() {
    // Two different game processes. No release skill cast between selection and input.
    observed(
        309,
        0,
        "atviolentcrush01_body.ani",
        &[190.491, 552.569],
        897.617,
    );
    observed(
        309,
        0,
        "atviolentcrush01_body.ani",
        &[188.783, 550.456],
        889.892,
    );
}

#[test]
fn brutal_combination_only_skips_the_jump_on_first_vp() {
    observed(
        311,
        0,
        "atbrutalcombination_body.ani",
        &[218.343, 491.407, 979.840],
        1414.158,
    );
    observed(
        311,
        1,
        "atbrutalcombination2_body.ani",
        &[73.128, 569.117],
        1001.439,
    );
    observed(
        311,
        2,
        "atbrutalcombinationvp02_1_body.ani",
        &[214.76],
        419.,
    );
}

fn after_release(id: u32, vp: u32, name: &str, expected: &[f64], idle: f64) {
    let key = SkillKey::new(14, 5, id);
    let mut scene = Scenario::new(key, vp).unwrap();
    scene.inputs.clear();
    let mut session = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
    session.advance(4100.);
    assert!(session.world().flag("infighterAggressive"));
    assert!(session.world().active().is_none());
    let before = session.report();
    assert!(session.press_skill(key, vp));
    session.advance(idle + 100.);
    let report = session.report();
    let start = report.begin[before.begin.len()].0;
    assert!(report.missing.is_empty(), "{id}/{vp} {:?}", report.missing);
    let names = &report.motions[before.motions.len()..];
    assert!(
        names.iter().any(|(_, path, _)| path.ends_with(name)),
        "{id}/{vp} {names:?}"
    );
    let contacts = &report.contacts[before.contacts.len()..];
    assert_eq!(contacts.len(), expected.len(), "{id}/{vp}");
    for ((time, _), target) in contacts.iter().zip(expected) {
        assert!(
            (time - start - target).abs() <= 10.,
            "{id}/{vp} {} vs {target}",
            time - start
        );
    }
    let end = report.end[before.end.len()].0;
    assert!(
        (end - start - idle).abs() <= 10.,
        "{id}/{vp} {} vs {idle}",
        end - start
    );
}

#[test]
fn release_uses_the_equipped_brutal_combination_without_changing_selector() {
    after_release(
        311,
        0,
        "atbrutalcombinationaggresive_body.ani",
        &[215.0255, 516.8978, 965.5615],
        1342.9762,
    );
    after_release(
        311,
        1,
        "atbrutalcombinationvp1aggresive1_body.ani",
        &[114.3576, 556.4246],
        974.3858,
    );
    // PRE65B logs +1 and +2. Both the C08 reference and PRE65B
    // show two independent #51 digits, and only two contact times.
    after_release(
        311,
        1,
        "atbrutalcombinationvp1aggresive1_body.ani",
        &[112.431, 553.268],
        964.876,
    );
    released_whiff(311, 1, true, 832.790);
    after_release(
        311,
        2,
        "atbrutalcombinationvp2aggresive1_body.ani",
        &[212.311],
        402.2428,
    );
}

#[test]
fn release_changes_violent_crush_to_a_single_slam() {
    after_release(
        309,
        0,
        "atviolentcrushaggresive_body.ani",
        &[410.7783],
        831.2057,
    );
    after_release(
        309,
        0,
        "atviolentcrushaggresive_body.ani",
        &[421.0099],
        834.5237,
    );
}

#[test]
fn full_storm_fist_opens_ten_hits_and_a_finisher_with_vp1() {
    observed(
        308,
        1,
        "atstormfist_body.ani",
        &[
            31.593, 137.021, 241.506, 347.926, 452.487, 561.087, 663.938, 770.86, 874.544, 982.424,
            1130.744,
        ],
        1419.518,
    );
    observed(
        308,
        0,
        "atstormfist_body.ani",
        &[
            36.410, 134.669, 237.907, 344.291, 458.301, 559.615, 666.026, 769.087, 876.052,
            979.519, 1130.981,
        ],
        1418.505,
    );
}

#[test]
fn fatal_impact_on_a_stationary_bag_requires_all_three_punches() {
    observed(
        312,
        0,
        "atfatalimpact1_body.ani",
        &[114.760, 260.481, 607.148],
        1288.965,
    );
    // C23, another process. hit1, finishTiming and hit3 are all
    // frame 3 of their respective body clips. Each frame delay is
    // truncated before summing the elapsed animation time.
    observed(
        312,
        0,
        "atfatalimpact1_body.ani",
        &[112.0578, 260.0636, 596.2209],
        1275.9212,
    );
    observed(
        312,
        1,
        "atfatalimpact1_body.ani",
        &[111.556, 263.266, 613.081],
        1289.531,
    );
}

#[test]
fn fatal_impact_uses_release_punches_or_a_distinct_vp2_object() {
    after_release(
        312,
        0,
        "atfatalimpactaaggresive1_body.ani",
        &[113.5684, 215.0517, 541.949],
        1238.0895,
    );
    after_release(
        312,
        1,
        "atfatalimpactaaggresive1_body.ani",
        &[119.288, 221.061, 551.601],
        1243.49,
    );
    let key = SkillKey::new(14, 5, 312);
    let mut scene = Scenario::new(key, 2).unwrap();
    scene.inputs.clear();
    let mut session = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
    session.advance(4100.);
    let old = session.report();
    assert!(session.press_skill(key, 2));
    session.advance(520.);
    assert!(session.world().objects().iter().any(|object| {
        object
            .track
            .stage
            .motion
            .ends_with("atfatalimpactvp02frontaggresive_00.ani")
    }));
    session.advance(1330.);
    let r = session.report();
    let motions = &r.motions[old.motions.len()..];
    assert!(
        motions
            .iter()
            .any(|(_, p, _)| p.ends_with("atfatalimpactvp02aggresive_body.ani"))
    );
    let [(spawn, 109137637)] = &r.objects[old.objects.len()..] else {
        panic!("unexpected objects {:?}", r.objects)
    };
    assert!((spawn - r.begin[old.begin.len()].0 - 391.2804).abs() <= 10.);
    assert!(session.world().objects().is_empty());
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    assert_eq!(r.contacts.len() - old.contacts.len(), 1);
    let dt = r.end[old.end.len()].0 - r.begin[old.begin.len()].0;
    assert!((dt - 791.275).abs() <= 10., "{dt}");
}

fn whiff(id: u32, vp: u32, x: Option<f64>) -> dnf_runtime::Report {
    let key = SkillKey::new(14, 5, id);
    let mut scene = Scenario::new(key, vp).unwrap();
    if let Some(x) = x {
        scene.options["targets"][0]["x"] = x.into();
    } else {
        scene.options["targets"] = serde_json::json!([]);
    }
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    s.play_to(s.scene().until);
    let r = s.report();
    assert!(r.missing.is_empty() && r.contacts.is_empty() && r.hits.is_empty());
    assert_eq!((r.begin.len(), r.end.len()), (1, 1));
    r
}

fn released_whiff(id: u32, vp: u32, refresh: bool, expected: f64) {
    let key = SkillKey::new(14, 5, id);
    let mut scene = Scenario::new(key, vp).unwrap();
    scene.options["targets"] = serde_json::json!([]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(s.world().has("bodySpiritBecomeOne"));
    if refresh {
        assert!(s.press_skill(key.profession().skill(299), 0));
        s.input("A", false);
        s.advance(1000.);
    }
    assert!(s.press_skill(key.profession().skill(315), 0));
    s.input("A", false);
    s.advance(2400.);
    assert!(s.world().flag("infighterAggressive"));
    let start = s.world().now();
    assert!(s.press_skill(key, vp));
    s.input("A", false);
    s.advance(expected + 300.);
    assert!(s.report().hits.is_empty() && s.report().contacts.is_empty());
    let elapsed = s.report().end.last().unwrap().0 - start;
    assert!(
        (elapsed - expected).abs() <= 10.,
        "{key} VP{vp} {elapsed} vs {expected}"
    );
}

#[test]
fn heavenly_combination_only_holds_the_actor_on_contact() {
    // Same PID and empty stage. Both had the green release icon
    // immediately before input, with 299 recast only in PRE59.
    released_whiff(304, 0, false, 754.100);
    released_whiff(304, 0, true, 750.538);
    // PRE62C. The holds still belong to the three individual contacts.
    after_release(
        304,
        0,
        "atheavenlycombination01_body.ani",
        &[37.276, 366.865, 725.596],
        1086.458,
    );
    for x in [None, Some(1260.)] {
        let r = whiff(304, 0, x);
        assert_eq!(r.motions.len(), 3);
        let elapsed = r.end[0].0 - r.begin[0].0;
        for idle in [790.937, 793.1, 797.499] {
            assert!((elapsed - idle).abs() <= 10., "miss {elapsed} vs {idle}");
        }
    }
    for (vp, times, idle) in [
        (0, [38.2, 378.9, 758.3], 1128.4),
        (0, [39.76, 380.275, 757.845], 1129.275),
        (1, [37.8, 383., 760.3], 1129.8),
        (2, [41.8, 381., 765.7], 1140.1),
    ] {
        let clip = if vp == 1 {
            "atheavenlycombination01vp_body.ani"
        } else {
            "atheavenlycombination01_body.ani"
        };
        observed(304, vp, clip, &times, idle);
        let mut s = Session::new(
            Arc::clone(&MEDIA),
            Scenario::new(SkillKey::new(14, 5, 304), vp).unwrap(),
        )
        .unwrap();
        s.play_to(72.);
        let at = s.world().active().unwrap().elapsed;
        assert!(s.world().active().unwrap().freeze > 0.);
        s.play_to(100.);
        assert_eq!(s.world().active().unwrap().elapsed, at);
    }
}

#[test]
fn fatal_impact_without_contact_recovers_from_the_second_pose() {
    for (vp, idle) in [(0, 434.2), (1, 432.454)] {
        for x in [None, Some(1500.)] {
            let r = whiff(312, vp, x);
            assert_eq!(r.motions.len(), 2, "{vp} {:?}", r.motions);
            assert!(r.motions[1].1.ends_with("atfatalimpact2_body.ani"));
            assert!(!r.voices.iter().any(|(_, s)| s.contains("FATAL_IMPACT_UP")));
            let dt = r.end[0].0 - r.begin[0].0;
            assert!((dt - idle).abs() <= 10., "{vp} {dt} vs {idle}");
        }
    }
}

#[test]
fn violent_crush_vp1_releases_and_pauses_on_the_slam_even_without_a_bag() {
    // C12 has +1 then +2. MISS56, with the bag removed before entry,
    // retains only the latter pair. No collision belongs to that pair.
    observed(
        309,
        1,
        "atviolentcrushaggresive_vp1body.ani",
        &[438.13],
        879.66,
    );
    let key = SkillKey::new(14, 5, 309);
    let mut scene = Scenario::new(key, 1).unwrap();
    scene.options["targets"] = serde_json::json!([]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    s.play_to(410.);
    assert!(!s.world().flag("infighterAggressive"));
    s.play_to(450.);
    assert!(s.world().flag("infighterAggressive"));
    assert!(s.world().active().unwrap().freeze > 0.);
    s.play_to(1200.);
    let r = s.report();
    assert!(r.contacts.is_empty() && r.hits.is_empty());
    assert!((r.end[0].0 - r.begin[0].0 - 879.0234).abs() <= 10.);
}

#[test]
fn violent_crush_freezes_at_contact_and_the_vp1_slam_releases_on_its_hit() {
    for (v, at, hold) in [(0, 190., 40.), (1, 434., 100.), (2, 115., 60.)] {
        let key = SkillKey::new(14, 5, 309);
        let mut s = Session::new(Arc::clone(&MEDIA), Scenario::new(key, v).unwrap()).unwrap();
        s.play_to(at - 16.);
        assert!(!s.world().flag("infighterAggressive"));
        s.play_to(at + 16.);
        let t = s.world().active().unwrap();
        assert!(t.freeze > 0., "VP{v} expected hit stop on first impact");
        assert_eq!(s.world().flag("infighterAggressive"), v == 1);
        let held = t.elapsed;
        s.play_to(at + hold - 12.);
        assert_eq!(s.world().active().unwrap().elapsed, held);
        s.play_to(1400.);
        let r = s.report();
        assert_eq!(r.contacts.len(), [2, 1, 1][v as usize]);
        if v == 1 {
            assert_eq!(r.hits.len(), 1);
            for (time, _) in &r.contacts {
                assert!((*time - 434.7).abs() <= 10., "VP1 contact {time}");
            }
            let (_, cue) = r
                .voices
                .iter()
                .find(|(_, k)| k.contains("TENSION"))
                .unwrap();
            assert!(
                r.voices
                    .iter()
                    .any(|(ts, k)| k == cue && (*ts - 434.7).abs() <= 10.)
            );
        }
        let empty = whiff(309, v, None);
        if v == 0 {
            // MISS60, MISS68: no freeze on either punch. The second
            // action ends on the sum of the individually rated frames.
            let recovery = empty.end[0].0 - empty.begin[0].0;
            for expected in [784.8264, 787.017] {
                assert!(
                    (recovery - expected).abs() <= 10.,
                    "{recovery} vs {expected}"
                );
            }
        }
        let delta = r.end[0].0 - empty.end[0].0;
        let total = [100., 0., 60.][v as usize];
        assert!((delta - total).abs() <= 10., "VP{v}: {delta} vs {total}");
    }
}

#[test]
fn storm_fist_spends_the_freeze_budget_only_on_connected_punches() {
    // MISS31x00t0 was captured after deleting the bag; also cover a bag
    // placed outside the reach of the enlarged VP1 opening.
    for vp in 0..=1 {
        for x in [None, Some(1270.)] {
            let r = whiff(308, vp, x);
            let dt = r.end[0].0 - r.begin[0].0;
            assert!((dt - 1201.464).abs() <= 10., "VP{vp}: {dt}");
        }
    }
    // Counter samples from new processes independent of C01/C02.
    observed(
        308,
        0,
        "atstormfist_body.ani",
        &[
            27.286, 137.018, 247.314, 346.924, 452.152, 556.346, 664.560, 773.401, 876.681,
            980.412, 1128.684,
        ],
        1423.998,
    );
    observed(
        308,
        1,
        "atstormfist_body.ani",
        &[
            32.687, 141.299, 248.387, 349.847, 452.993, 561.201, 665.627, 774.334, 879.601,
            978.724, 1127.065,
        ],
        1419.012,
    );
}

#[test]
fn hurricane_has_shorter_empty_swings_and_only_one_reach_multiplier() {
    // MISS35/30: no bag, queued request, complete variation restore.
    for (vp, idle) in [(0, 1797.914), (1, 1103.198), (2, 686.921)] {
        for x in [None, Some(1260.)] {
            let report = whiff(302, vp, x);
            let duration = report.end[0].0 - report.begin[0].0;
            assert!(
                (duration - idle).abs() <= 10.,
                "VP{vp} at {x:?}: {duration}"
            );
        }
    }
    for (vp, times, end) in [
        (
            0,
            vec![
                144.278, 310.275, 545.528, 701.789, 938.768, 1097.464, 1329.996, 1534.597,
            ],
            2002.609,
        ),
        (
            0,
            vec![
                147.515, 309.165, 534.704, 699.902, 926.640, 1089.142, 1321.243, 1524.546,
            ],
            1997.191,
        ),
        (1, vec![144.765, 313.753, 552.506, 757.461], 1224.300),
        (1, vec![146.648, 320.042, 546.430, 751.333], 1219.999),
        (2, vec![44.789, 226.190, 487.696], 799.435),
        (2, vec![43.995, 232.709, 493.249], 806.292),
    ] {
        let clip = if vp == 2 {
            "athurricanerollvpbody_body.ani"
        } else {
            "athurricanerollstart_body.ani"
        };
        observed(302, vp, clip, &times, end);
    }
    // A locked bag cannot be dragged into the hitbox. x+470 would
    // only fit if the VP's 150% reach were applied twice.
    whiff(302, 1, Some(1083.));
}

#[test]
fn split_storm_removes_only_the_five_connected_stops_on_a_miss() {
    let report = whiff(308, 2, None);
    let elapsed = report.end[0].0 - report.begin[0].0;
    assert!((elapsed - 461.799).abs() <= 10., "{elapsed}");
    observed(
        308,
        2,
        "atstormfistvpattack1_body.ani",
        &[33.060, 134.506, 236.829, 344.306, 452.933],
        551.064,
    );
    // C19, a separate client. The SKL vpAttack1 pulse clock starts
    // at source frame 1 (50 ms), then advances 150 ms of object time.
    // Dividing the body and its longer tail into equal frames shifts
    // the fifth check beyond the independently recorded contact.
    observed(
        308,
        2,
        "atstormfistvpattack1_body.ani",
        &[27.523, 132.236, 240.897, 344.176, 444.545],
        548.559,
    );
}

#[test]
fn brutal_combination_skips_only_the_stops_of_missed_punches() {
    // MISS37x00 / MISS38x00 vs separate bag captures C19x02 / C16x02.
    for (vp, ms) in [(0, 1213.8448), (1, 857.6882)] {
        let report = whiff(311, vp, None);
        let duration = report.end[0].0 - report.begin[0].0;
        assert!((duration - ms).abs() <= 10., "VP{vp} {duration} vs {ms}");
    }
    observed(
        311,
        0,
        "atbrutalcombination_body.ani",
        &[215.160, 486.873, 982.481],
        1413.029,
    );
    observed(
        311,
        1,
        "atbrutalcombination2_body.ani",
        &[72.080, 562.680],
        1000.148,
    );
    observed(
        311,
        2,
        "atbrutalcombinationvp02_1_body.ani",
        &[217.404],
        418.482,
    );
}

#[test]
fn split_slam_needs_an_acquired_target_even_during_release() {
    // MISS44 311/2, action 166: accepted=false, not_entered. K46:
    // the same R opens a three-punch chain by the bag, then does not
    // start after Delete and a full cooldown. H remains available.
    let key = SkillKey::new(14, 5, 311);
    for release in [false, true] {
        let mut scene = Scenario::new(key, 2).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = serde_json::json!([]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        if release {
            assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
            s.advance(4100.);
        }
        assert_eq!(s.world().flag("infighterAggressive"), release);
        let mp = s.world().actor().mp;
        let casts = s.report().begin.len();
        assert!(!s.press_skill(key, 2));
        assert_eq!(s.report().begin.len(), casts);
        assert_eq!(s.world().cooldown(311), 0.);
        assert_eq!(s.world().actor().mp, mp);
        assert!(!s.world().has("brutalCombinationSecond"));
        assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
        assert!(s.press_skill(SkillKey::new(14, 5, 304), 1));
    }
}

#[test]
fn hollow_back_spends_the_two_contact_holds_independently() {
    // C01/C27, C02/C13 and C03/C19. The target owns the remaining
    // three timed dash writes after the actor has already moved on.
    let hits: &[(u32, &[f64], f64)] = &[
        (0, &[204.355, 434.101], 791.261),
        (0, &[197.334, 435.365], 787.410),
        (0, &[200.778, 433.704], 789.323),
        // UI0x01: all eight ordinary options checked in the native menu.
        (0, &[202.884, 440.5032], 789.2452),
        (1, &[204.886], 354.089),
        (1, &[200.781], 351.862),
        (2, &[199.489, 422.155], 784.400),
        (2, &[196.818, 432.229], 789.966),
    ];
    for &(vp, contacts, idle) in hits {
        observed(303, vp, "athollowbackcasting_body.ani", contacts, idle);
    }
    // MISS30/52A, MISS31/37 and MISS42. Repeating with a distant
    // target must not convert the whiff into a hit or a timed pause.
    for (vp, idle) in [
        (0, 695.523),
        (0, 701.991),
        (1, 342.284),
        (1, 338.644),
        (2, 701.046),
    ] {
        for x in [None, Some(1290.)] {
            let r = whiff(303, vp, x);
            assert_eq!(r.motions.len(), if vp == 1 { 2 } else { 3 });
            let elapsed = r.end[0].0 - r.begin[0].0;
            assert!(
                (elapsed - idle).abs() <= 10.,
                "{vp} miss {elapsed} vs {idle}"
            );
        }
    }
    // PRE62C with a target, then MISS54, PRE58 and PRE59 without one.
    after_release(
        303,
        0,
        "athollowbackcasting_body.ani",
        &[187.506, 406.983],
        754.886,
    );
    released_whiff(303, 0, false, 659.783);
    released_whiff(303, 0, false, 660.663);
    released_whiff(303, 0, true, 652.654);
}

#[test]
fn hollow_back_crosses_once_and_does_not_sweep_behind_the_caster() {
    for dir in [-1, 1] {
        for (vp, dx, jump) in [(0, 240., 205.616), (1, 360., 208.741), (2, 168., 207.421)] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 303), vp).unwrap();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = serde_json::json!([
                {"id":"behind","dx":-100,"mode":"lock"},
                {"id":"near","dx":40,"mode":"lock"},
                {"id":"far","dx":330,"mode":"lock"},
                {"id":"outside","dx":450,"mode":"lock"}
            ]);
            let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
            let p = s.world().actor().pose;
            s.play_to(185.);
            assert_eq!(s.world().actor().pose.x, p.x);
            let start = s.report().begin[0].0;
            while s.world().now() < 230. && s.world().actor().pose.x == p.x {
                s.advance(2.);
            }
            let elapsed = s.world().now() - start;
            assert!((elapsed - jump).abs() <= 10., "VP{vp} dash {elapsed}");
            let end = p.x + dx * f64::from(dir);
            assert_eq!(s.world().actor().pose.x, end);
            s.play_to(250.);
            let targets: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    dnf_sim::world::EventKind::Write { target, .. } => Some(target.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(
                targets,
                if vp == 1 {
                    vec!["near", "far"]
                } else {
                    vec!["near"]
                }
            );
            s.play_to(1000.);
            assert_eq!(s.world().actor().pose.x, end);
            assert_eq!(s.world().actor().pose.dir, if vp == 1 { dir } else { -dir });
        }
    }
}

#[test]
fn released_dash_moves_on_the_first_visible_crossing_in_both_directions() {
    // PRE58/59 and both independent PRE62C/65B live target crossings.
    for (dir, hit, observed) in [
        (1, false, 195.495),
        (-1, false, 185.899),
        (-1, true, 193.064),
        (1, true, 190.601),
    ] {
        let key = SkillKey::new(14, 5, 303);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        scene.options["dir"] = dir.into();
        if !hit {
            scene.options["targets"] = serde_json::json!([]);
        }
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
        s.advance(4100.);
        let start = s.world().now();
        let initial = s.world().actor().pose.x;
        assert!(s.press_skill(key, 0));
        s.advance(172.);
        assert_eq!(s.world().actor().pose.x, initial);
        while s.world().now() - start < 230. && s.world().actor().pose.x == initial {
            s.advance(4.);
        }
        let at = s.world().now() - start;
        assert!(
            (at - observed).abs() <= 10.,
            "released dash {at} vs {observed}"
        );
        assert_eq!(s.world().actor().pose.x, initial + f64::from(dir) * 240.);
    }
}

#[test]
fn released_brutal_vp_finisher_can_reach_beyond_the_first_punch() {
    // PRE58 has a late counter alone, but no visible bag or damage
    // number. Use its interval to check the timing of the second action.
    // Place the bag beyond the first box even after syncBodyX brings
    // it forward by 60. Only the larger final box can reach it.
    let key = SkillKey::new(14, 5, 311);
    let mut scene = Scenario::new(key, 1).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = serde_json::json!([{"mode":"lock","dx":550}]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
    s.advance(4100.);
    assert!(s.world().flag("infighterAggressive"));
    let before = s.report();
    let at = s.world().now();
    assert!(s.press_skill(key, 1));
    s.advance(1200.);
    let r = s.report();
    let contacts = &r.contacts[before.contacts.len()..];
    assert_eq!(contacts.len(), 1);
    assert_eq!(r.hits.len(), before.hits.len() + 1);
    assert!((contacts[0].0 - at - 489.834).abs() <= 10., "{contacts:?}");
    assert!((r.end.last().unwrap().0 - at - 907.956).abs() <= 10.);
}

#[test]
fn hollow_back_vp2_forward_restores_full_range_before_turning() {
    // MISS67x00t0, action 158. Right was down from -51.3746 ms to
    // +391.4515 ms. After the short leading walk the title crosses
    // 240 units in one frame, 208.34 ms after the first casting pose.
    // MISS42 and C19 cross 167.92 with no directional key.
    for (dir, key) in [(1, "right"), (-1, "left")] {
        for held in [true, false] {
            let skill = SkillKey::new(14, 5, 303);
            let mut scene = Scenario::new(skill, 2).unwrap();
            scene.inputs.clear();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = serde_json::json!([]);
            let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
            if held {
                assert!(s.input(key, true));
            }
            s.advance(51.3746);
            let x = s.world().actor().pose.x;
            let begin = s.world().now();
            assert!(s.press_skill(skill, 2));
            s.advance(180.);
            assert_eq!(s.world().actor().pose.x, x);
            while s.world().now() - begin < 240. && s.world().actor().pose.x == x {
                s.advance(4.);
            }
            let dt = s.world().now() - begin;
            let observed = if held { 208.34 } else { 200. };
            assert!((dt - observed).abs() <= 10., "{key} held={held} at {dt}");
            let crossed = x + f64::from(dir) * if held { 240. } else { 168. };
            assert!((s.world().actor().pose.x - crossed).abs() < 0.01);
            s.advance(391.4515 - dt);
            if held {
                s.input(key, false);
            }
            s.advance(500.);
            let report = s.report();
            assert!(report.contacts.is_empty() && report.hits.is_empty());
            assert_eq!(s.world().actor().pose.dir, -dir);
            assert!((s.world().actor().pose.x - crossed).abs() < 0.01);
            let end = report.end[0].0 - begin;
            let idle = if held { 694.620 } else { 701.046 };
            assert!((end - idle).abs() <= 10., "{key} held={held} idle {end}");
        }
    }
}

#[test]
fn gigantic_cannon_recovers_after_the_same_connected_punch_for_all_three_choices() {
    // The 855 ms source motion is common. The median of nine independent
    // first-contact to idle intervals (C03..C29) is 616.2061 ms. Check
    // both native menu runs separately. Their hits register the wave,
    // not the later HP loss from it.
    let key = SkillKey::new(14, 5, 305);
    for (vp, hit, idle) in [
        (0, 471.8339, 1086.6379), // C06
        (0, 470.8336, 1090.6610), // C18
        (0, 468.5230, 1084.6990), // UI0
        (0, 471.0563, 1085.4384), // UI0B
        (1, 474.3482, 1092.8153), // C03
        (1, 475.6181, 1091.8242), // C19
        (1, 475.6373, 1089.5933), // C27
        (1, 474.7371, 1093.9125), // C29
        (1, 475.8459, 1088.8599), // UI1
        (1, 470.3615, 1084.1266), // UI1B
        (1, 475.5257, 1090.3183), // UI1C
        (2, 472.9322, 1089.8118), // C03 first
        (2, 474.1095, 1091.6386), // C03 repeat
        (2, 477.1533, 1090.7283), // C28
    ] {
        let scene = Scenario::new(key, vp).unwrap();
        let mut session = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        session.play_to(session.scene().until);
        let report = session.report();
        let [(start, _)] = report.begin[..] else {
            panic!("missing start for VP{vp}");
        };
        let [(end, _, _)] = report.end[..] else {
            panic!("missing recovery for VP{vp}");
        };
        let [(born, 109128437)] = report.objects[..] else {
            panic!("missing shockwave for VP{vp}");
        };
        assert_eq!(report.contacts[0].0, born);
        assert!((born - start - hit).abs() <= 10., "VP{vp} contact {born}");
        assert!((end - start - idle).abs() <= 10., "VP{vp} idle {end}");
    }
}

#[test]
fn gigantic_cannon_returns_on_one_move_x_frame_in_both_directions() {
    // C06/C18/C28/UI0 and UI1C snap 144 screen pixels (60 units)
    // between two adjacent frames. C02, MISS15 and MISS74 do the
    // same on the separate, much earlier moveX of finish B.
    let key = SkillKey::new(14, 5, 305);
    for vp in 0..=2 {
        for hit in [true, false] {
            if vp == 1 && !hit {
                continue;
            }
            for dir in [-1, 1] {
                let mut scene = Scenario::new(key, vp).unwrap();
                scene.options["dir"] = dir.into();
                scene.options["targets"] = if hit {
                    serde_json::json!([{"dx":100,"mode":"lock"}])
                } else {
                    serde_json::json!([])
                };
                let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
                let x = s.world().actor().pose.x;
                s.play_to(570.);
                let before = s.world().actor().pose.x;
                let facing = f64::from(dir);
                assert_eq!((before - x) * facing, if vp == 1 { -20. } else { -60. });
                let mut changes = Vec::new();
                let mut last = before;
                while s.world().now() < 715. {
                    s.advance(4.);
                    let next = s.world().actor().pose.x;
                    if next != last {
                        changes.push((s.world().now(), (next - last) * facing));
                        last = next;
                    }
                }
                let [(at, 60.)] = changes[..] else {
                    panic!("VP{vp} hit={hit} dir={dir}: {changes:?}");
                };
                let expected = if hit { 180. } else { 30. };
                let report = s.report();
                let (start, _, rate) = report.motions.last().unwrap();
                assert!((at - start - expected / rate).abs() <= 4.);
                s.play_to(1170.);
                assert_eq!(s.world().actor().pose.x, last);
            }
        }
    }
}

#[test]
fn storm_fist_keeps_the_first_attack_box_open_between_resets() {
    // The first 29 active cels carry the same box. Cross the old
    // 94..120 ms gap and leave again before the next reset.
    for vp in 0..=1 {
        let key = SkillKey::new(14, 5, 308);
        let mut scene = Scenario::new(key, vp).unwrap();
        scene.options["targets"] =
            serde_json::json!([{"id":"crossing","x":1200,"y":255,"mode":"lock"}]);
        for (time, x) in [(100., 713), (108., 1200)] {
            let mut move_target = dnf_runtime::Input::new(time, "target", true);
            move_target.params = serde_json::json!({"id":"crossing","x":x,"y":255});
            scene.inputs.push(move_target);
        }
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        s.play_to(1600.);
        let report = s.report();
        let [(contact, _)] = report.contacts[..] else {
            panic!("VP{vp} {:?}", report.contacts);
        };
        assert!((100.0..=108.0).contains(&contact), "VP{vp} {contact}");
        assert_eq!(report.hits.len(), 1);
    }
}

#[test]
fn storm_fist_replays_independent_native_menu_choices() {
    // UI0 and UI1C. Count groups here, not HP writes. A final
    // count of two in UI1C still occupies a single timestamp.
    observed(
        308,
        0,
        "atstormfist_body.ani",
        &[
            31.9098, 133.3345, 236.5966, 341.0979, 447.8404, 553.2297, 659.2297, 764.2017,
            872.5681, 973.9076, 1125.5789,
        ],
        1416.0457,
    );
    observed(
        308,
        1,
        "atstormfist_body.ani",
        &[
            32.9095, 137.0837, 246.1589, 350.624, 457.2286, 565.8877, 673.7055, 775.1806, 877.6464,
            987.381, 1132.307,
        ],
        1423.3257,
    );
}

#[test]
fn storm_fist_final_contact_and_recovery_agree_with_repeated_centered_bags() {
    // UI0B, then CTR147x00/01 after switching the first five choices
    // back to ordinary in the native menu.
    for (contacts, idle) in [
        (
            [
                32.2361, 142.1952, 249.389, 352.6895, 457.156, 566.6056, 670.6509, 771.6609,
                881.9164, 993.1563, 1133.5124,
            ],
            1430.0849,
        ),
        (
            [
                38.0545, 141.8284, 249.7248, 354.3408, 458.9743, 565.2291, 673.5691, 775.7187,
                887.402, 989.0856, 1129.8539,
            ],
            1430.6167,
        ),
        (
            [
                36.8998, 144.1798, 249.1037, 349.6876, 462.1794, 569.1059, 675.6753, 776.7006,
                884.3064, 988.1553, 1132.4537,
            ],
            1426.5036,
        ),
    ] {
        observed(308, 0, "atstormfist_body.ani", &contacts, idle);
    }
}

#[test]
fn storm_fist_finisher_uses_the_same_clock_for_two_targets_in_a_pulse() {
    let key = SkillKey::new(14, 5, 308);
    for vp in 0..=1 {
        let mut recoveries = vec![];
        for count in 0..=2 {
            let mut scene = Scenario::new(key, vp).unwrap();
            let targets: Vec<_> = (0..count)
                .map(|i| serde_json::json!({"id":i.to_string(),"x":713+i*10,"y":255,"mode":"lock"}))
                .collect();
            scene.options["targets"] = targets.into();
            let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
            s.play_to(820.);
            // The second pose of the 9 x 60 ms source clip is the
            // first visually distinct kick. Compare against the first
            // occurrence of this same silhouette in 7142 footage.
            while let Some(t) = s.world().active() {
                if t.index == 1 && t.frame == 1 {
                    break;
                }
                s.advance(4.);
                assert!(s.world().now() < 1200.);
            }
            let kick = s.world().now();
            s.play_to(1660.);
            let r = s.report();
            assert_eq!(r.contacts.len(), count * 11);
            let idle = r.end[0].0 - r.begin[0].0;
            // Median first visible pose relative to state_enter.
            let offset = if count == 0 { 929.8055 } else { 1099.466 };
            assert!((kick - r.begin[0].0 - offset).abs() <= 10.);
            recoveries.push(idle);
        }
        assert_eq!(recoveries[1], recoveries[2]);
        assert!((recoveries[1] - recoveries[0] - 220.84).abs() <= 10.);
    }
}

#[test]
fn brutal_combination_closes_each_punch_with_its_last_attack_cel() {
    use dnf_sim::world::attack_bounds;
    let key = SkillKey::new(14, 5, 311);
    for released in [false, true] {
        for vp in 0..=2 {
            let mut scene = Scenario::new(key, vp).unwrap();
            scene.inputs.clear();
            let mut s = Session::new(MEDIA.clone(), scene).unwrap();
            if released {
                assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
                s.advance(4100.);
            }
            assert_eq!(s.world().flag("infighterAggressive"), released);
            let before = s.report().contacts.len();
            assert!(s.press_skill(key, vp));
            let mut covered = [false; 3];
            while let Some(t) = s.world().active() {
                if let Some(strike) = t.strike()
                    && t.elapsed >= strike.open
                    && let Some(frame) = t.motion.clock.frames.get(t.frame as usize)
                {
                    assert_eq!(
                        attack_bounds(t).len(),
                        frame.attack_boxes.len(),
                        "released {released} VP{vp} stage {} frame {}",
                        t.index,
                        t.frame
                    );
                    covered[t.index] |= !frame.attack_boxes.is_empty();
                }
                s.advance(4.);
            }
            let punches = 3 - vp as usize;
            assert_eq!(covered, std::array::from_fn(|n| n < punches));
            assert_eq!(s.report().contacts.len() - before, punches);
        }
    }
}

#[test]
fn brutal_vp1_can_touch_a_late_target_but_not_after_cel_five() {
    // At 138.36776%, f2..5 carry the first punch, including the
    // syncBodyX step. A crossing on f4 can hit. One on f6 cannot.
    for (at, expected) in [(172., 1), (228., 0)] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 311), 1).unwrap();
        scene.options["targets"] =
            serde_json::json!([{"id":"crossing","x":1200,"y":255,"mode":"lock"}]);
        for (time, x) in [(at, 773), (at + 12., 1200)] {
            let mut input = dnf_runtime::Input::new(time, "target", true);
            input.params = serde_json::json!({"id":"crossing","x":x,"y":255});
            scene.inputs.push(input);
        }
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        s.play_to(1250.);
        let r = s.report();
        assert_eq!(r.contacts.len(), expected, "at {at} {:?}", r.contacts);
        assert_eq!(r.hits.len(), expected);
        if expected > 0 {
            assert!((at..=at + 12.).contains(&r.contacts[0].0));
        }
    }
}

#[test]
fn brutal_vp1_step_can_stop_on_a_new_contact_without_repeating_the_first_one() {
    // UI3x01 and UI6Lx00/01 each add one stop to the step.
    // EMPTY175 repeats the step contact without a training bag.
    // Probe those intersections with explicit targets, without assigning
    // HP writes to the unidentified room collider in the native sample.
    for near in [false, true] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 311), 1).unwrap();
        let mut targets = vec![serde_json::json!({"id":"step","dx":390,"mode":"lock"})];
        if near {
            targets.push(serde_json::json!({"id":"near","dx":100,"mode":"lock"}));
        }
        scene.options["targets"] = targets.into();
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        s.play_to(1300.);
        let r = s.report();
        let samples: &[(&[f64], f64)] = if near {
            &[
                (&[75.4053, 177.6993, 630.5179], 1064.9848),
                (&[72.6436, 170.4616, 630.3122], 1064.0678),
                (&[75.4402, 176.4902, 625.7813], 1063.8052),
            ]
        } else {
            &[(&[113.6246], 920.5766)]
        };
        for &(times, idle) in samples {
            assert_eq!(r.contacts.len(), times.len(), "{:?}", r.contacts);
            for ((at, _), expected) in r.contacts.iter().zip(times) {
                assert!((at - expected).abs() <= 10., "{:?}", r.contacts);
            }
            assert!((r.end[0].0 - idle).abs() <= 10., "{:?}", r.end);
        }
    }
}

#[test]
fn brutal_vp1_finish_uses_the_eleven_rounded_frame_delays() {
    // UI6LL x167, UI6 x1441, EMPTY176 x1441. UI6 increments the
    // counter by two per group. Verify the two times here. This
    // comparison does not assign the room object a damage value.
    for (contacts, idle) in [
        ([75.2569, 567.9623], 1000.5942),
        ([75.9682, 566.6650], 1005.0817),
        ([75.0504, 561.0439], 996.5319),
        ([70.4978, 562.0959], 994.8300),
        ([77.6416, 560.3932], 1001.3428),
    ] {
        observed(311, 1, "atbrutalcombination2_body.ani", &contacts, idle);
    }
}
