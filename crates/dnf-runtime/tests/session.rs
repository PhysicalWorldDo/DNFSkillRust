use dnf_runtime::{Media, Scenario, Session};
use std::sync::{Arc, OnceLock};

fn start(k: &str, v: u32) -> Session {
    static DATA: OnceLock<Arc<Media>> = OnceLock::new();
    let media = DATA.get_or_init(|| Arc::new(Media::embedded().unwrap()));
    Session::new(media.clone(), Scenario::new(k.parse().unwrap(), v).unwrap()).unwrap()
}

#[test]
fn observed_derived_actives_replay_the_primary_without_creating_an_extra_button() {
    let catalog = dnf_catalog::six_profession_catalog();
    let mut tested = 0;
    for skill in catalog.skills().filter(|s| s.is_linked_active()) {
        let key = skill.key();
        let primary = key.profession().skill(skill.controls().primary.unwrap());
        // The plain ring calls Kuruta with VP2. Compare that same
        // member option to the direct cast, including every contact.
        let option = if key == dnf_catalog::SkillKey::new(3, 2, 311) { 2 } else { 0 };
        let mut observed = start(&key.to_string(), option);
        assert!(!observed.select(key, 0));
        assert!(!observed.press_skill(key, 0));
        assert!(observed.report().costs.is_empty());
        assert!(observed.report().begin.is_empty());
        observed.replay();
        let variant = skill.demonstration_variant(catalog.find(primary).unwrap());
        let mut direct = start(&primary.to_string(), variant);
        // A member demonstration can extend past the ring's default
        // preview. Compare all events through the same simulation time.
        direct.play_to(observed.scene().until);
        let actual = observed.report();
        let expected = direct.report();
        assert!(actual.refused.is_empty(), "{key} {:?}", actual.refused);
        assert_eq!(actual.begin.len(), 1, "{key}");
        assert_eq!(actual.begin[0].1, primary.id, "{key}");
        assert_eq!(actual.begin, expected.begin, "{key}");
        assert_eq!(actual.end, expected.end, "{key}");
        assert_eq!(actual.costs, expected.costs, "{key}");
        assert_eq!(actual.motions, expected.motions, "{key}");
        assert_eq!(actual.contacts, expected.contacts, "{key}");
        assert_eq!(actual.objects, expected.objects, "{key}");
        tested += 1;
    }
    assert!(tested > 0, "no derived active exercised");
}

#[test]
fn impact_smash_observation_replays_only_the_verified_smash_pair() {
    let passive = dnf_catalog::SkillKey::new(13, 1, 50);
    if dnf_catalog::six_profession_catalog()
        .find(passive)
        .is_none_or(|s| s.manifest.get("live_passive").is_none())
    {
        eprintln!("SKIP no paired passive in this catalog batch");
        return;
    }
    let mut observed = start("13:1:50", 0);
    let mut direct = start("13:1:48", 0);
    assert!(!observed.press_skill(passive, 0));
    observed.replay();
    direct.replay();
    let demo = observed.report();
    let active = direct.report();
    assert!(demo.refused.is_empty(), "{:?}", demo.refused);
    assert_eq!(demo.key, passive.to_string());
    assert_eq!(observed.world().selection().key, passive);
    assert!(matches!(demo.begin.as_slice(), [(_, 2), (_, 48)]));
    assert_eq!(demo.begin, active.begin);
    assert_eq!(demo.end, active.end);
    assert_eq!(demo.costs, active.costs);
    assert_eq!(demo.motions, active.motions);
    assert_eq!(demo.contacts, active.contacts);
    assert_eq!(demo.end[0].2, "follow");
    assert_eq!(demo.end[1].2, "complete");

    let run = |scene| Session::new(observed.media().clone(), scene).unwrap();
    // The alternative Smash route uses a different lead. It is not the
    // variant recorded by this passive, even when the lead itself is valid.
    let mut follow_only = observed.scene().clone();
    follow_only.inputs.retain(|i| i.key != "lead");
    for other in [false, true] {
        let mut trial = run(follow_only.clone());
        if other {
            assert!(trial.press_skill(passive.profession().skill(41), 0));
            trial.input("A", false);
        }
        trial.play_to(follow_only.until);
        let report = trial.report();
        assert_eq!(report.begin.len(), usize::from(other));
        assert_eq!(report.refused.last().unwrap().1, "missingLead");
    }
    for id in [48, 50] {
        let mut scene = observed.scene().clone();
        scene.options["passives"][id.to_string()] = 0.into();
        let mut trial = run(scene);
        trial.replay();
        let report = trial.report();
        assert!(matches!(report.begin.as_slice(), [(_, 2)]));
        assert_eq!(report.refused.last().unwrap().1, "preset");
    }
}

#[test]
fn ordinary_passive_cannot_borrow_a_pair_of_inputs() {
    let mut ordinary = start("13:1:55", 0);
    ordinary.replay();
    assert!(matches!(ordinary.report().begin.as_slice(), [(_, 2)]));
    let mut scene = ordinary.scene().clone();
    scene.inputs = Scenario::new("13:1:48".parse().unwrap(), 0).unwrap().inputs;
    let mut borrowed = Session::new(ordinary.media().clone(), scene).unwrap();
    borrowed.replay();
    assert!(borrowed.report().begin.is_empty());
}

#[test]
fn observed_combinations_use_two_real_bar_presses_and_refuse_the_wrong_lead() {
    for (key, variant, lead, end) in [
        ("4:2:56", 0, 2, "follow"),
        ("4:2:56", 1, 3, "follow"),
        ("1:4:62", 0, 105, "follow"),
        ("3:3:319", 0, 397, "complete"),
    ] {
        let mut s = start(key, variant);
        let next = s.scene().key;
        assert!(
            !s.press_skill(next, variant),
            "unexpected solo trigger {key}"
        );
        assert!(s.report().begin.is_empty());
        assert!(s.report().costs.is_empty());
        s.replay();
        let report = s.report();
        assert!(report.refused.is_empty(), "{key} {:?}", report.refused);
        assert_eq!(report.begin.len(), 2);
        assert_eq!(report.begin[0].1, lead);
        assert_eq!(report.begin[1].1, next.id);
        assert_eq!(report.end[0].2, end);
        assert_eq!(report.end[1].2, "complete");
        let at = s.scene().inputs[2].time;
        s.reset();
        assert!(s.press_skill(next.profession().skill(lead), 0));
        s.input("A", false);
        s.advance(at);
        s.drain_events();
        assert!(
            s.press_skill(next, variant),
            "{key} did not accept its lead"
        );
        s.input("A", false);
        s.advance(3500.);
        assert_eq!(s.report().begin.len(), 1);
        assert_eq!(s.report().end.last().unwrap().2, "complete");
        if key == "4:2:56" {
            s.reset();
            let other = if lead == 2 { 3 } else { 2 };
            assert!(s.press_skill(next.profession().skill(other), 0));
            s.input("A", false);
            s.advance(at);
            assert!(!s.press_skill(next, variant));
            assert_eq!(s.report().begin.len(), 1);
        }
    }
}

#[test]
fn sword_ghost_leaves_the_rest_pose_only_while_the_rear_partner_is_visible() {
    let source = start("0:5:284", 0);
    for (id, idle, visible) in [
        (284, 1709, false),
        (284, 1710, true),
        (284, 8559, true),
        (284, 8560, false),
        (337, 8560 + 1710, true),
    ] {
        for dir in [-1, 1] {
            let mut scene = Scenario::new(format!("0:5:{id}").parse().unwrap(), 0).unwrap();
            scene.options = serde_json::json!({"targets": [],"dir":dir,"idleMs":idle});
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            assert!(s.input("A", true));
            let layers = |s: &Session| {
                s.world()
                    .effects()
                    .iter()
                    .filter(|e| {
                        e.track
                            .motion
                            .clock
                            .path
                            .contains("bladespirit_2nd/disappear")
                    })
                    .map(|e| (e.depth, e.track.pose, e.track.rate))
                    .collect::<Vec<_>>()
            };
            assert!(layers(&s).is_empty());
            s.advance(39.);
            let fx = layers(&s);
            assert_eq!(fx.len(), if visible { 2 } else { 0 }, "{id} {idle}");
            for (depth, pose, rate) in fx {
                let face = if id == 337 { -dir } else { dir };
                assert_eq!(pose.dir, face);
                assert_eq!(pose.x, 613. - 23. * face as f64);
                assert_eq!(pose.y, 255. + depth as f64);
                assert_eq!(rate, 1.);
            }
        }
    }
}

#[test]
fn unrelated_shortcuts_cannot_add_a_second_draw_slash_or_steal_its_hold() {
    let mut s = start("0:1:9", 0);
    assert!(s.input("A", true));
    s.advance(39.);
    let previous_speed = s.world().actor().speed;
    assert!(!s.press_skill("0:1:46".parse().unwrap(), 0));
    assert_eq!(s.world().selection().key.id, 9);
    assert_eq!(s.world().actor().speed, previous_speed);
    assert_eq!(s.world().active().unwrap().value("extra"), 0.);
    assert!(s.world().held("A"));
    s.input("A", false);
    assert!(s.press_skill("0:1:9".parse().unwrap(), 0));
    assert_eq!(s.world().active().unwrap().value("extra"), 1.);
}

#[test]
fn slayer_jump_enters_descent_and_lands_before_returning_to_idle() {
    for branch in 1..=5 {
        let mut s = start(&format!("0:{branch}:16"), 0);
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.advance(200.);
        let rising = s.world().active().unwrap();
        assert!(rising.frame < 8 && rising.pose.z > 0.);
        s.advance(390.);
        let falling = s.world().active().unwrap();
        assert!((8..=14).contains(&falling.frame) && falling.pose.z > 0.);
        s.advance(430.);
        let landed = s.world().active().unwrap();
        assert_eq!((landed.frame, landed.pose.z), (15, 0.));
        s.advance(90.);
        assert!(s.world().active().is_none());
    }
}

#[test]
fn the_fighter_can_jump_before_choosing_her_air_skill() {
    let mut s = start("1:2:1", 0);
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(195.);
    assert!(s.world().actor().pose.z > 0.);
    assert!(s.press_skill("1:2:17".parse().unwrap(), 0));
    assert_eq!(s.world().active().unwrap().skill(), 17);
}

#[test]
fn a_running_basic_attack_uses_the_dash_attack_for_every_profession() {
    for key in ["0:1:9", "0:2:60", "0:3:103", "0:4:21", "0:5:284", "1:2:1"] {
        let mut s = start(key, 0);
        s.input("right", true);
        s.input("right", false);
        s.input("right", true);
        s.advance(39.);
        assert!(s.input("X", true), "{key}");
        let t = s.world().active().unwrap();
        assert!(
            t.motion.clock.path.ends_with("/dashattack.ani"),
            "{key} {}",
            t.motion.clock.path
        );
        assert!(t.table.is_some(), "{key}");
    }
}

#[test]
fn running_attacks_accept_a_different_shortcut_for_their_follow_up() {
    for (key, id) in [
        ("0:1:9", 11),
        ("0:2:60", 11),
        ("0:3:103", 11),
        ("0:4:21", 11),
        ("1:2:1", 84),
    ] {
        let mut s = start(key, 0);
        s.input("right", true);
        s.input("right", false);
        s.input("right", true);
        s.advance(39.);
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(39.);
        let next = s.world().selection().key.profession().skill(id);
        assert!(s.press_skill(next, 0), "{key} -> {id}");
        s.input("A", false);
        for _ in 0..60 {
            if s.world().active().is_some_and(|a| a.skill() == id) {
                break;
            }
            s.advance(19.5);
        }
        assert_eq!(s.world().active().map(|a| a.skill()), Some(id), "{key}");
    }
}

#[test]
fn striker_can_choose_pursuit_after_the_dash_cancel_marker() {
    let mut s = start("1:2:1", 0);
    s.input("right", true);
    s.input("right", false);
    s.input("right", true);
    s.advance(39.);
    assert!(s.input("X", true));
    s.input("X", false);
    let cancel = s
        .world()
        .active()
        .unwrap()
        .motion
        .markers
        .iter()
        .find(|m| m.tag.ends_with("cancle"))
        .unwrap()
        .frame;
    while s.world().active().is_some_and(|a| a.frame < cancel) {
        s.advance(19.5);
    }
    assert!(s.world().active().is_some_and(|a| a.frame == cancel));
    assert!(s.press_skill("1:2:84".parse().unwrap(), 0));
    s.input("A", false);
    s.advance(39.);
    assert_eq!(s.world().active().map(|a| a.skill()), Some(84));
}

#[test]
fn guard_payment_uses_contact_and_the_weapon_adjusts_cooldown() {
    for (key, cd) in [("0:2:1", 2000.), ("0:1:1", 1800.)] {
        let mut s = start(key, 0);
        s.input("A", true);
        assert_eq!(s.world().actor().mp, 10_000);
        assert_eq!(s.world().active().unwrap().rate, 1.);
        assert_eq!(s.world().cooldown(1), cd);
        s.advance(130.);
        s.input("shift", true);
        assert_eq!(s.world().actor().mp, 9997);
        assert_eq!(s.world().actor().hp, 9700);
        s.advance(220.);
        s.input("A", false);
        s.advance(100.);
        assert!(s.world().active().is_some());
        s.advance(78.);
        assert!(s.world().active().is_none());
        assert!(!s.input("A", true));
        assert_eq!(s.world().actor().mp, 9997);
        assert_eq!(s.report().end[0].0, 502.125);
    }
}

#[test]
fn guard_tap_observes_the_minimum_stance_and_a_hold_extends_it() {
    for key in ["0:1:1", "0:3:1"] {
        let mut s = start(key, 0);
        assert!(s.input("A", true));
        s.advance(39.);
        s.input("A", false);
        s.advance(448.5);
        assert_eq!(s.world().active().map(|t| t.skill()), Some(1));
        assert!(s.report().end.is_empty());
        s.advance(19.5);
        let report = s.report();
        assert_eq!(report.end[0].0, 502.125);
        assert!(report.voices.contains(&(502.125, "SWD_GUARD_END".into())));
        assert_eq!(s.world().actor().mp, 10_000);

        s.reset();
        assert!(s.input("A", true));
        s.advance(780.);
        assert_eq!(s.world().active().map(|t| t.skill()), Some(1));
        s.input("A", false);
        s.advance(19.5);
        assert!(s.world().active().is_none());
        assert_eq!(s.report().end[0].0, 784.875);
    }
}

#[test]
fn switching_skills_keeps_buffs_resources_and_timers_in_the_same_world() {
    let mut s = start("0:2:175", 0);
    s.input("A", true);
    s.input("A", false);
    s.advance(450.);
    assert!(s.world().has("leap"));
    assert!(!s.select("0:5:169".parse().unwrap(), 0));
    assert!(s.select("0:2:169".parse().unwrap(), 0));
    s.input("A", true);
    s.input("A", false);
    s.advance(500.);
    assert!((s.world().actor().pose.x - 438.).abs() <= 2.);
    assert!(s.world().has("leap"));
    assert_eq!(s.world().actor().mp, 9986);
    assert!(s.world().cooldown(175) > 4000.);
    s.reset();
    assert_eq!(s.world().actor().mp, 10000);
    assert_eq!(s.world().cooldown(175), 0.);
    assert!(!s.world().has("leap"));
}

#[test]
fn slayer_backstep_uses_the_airborne_pose_then_lands_without_swinging() {
    for (branch, distance) in [(1, 153.), (2, 175.), (3, 190.), (4, 153.), (5, 167.)] {
        let mut s = start(&format!("0:{branch}:169"), 0);
        s.play_to(195.);
        let t = s.world().active().unwrap();
        assert!(t.motion.clock.path.ends_with("/jump.ani"));
        assert_eq!((t.frame, t.rate), (14, 1.));
        assert!((t.pose.z - 31.).abs() <= 2.);
        assert!((613. - t.pose.x - distance * 0.48).abs() <= 3.);
        s.play_to(409.5);
        assert_eq!(s.world().active().unwrap().frame, 15);
        assert_eq!(s.world().actor().pose.z, 0.);
        s.play_to(450.);
        assert!(s.world().active().is_none());
        assert!((613. - s.world().actor().pose.x - distance).abs() <= 2.);
        assert!(s.report().hits.is_empty());
        assert!(s.report().voices.iter().any(|(_, v)| v == "SM_BACKSTEP"));
    }
    for (k, mp) in [("0:2:169", 9999), ("0:4:169", 10000)] {
        let mut s = start(k, 0);
        s.replay();
        assert!((410.0..=430.0).contains(&s.report().end[0].0));
        assert_eq!(s.world().actor().mp, mp);
    }
}

#[test]
fn slayer_fork_holds_the_stabbing_pose_until_impact_then_recovers() {
    let base = start("0:1:16", 0);
    for (height, dir, wave) in [(179., 1., true), (179., -1., true), (49., 1., false)] {
        let mut scene = base.scene().clone();
        scene.options = serde_json::json!({"x":658., "z":height, "dir":dir, "targets":[]});
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        assert!(s.input("A", true));
        s.input("A", false);
        s.advance(195.);
        let t = s.world().active().unwrap();
        assert!(t.motion.clock.path.ends_with("/ashenfork.ani"));
        assert_eq!((t.frame, t.pose.x, t.pose.z), (5, 658., height));
        s.advance(78.);
        if wave {
            let t = s.world().active().unwrap();
            assert_eq!(t.frame, 5);
            assert!((t.pose.z - 73.).abs() < 10.);
            assert!((t.pose.x - 658. - dir * 55.).abs() < 6.);
        }
        s.advance(78.);
        let t = s.world().active().unwrap();
        assert_eq!((t.stage.motion.as_str(), t.frame, t.pose.z), ("sit", 0, 0.));
        assert_eq!(s.report().objects.len(), usize::from(wave));
        if wave {
            assert!((t.pose.x - 658. - dir * 96.).abs() <= 2.);
            assert_eq!(s.report().objects[0].1, 20016);
            assert!((320.0..=340.0).contains(&s.report().objects[0].0));
        }
        s.advance(160.);
        assert!(s.world().active().is_none());
    }
}

#[test]
fn slayer_jump_x_reenters_the_same_swing_after_recovery() {
    let base = start("0:3:17", 0);
    for (times, count) in [
        (&[174., 384., 622.][..], 3),
        (&[159., 395., 607.][..], 3),
        (&[165., 266., 375., 465.][..], 2),
        (&[26., 202., 400., 600., 825.][..], 4),
        (&[156.][..], 1),
    ] {
        let mut scene = base.scene().clone();
        scene.options["targets"] = serde_json::json!([]);
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        s.input("jump", true);
        s.input("jump", false);
        let mut prev = 0.;
        for &time in times {
            s.advance(time - prev);
            assert!(s.input("X", true), "{times:?} at {time}");
            s.input("X", false);
            prev = time;
        }
        s.advance(1200. - prev);
        let r = s.report();
        let swings: Vec<_> = r
            .motions
            .iter()
            .filter(|m| m.1.contains("jumpattack"))
            .collect();
        assert_eq!(swings.len(), count, "{times:?} {:?}", r.motions);
        assert!(swings.iter().all(|m| m.1.ends_with("/jumpattack.ani")));
        assert!((swings[0].2 - 1.733).abs() < 0.001);
        assert!(swings[1..].iter().all(|m| (m.2 - 1.695).abs() < 0.001));
        assert_eq!(r.costs.len(), usize::from(count > 1));
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(
            s.world().active().is_none() && s.world().actor().pose.z == 0.,
            "{times:?} {:?} {:?}",
            r.motions,
            s.world()
                .active()
                .map(|t| (t.frame, t.pose.z, t.elapsed, t.value("flightMs")))
        );
    }
}

#[test]
fn slayer_air_slash_releases_into_the_current_jump_phase_and_consumes_extra_presses() {
    let base = start("0:3:17", 0);
    let mut scene = base.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.input("jump", true);
    s.input("jump", false);
    s.advance(156.);
    assert!(s.input("A", true));
    s.input("A", false);
    s.advance(234.);
    let t = s.world().active().unwrap();
    assert_eq!(t.stage.motion, "jump");
    assert!(t.frame < 8 && t.pose.z > 0.);
    s.advance(195.);
    let t = s.world().active().unwrap();
    assert!((8..=14).contains(&t.frame) && t.pose.z > 0.);
    assert!(s.input("A", true));
    s.input("A", false);
    s.advance(700.);
    assert!(s.report().refused.is_empty());
    assert_eq!(s.report().costs.len(), 1);
}

#[test]
fn slayer_air_slash_demo_includes_followups_on_every_branch() {
    for branch in 1..=5 {
        for variant in 0..=1 {
            let mut s = start(&format!("0:{branch}:17"), variant);
            assert_eq!(
                s.scene()
                    .inputs
                    .iter()
                    .filter(|i| i.down && i.key == "X")
                    .count(),
                3
            );
            s.replay();
            let r = s.report();
            assert!(
                r.missing.is_empty() && r.refused.is_empty(),
                "{branch} {variant} {:?} {:?}",
                r.missing,
                r.refused
            );
            let body = match branch {
                2 => "/newghoststepjumpattackbody.ani",
                5 => "/jump_body.ani",
                _ => "/jumpattack.ani",
            };
            assert_eq!(
                r.motions.iter().filter(|m| m.1.ends_with(body)).count(),
                3,
                "{branch} {variant} {:?}",
                r.motions
            );
            let layers = r
                .effects
                .iter()
                .filter(|e| e.1.ends_with("/jumpchainattacknormal_upper_effect.ani"))
                .count();
            assert_eq!(
                layers,
                match branch {
                    2 => 0,
                    5 => 3,
                    _ => 2,
                },
                "{branch} {variant} {:?}",
                r.effects
            );
            assert_eq!(s.world().actor().pose.z, 0.);
        }
    }
}

#[test]
fn slayer_fork_hit_freezes_the_dive_and_owns_both_shockwave_layers() {
    let base = start("0:1:16", 0);
    let mut scene = base.scene().clone();
    scene.options = serde_json::json!({"x":658, "z":179, "targets":[{"dx":55,"mode":"lock"}]});
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    assert!(s.input("A", true));
    s.input("A", false);
    s.advance(1053.);
    let r = s.report();
    assert_eq!(r.hits.len(), 2, "{:?}", r.hits);
    assert!(r.hits[0].0 < 12. && (380.0..=405.0).contains(&r.hits[1].0));
    assert!((380.0..=400.0).contains(&r.objects[0].0));
    assert_eq!(r.removals.len(), 1);
    assert!(
        r.effects
            .iter()
            .any(|(ms, p)| p.contains("jumpattackhold") && (252.0..=274.0).contains(ms))
    );
    assert!(
        r.releases
            .iter()
            .any(|(ms, p)| p.contains("jumpattackhold") && (380.0..=400.0).contains(ms))
    );
    for layer in ["ashenforksubdust", "ashenforksubflash"] {
        assert!(
            r.effects.iter().any(|e| e.1.contains(layer)),
            "{:?}",
            r.effects
        );
        assert!(
            r.releases.iter().any(|e| e.1.contains(layer)),
            "{:?}",
            r.releases
        );
    }
    assert!(r.missing.is_empty());
}

#[test]
fn slayer_air_slash_taps_and_hold_end_with_a_continuous_fall() {
    for (follow, count) in [("tap", 1), ("hold", 1), ("double", 2), ("triple", 3)] {
        let mut s = start("0:3:17", 0);
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.advance(195.);
        assert!(s.input("A", true));
        if follow != "hold" {
            s.input("A", false);
        }
        s.advance(312.);
        for _ in 1..count {
            assert!(s.input("A", true));
            s.input("A", false);
            s.advance(312.);
        }
        let mut last = s.world().actor().pose.z;
        let mut landed = false;
        for _ in 0..65 {
            s.advance(19.5);
            let z = s.world().actor().pose.z;
            assert!((z - last).abs() < 20., "{follow}: {last} to {z}");
            last = z;
            if let Some(t) = s.world().active() {
                landed |= t.stage.motion == "jump" && t.frame == 15 && z == 0.;
            }
        }
        assert!(landed && s.world().active().is_none());
        assert_eq!(s.world().actor().pose.x, 613.);
        let report = s.report();
        let attacks: Vec<_> = report
            .motions
            .iter()
            .filter(|(_, p, _)| p.contains("jumpattack"))
            .collect();
        assert_eq!(attacks.len(), count, "{follow}");
        assert!(report.missing.is_empty() && report.refused.is_empty());
    }
}

#[test]
fn calibrated_first_contacts_use_animation_boxes_and_real_frame_durations() {
    for (key, hit, end, x) in [
        ("1:2:1", 63.375, 458.25, 625.),
        ("1:2:46", 43.875, 394.875, 643.),
        ("0:1:46", 63.375, 399.75, 645.),
        ("0:5:8", 107.25, 409.5, 813.),
    ] {
        let mut s = start(key, 0);
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), 1, "{key} {r:?}");
        assert_eq!(
            (r.hits[0].0, r.end[0].0, s.world().actor().pose.x),
            (hit, end, x),
            "{key}"
        );
    }
}

#[test]
fn frame_notifications_spawn_branch_specific_projectiles_and_periodic_writes() {
    for (key, id, when, n) in [
        ("0:2:20", 20001, 73.125, 1),
        ("0:4:20", 38008, 78., 2),
        ("0:3:64", 109057296, 195., 14),
    ] {
        let mut session = start(key, 0);
        session.replay();
        let r = session.report();
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [id],
            "{key}"
        );
        assert_eq!(r.hits.len(), n, "{key} {:?}", r.hits);
        assert_eq!(r.hits[0].0, when, "{key}");
        if n > 1 {
            assert_eq!(r.hits[1].0, 507.);
        }
    }
}

#[test]
fn gore_cross_hits_on_the_first_object_update_and_still_spawns_on_a_miss() {
    for (key, object, attack, at, empty_at) in [
        ("0:1:64", 20028, "finish", 492.375, 365.625),
        ("0:3:64", 109057296, "finish_bs_n", 190.125, 190.125),
    ] {
        let source = start(key, 0);
        for dir in [-1, 1] {
            for hit in [true, false] {
                let mut scene = source.scene().clone();
                scene.options["dir"] = dir.into();
                scene.options["targets"] = if hit {
                    serde_json::json!([{"dx": 100, "mode": "lock"}])
                } else {
                    serde_json::json!([])
                };
                let mut s = Session::new(source.media().clone(), scene).unwrap();
                s.replay();
                let r = s.report();
                let spawn = if hit { at } else { empty_at };
                assert_eq!(r.objects, [(spawn, object)]);
                assert!(s.world().objects().is_empty());
                if !hit {
                    assert!(r.contacts.is_empty() && r.hits.is_empty());
                    continue;
                }
                let contacts: Vec<_> = r.contacts.iter().map(|e| e.0).collect();
                if object == 20028 {
                    assert_eq!(contacts, [63.375, 277.875, 497.25]);
                } else {
                    assert_eq!(contacts, [195.]);
                }
                let wave: Vec<_> = r.hits.iter().filter(|e| e.2 == attack).collect();
                assert_eq!(wave.len(), 1);
                assert_eq!(wave[0].0, spawn + 4.875);
            }
        }
    }
}

#[test]
fn an_unused_guard_or_a_back_attack_does_not_collect_the_deferred_cost() {
    for behind in [false, true] {
        let mut session = start("0:2:1", 0);
        session.input("A", true);
        session.advance(130.);
        if behind {
            session.input("down", true);
            session.input("shift", true);
        }
        session.input("A", false);
        session.advance(300.);
        assert_eq!(session.world().actor().mp, 10000);
        assert_eq!(
            session.world().actor().hp,
            if behind { 9500 } else { 10000 }
        );
    }
}

#[test]
fn conditional_groups_use_the_current_branch_and_allow_disabling_a_passive() {
    for (key, variant, attacks) in [
        ("0:2:5", 0, vec!["awakeattack", "awakedrive"]),
        ("0:2:6", 1, vec!["attack"]),
        ("0:3:17", 1, vec!["jump_attack", "attack2", "attack2"]),
        ("0:5:17", 1, vec!["jump_attack", "attack1", "attack1"]),
        (
            "0:2:77",
            0,
            vec!["awakeattack1", "awakeattack2", "awakeattack3"],
        ),
        ("0:1:11", 0, vec!["attack1"]),
    ] {
        let mut session = start(key, variant);
        session.replay();
        let r = session.report();
        assert_eq!(
            r.hits.iter().map(|e| e.2.as_str()).collect::<Vec<_>>(),
            attacks,
            "{key} v{variant} {r:?}"
        );
    }
}

#[test]
fn prepared_stances_change_basic_attacks_and_independent_objects() {
    for (key, writes) in [
        ("0:2:174", 12),
        ("0:4:174", 8),
        ("0:5:174", 4),
        ("0:3:25", 30),
    ] {
        let mut s = start(key, 0);
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), writes, "{key} {:?}", r.hits);
        assert_eq!(r.begin.iter().filter(|e| e.1 == 174).count(), 3);
    }
}

#[test]
fn escape_requires_a_cancel_or_hurt_state_and_uses_the_hurt_cooldown() {
    for branch in 1..=5 {
        let mut s = start(&format!("0:{branch}:170"), 0);
        s.play_to(900.);
        assert_eq!(s.world().actor().pose.x, 413.);
        assert_eq!(s.report().end[0].2, "escape");
        assert!(s.world().cooldown(170) > 29_000.);
    }
}

#[test]
fn locked_target_enters_the_failed_grab_burst_on_the_next_actor_update() {
    for (key, first, object, damage) in [
        ("0:1:31", 107.25, 20049, "boom1fail"),
        ("0:3:31", 92.625, 109061693, "boom2fail"),
    ] {
        let source = start(key, 0);
        for dir in [-1, 1] {
            let mut scene = source.scene().clone();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = serde_json::json!([{"dx": 100, "mode": "lock"}]);
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            s.replay();
            let r = s.report();
            let hold = first + 4.875;
            assert_eq!(r.motions[1].0, hold);
            assert_eq!(r.objects, [(hold + 507., object)]);
            assert_eq!(r.contacts.len(), 2);
            assert_eq!(r.contacts[0].0, first);
            assert_eq!(r.contacts[1].0, hold + 511.875);
            let direct: Vec<_> = r.hits.iter().filter(|e| e.2 != "bleed").collect();
            assert_eq!(direct.len(), 1);
            assert_eq!(direct[0].2, damage);
            assert_eq!(r.end[0].0, hold + 901.875);

            s.reset();
            s.play_to(300.);
            assert!(s.input("interrupt", true));
            s.advance(1000.);
            assert!(s.report().objects.is_empty());
        }
    }
}

#[test]
fn vane_slash_cannot_start_a_wheel_from_an_empty_room_or_a_fixed_target() {
    for (key, end) in [("0:1:58", 394.875), ("0:3:58", 453.375)] {
        let source = start(key, 0);
        for dir in [-1, 1] {
            for hit in [true, false] {
                let mut scene = source.scene().clone();
                scene.options["dir"] = dir.into();
                scene.options["targets"] = if hit {
                    serde_json::json!([{"dx": 100, "mode": "lock"}])
                } else {
                    serde_json::json!([])
                };
                let mut s = Session::new(source.media().clone(), scene).unwrap();
                s.replay();
                let r = s.report();
                assert_eq!(r.motions.len(), 1);
                assert_eq!(r.contacts.len(), usize::from(hit));
                if hit {
                    assert_eq!(r.contacts[0].0, 107.25);
                }
                assert!(r.hits.is_empty() && r.objects.is_empty());
                assert_eq!(r.end[0].0, if hit { end } else { 331.5 });
            }
        }
    }
}

#[test]
fn grab_controllers_distinguish_free_targets_and_non_grabbable_targets() {
    for (k, hits) in [
        ("0:1:31", vec!["grab1", "boom1"]),
        ("0:2:31", vec!["boom1fail"]),
        ("0:3:31", vec!["boom2fail"]),
        (
            "0:2:58",
            vec![
                "attack1", "attack2", "finish", "finish", "finish", "finish", "finish",
            ],
        ),
    ] {
        let mut s = start(k, 0);
        s.replay();
        let r = s.report();
        assert_eq!(
            r.hits
                .iter()
                .filter(|e| e.2 != "bleed")
                .map(|e| e.2.as_str())
                .collect::<Vec<_>>(),
            hits,
            "{k} {:?}",
            r.hits
        );
    }
    let s = start("0:2:58", 0);
    let mut scene = s.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    let mut miss = Session::new(s.media().clone(), scene).unwrap();
    miss.replay();
    assert!(miss.report().objects.is_empty());
    assert_eq!(miss.report().motions.len(), 1);
}

#[test]
fn hop_smash_tap_lands_on_the_last_airborne_pose_and_keeps_the_wave_separate() {
    for (k, hits, floor, end, empty_end) in [
        ("0:1:65", [175.5, 263.25, 346.125], 438.75, 555.75, 365.625),
        ("0:3:65", [170.625, 253.5, 336.375], 429., 570.375, 351.),
    ] {
        let source = start(k, 0);
        for hit in [true, false] {
            let mut scene = source.scene().clone();
            scene.options["targets"] = if hit {
                serde_json::json!([{"dx": 100, "mode": "lock"}])
            } else {
                serde_json::json!([])
            };
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            let x = s.world().actor().pose.x;
            assert!(s.input("A", true));
            s.input("A", false);
            s.advance(1650.);
            let r = s.report();
            assert_eq!(r.motions[1].0, 4.875);
            assert_eq!((r.actor[0], r.actor[2]), (x + 49., 0.));
            assert_eq!(r.end[0].0, if hit { end } else { empty_end });
            let landing = r.effects[0].0;
            assert_eq!(r.effects[1].0, landing);
            let wave = k == "0:3:65";
            if wave {
                assert_eq!(r.objects, [(landing, 20050)]);
            } else {
                assert!(r.objects.is_empty());
                assert!(r.effects[0].1.ends_with("hopsmashfrontb_00.ani"));
            }
            if !hit {
                assert!(r.contacts.is_empty() && r.hits.is_empty());
                continue;
            }
            assert_eq!(landing, floor);
            let contacts: Vec<_> = r.contacts.iter().map(|e| e.0).collect();
            assert_eq!(&contacts[..3], &hits);
            if wave {
                assert_eq!(&contacts[3..], &[floor + 4.875; 2]);
                assert_eq!(r.hits.iter().filter(|e| e.2 == "finish_bs").count(), 1);
            } else {
                assert_eq!(contacts.len(), 3);
            }
            assert_eq!(r.hits.iter().filter(|e| e.2 == "attack").count(), 3);
        }
    }
}

#[test]
fn hop_smash_replay_keeps_the_held_input_and_other_professions_sampling() {
    for (k, x, hit) in [
        ("0:1:65", 662., 214.5),
        ("0:2:65", 661., 253.5),
        ("0:3:65", 662., 209.625),
        ("0:4:65", 662., 273.),
    ] {
        let mut s = start(k, 0);
        s.replay();
        let r = s.report();
        assert_eq!(r.actor[0], x, "{k}");
        assert_eq!(r.hits[0].0, hit);
    }
}

#[test]
fn preset_rotates_ready_members_and_returns_to_the_first_after_delay() {
    for branch in 2..=5 {
        let mut s = start(&format!("0:{branch}:452"), 0);
        s.replay();
        let r = s.report();
        assert_eq!(
            r.begin.iter().map(|e| e.1).collect::<Vec<_>>(),
            [46, 5, 20, 46]
        );
        assert!(s.configure_chain(&[169, 46], 750.).is_err());
        assert!(s.configure_chain(&[46, 46], 750.).is_err());
        s.reset();
        s.configure_chain(&[5, 46], 250.).unwrap();
        s.input("A", true);
        assert_eq!(s.report().begin[0].1, 5);
    }
}

#[test]
fn awakening_comparisons_change_caps_and_speed_without_changing_other_sessions() {
    for (variant, hp, mp, speed) in [
        (0, 10000, 10000, 148.5),
        (1, 9400, 9400, 145.5),
        (2, 9050, 9100, 144.5),
        (3, 8500, 8700, 144.5),
    ] {
        let mut s = start("0:2:501", variant);
        s.replay();
        let a = s.world().actor();
        assert_eq!((a.hp, a.mp, a.speed), (hp, mp, speed));
    }
}

#[test]
fn blood_sword_three_forms_include_thrust_hit_stationary_and_miss_branches() {
    for (variant, (spawn, attack, x, end), (miss_at, miss_x, miss_end)) in [
        (0, (419.25, 424.125, 732., 809.25), (580.125, 747., 741.)),
        (1, (429., 448.5, 740., 838.5), (429., 740., 838.5)),
        (2, (429., 565.5, 740., 858.), (585., 748., 760.5)),
    ] {
        let mut s = start("0:3:103", variant);
        s.replay();
        let r = s.report();
        assert_eq!(r.objects, [(spawn, 20066)], "v{variant}");
        assert_eq!((r.actor[0], r.actor[3], r.end[0].0), (x, 10000., end));
        assert_eq!(r.hits.iter().find(|h| h.2 == "attack").unwrap().0, attack);
        assert_eq!(r.hits.iter().filter(|h| h.2 == "bleed").count(), 13);
        let mut miss = s.scene().clone();
        miss.options["targets"] = serde_json::json!([]);
        let mut empty = Session::new(s.media().clone(), miss).unwrap();
        empty.replay();
        let r = empty.report();
        assert!(r.hits.is_empty());
        assert_eq!(r.objects, [(miss_at, 20066)]);
        if variant == 0 {
            let dust = r.effects.iter().filter(|(_, p)| p.ends_with("/dust.ani"));
            assert_eq!(dust.count(), 2);
        }
        assert_eq!((r.actor[0], r.end[0].0), (miss_x, miss_end));
        let mut hold = s.scene().clone();
        hold.inputs.extend([
            dnf_runtime::Input::new(50., "left", true),
            dnf_runtime::Input::new(225., "left", false),
        ]);
        let mut fixed = Session::new(s.media().clone(), hold).unwrap();
        fixed.replay();
        assert_eq!(fixed.report().actor[0], 613.);
    }
}

#[test]
fn blood_sword_uses_the_selected_weapon_and_detaches_both_ground_layers() {
    let mut s = start("0:3:103", 0);
    s.play_to(448.5);
    let sword_layers = s
        .world()
        .effects()
        .iter()
        .filter_map(|draw| {
            draw.track
                .motion
                .clock
                .path
                .ends_with("bloodsword_swordexplosion01.ani")
                .then_some(draw.track.rate)
        })
        .collect::<Vec<_>>();
    assert_eq!(sword_layers, [1.695, 1.]);
    s.replay();
    let r = s.report();
    assert_eq!(
        r.effects
            .iter()
            .map(|(at, path)| (*at, path.rsplit('/').next().unwrap()))
            .collect::<Vec<_>>(),
        [
            (195., "dust.ani"),
            (195., "dust.ani"),
            (419.25, "bloodsword_swordexplosion01.ani"),
            (419.25, "bloodsword_swordexplosion01.ani")
        ]
    );
    assert!(r.voices.contains(&(414.375, "SQUARESWDB".into())));
    assert!(r.voices.contains(&(419.25, "SQUARESWDB_HIT".into())));
    assert!(r.missing.is_empty());
}

#[test]
fn blood_sword_registers_after_recheck_and_uses_the_previous_miss_pose() {
    let mut s = start("0:3:103", 0);
    s.play_to(429.);
    let r = s.report();
    let contacts: Vec<_> = r.contacts.iter().map(|e| e.0).collect();
    assert_eq!(contacts, [414.375, 419.25, 424.125]);
    assert_eq!(r.hits.len(), 1);
    assert_eq!(s.world().objects()[0].track.pose.x, 802.);
    for (dir, origin, final_x) in [(1, 881., 747.), (-1, 345., 479.)] {
        let mut scene = s.scene().clone();
        scene.options["targets"] = serde_json::json!([]);
        scene.options["dir"] = dir.into();
        let mut miss = Session::new(s.media().clone(), scene).unwrap();
        miss.play_to(585.);
        assert_eq!(miss.world().objects()[0].track.pose.x, origin);
        miss.play_to(900.);
        assert!(miss.report().contacts.is_empty());
        assert_eq!(miss.report().actor[0], final_x);
    }
}

#[test]
fn blood_sword_preserves_explicit_updates_and_fine_steps() {
    let s = start("0:3:103", 0);
    let mut scene = s.scene().clone();
    scene.options["updateSteps"] = serde_json::json!(vec![20; 60]);
    let mut recorded = Session::new(s.media().clone(), scene).unwrap();
    recorded.play_to(900.);
    let r = recorded.report();
    assert_eq!(r.objects, [(420., 20066)]);
    assert_eq!((r.hits[0].0, r.end[0].0), (460., 860.));

    let mut scene = s.scene().clone();
    scene.options["stepMs"] = 4.2.into();
    let mut fine = Session::new(s.media().clone(), scene).unwrap();
    fine.play_to(900.);
    let r = fine.report();
    assert!((r.hits[0].0 - 424.2).abs() < 1e-6);
    assert!((r.end[0].0 - 810.6).abs() < 1e-6);
    assert_eq!(r.actor[0], 732.);
}

#[test]
fn berserker_toggles_frenzy_heals_gradually_and_guards_the_hp_floor() {
    let mut s = start("0:3:76", 0);
    assert!(!s.world().has("frenzy"));
    s.play_to(250.);
    assert!(!s.world().has("frenzy"));
    assert_eq!(s.world().actor().hp, 10000);
    assert!(
        s.world().effects()[0]
            .track
            .motion
            .clock
            .path
            .ends_with("frenzy/cast.ani")
    );
    s.play_to(500.);
    assert!(s.world().has("frenzy"));
    assert_eq!(s.world().effects().len(), 1);
    assert!(
        s.world().effects()[0]
            .track
            .motion
            .clock
            .path
            .ends_with("frenzy/blast.ani")
    );
    assert_eq!(s.world().actor().hp, 9250);
    s.play_to(850.);
    assert!(s.world().effects().is_empty() && s.world().active().is_none());
    let report = s.report();
    assert!((report.motions[0].2 - 0.633).abs() < 0.001);
    assert!((report.motions[1].2 - 1.055).abs() < 0.001);
    assert!((report.motions[1].0 - 475.).abs() < 20.);
    assert!((report.end[0].0 - 810.).abs() < 20.);
    s.play_to(10500.);
    assert_eq!(s.world().actor().hp, 8950);
    assert!(s.input("A", true));
    assert!(!s.world().has("frenzy"));
    assert!(s.world().active().is_none() && s.world().effects().is_empty());
    assert!(s.report().missing.is_empty());
    s.input("A", false);
    assert!(!s.input("A", true));
    assert!(!s.world().has("frenzy"));
    let mut d = start("0:3:34", 0);
    d.play_to(500.);
    assert!((1801..3800).contains(&d.world().actor().hp));
    d.play_to(1300.);
    assert_eq!(d.world().actor().hp, 3800);
    let mut g = start("0:3:249", 0);
    g.play_to(1000.);
    assert!(g.world().has("barrier"));
    g.input("damage", true);
    assert_eq!(g.world().actor().hp, 5000);
    g.advance(3200.);
    assert!(!g.world().has("barrier"));
}

#[test]
fn frenzy_blade_and_slash_follow_all_four_swings_and_release_with_the_action() {
    let mut s = start("0:3:76", 0);
    let mut scene = s.scene().clone();
    scene.options["passives"] = serde_json::json!({"10": 0});
    scene.options["dir"] = (-1).into();
    scene.options["targets"] = serde_json::json!([]);
    s = Session::new(s.media().clone(), scene).unwrap();
    s.play_to(1000.);
    assert!(s.input("X", true));
    for swing in 1..=4 {
        let body = s.world().active().unwrap();
        assert!(
            body.motion
                .clock
                .path
                .ends_with(&format!("/frenzy{swing}.ani"))
        );
        let cast = body.origin.cast;
        let mut trail_seen = false;
        for _ in 0..120 {
            let Some(t) = s.world().active().filter(|t| t.origin.cast == cast) else {
                break;
            };
            let layers = s.world().effects();
            for (layer, depth) in [(1, -1), (3, 1)] {
                let suffix = format!("/sword{swing}-{layer}.ani");
                let blade = layers
                    .iter()
                    .find(|e| e.track.motion.clock.path.ends_with(&suffix))
                    .unwrap();
                assert_eq!(blade.depth, depth);
                assert_eq!(blade.track.frame, t.frame);
                assert_eq!(blade.track.pose.dir, -1);
            }
            let trail = if swing <= 2 { 4 } else { 2 };
            trail_seen |= layers.iter().any(|e| {
                e.track
                    .motion
                    .clock
                    .path
                    .ends_with(&format!("/sword{swing}-{trail}.ani"))
                    && e.track.frame >= 3
            });
            s.advance(19.5);
        }
        assert!(trail_seen);
    }
    s.input("X", false);
    assert!(s.input("interrupt", true));
    assert!(s.world().effects().is_empty());
    assert!(s.report().missing.is_empty());
}

#[test]
fn blood_blast_uses_real_time_while_thirst_starts_its_own_bleed_clock() {
    let mut r = start("0:3:24", 0);
    r.replay();
    let times = |s: &Session, key: &str| {
        s.report()
            .hits
            .into_iter()
            .filter(|h| h.2 == key)
            .map(|h| h.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        times(&r, "attack2"),
        [
            585., 624., 682.5, 741., 799.5, 877.5, 936., 994.5, 1053., 1111.5
        ]
    );
    let mut d = start("0:3:23", 0);
    d.replay();
    assert_eq!(d.world().actor().hp, 9700);
    assert_eq!(times(&d, "attack")[0], 911.625);
    d.reset();
    d.input("A", true);
    d.advance(39.);
    d.input("A", false);
    d.advance(1300.);
    assert_eq!(d.world().actor().hp, 9900);
    let r = d.report();
    assert_eq!(r.objects, [(r.motions[1].0 + 4.875, 20148)]);
    assert_eq!(r.contacts.len(), 1);
    assert_eq!(r.contacts[0].0, 365.625);
    let ticks = times(&d, "attack");
    assert_eq!(ticks.len(), 2);
    assert_eq!(ticks[0], r.contacts[0].0 + 4.875);
    assert!((500.0..520.0).contains(&(ticks[1] - ticks[0])));
}

#[test]
fn thirst_voices_once_and_only_loops_while_charging() {
    let mut s = start("0:3:23", 0);
    for held in [39., 670., 1700.] {
        s.reset();
        assert!(s.input("A", true));
        s.advance(held);
        s.input("A", false);
        s.advance(1300.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        let mut expected = vec![(0., "SM_SACRIFICE_CAST".to_owned())];
        if held > 125. {
            let start = r.voices[1].0;
            assert!((125.0..170.0).contains(&start), "{:?}", r.voices);
            expected.push((start, "SACRI_LOOP".to_owned()));
        }
        assert!(r.motions[1].1.ends_with("/giveblood2.ani"));
        expected.push((r.motions[1].0, "SACRI".to_owned()));
        expected.push((r.contacts[0].0, "FIRE_PILLAR_HIT".to_owned()));
        assert_eq!(r.voices, expected, "held {held} ms");
    }

    s.reset();
    assert!(s.input("A", true));
    s.advance(350.);
    assert!(s.input("interrupt", true));
    s.advance(1500.);
    let r = s.report();
    assert_eq!(r.voices.len(), 2);
    assert_eq!(r.voices[1].1, "SACRI_LOOP");
    assert!(r.contacts.is_empty());
}

#[test]
fn blood_scratch_first_tear_rechecks_before_hit_stop_ends() {
    let base = start("0:3:346", 0);
    let mut tap = base.scene().clone();
    tap.inputs.truncate(2); // One press, without the optional second tear.
    tap.options["targets"] = serde_json::json!([{"dx":100,"mode":"lock"}]);
    for step in [4.2, 19.5] {
        tap.options["stepMs"] = step.into();
        let mut s = Session::new(base.media().clone(), tap.clone()).unwrap();
        s.play_to(800.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.motions.len(), 1);
        assert_eq!(r.contacts.len(), 2);
        let gap = r.contacts[1].0 - r.contacts[0].0;
        assert!((29.0..35.0).contains(&gap), "{step} {:?}", r.contacts);
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack1").count(), 2);
        assert_eq!(r.end.len(), 1);
        assert!((420.0..450.0).contains(&r.end[0].0), "{step} {:?}", r.end);
    }
    tap.options["targets"] = serde_json::json!([]);
    let mut miss = Session::new(base.media().clone(), tap).unwrap();
    miss.play_to(800.);
    let r = miss.report();
    assert!(r.contacts.is_empty() && r.hits.is_empty());
    assert_eq!(r.motions.len(), 1);
}

#[test]
fn burst_heal_is_capped_and_only_paid_after_contact() {
    let mut s = start("0:3:237", 1);
    s.play_to(1200.);
    assert_eq!(s.world().actor().hp, 9900);
    assert!(!s.world().has("bloodCross"));
    s.play_to(1800.);
    assert_eq!(s.world().actor().hp, 10000);
    assert!(s.world().has("bloodCross"));
    let mut scene = s.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    let mut miss = Session::new(s.media().clone(), scene).unwrap();
    miss.replay();
    assert_eq!(miss.world().actor().hp, 9900);
    assert!(!miss.world().has("bloodCross"));
    for (id, n) in [(238, 3), (339, 6), (346, 4), (347, 3)] {
        let mut action = start(&format!("0:3:{id}"), 0);
        action.replay();
        let r = action.report();
        assert_eq!(r.hits.iter().filter(|h| h.2 != "bleed").count(), n, "{id}");
        assert!(r.missing.is_empty(), "{id} {:?}", r.missing);
    }
}

#[test]
fn berserker_attack_speed_depends_on_the_sword_and_the_blood_return() {
    let base = start("0:3:238", 0);
    for (sword, boom, empty, expected) in [
        (false, false, false, 1.695),
        (false, true, false, 1.756),
        (true, false, false, 1.899),
        (true, true, false, 1.961),
        (true, true, true, 1.899),
    ] {
        let mut scene = base.scene().clone();
        scene.options["targets"] = if empty {
            serde_json::json!([])
        } else {
            serde_json::json!([{"dx":100,"mode":"lock"}])
        };
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        let mut cast = |id, variant, duration| {
            assert!(s.press_skill(format!("0:3:{id}").parse().unwrap(), variant));
            s.advance(39.);
            s.input("A", false);
            s.advance(duration - 39.);
            s.report().motions.last().unwrap().2
        };
        if sword {
            cast(85, 0, 1000.);
            assert_eq!(cast(79, 1, 2700.), 1.629);
        }
        if boom {
            assert_eq!(cast(237, 1, 3200.), if sword { 1.899 } else { 1.695 });
        }
        assert_eq!(cast(238, 0, 4600.), expected);
        assert_eq!(s.world().has("bloodCross"), boom && !empty);
        assert!(s.report().refused.is_empty());
    }
    for (id, variant, normal, armed) in [
        (278, 2, 1.695, 1.899),
        (318, 2, 1.695, 1.899),
        (339, 0, 1.139, 1.179),
    ] {
        let mut s = start(&format!("0:3:{id}"), variant);
        s.play_to(500.);
        assert_eq!(s.report().motions[0].2, normal);
        s.reset();
        assert!(s.press_skill("0:3:85".parse().unwrap(), 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(961.);
        assert!(s.press_skill(s.scene().key, variant));
        assert_eq!(s.report().motions.last().unwrap().2, armed);
    }
}

#[test]
fn blood_boom_ani_washes_fade_and_outlive_the_cast() {
    let mut s = start("0:3:237", 1);
    let bottom = |s: &Session| s.world().screen_flashes(false).collect::<Vec<_>>();
    s.play_to(120.);
    // The ANI's 420/350/500 ms wash follows the unarmed 169.5% body.
    // Its intervals truncate independently to 247/206/294 ms.
    assert_eq!(bottom(&s), [([0, 0, 0, 61], dnf_script::BlendMode::Normal)]);
    s.play_to(315.);
    assert!(s.world().objects().is_empty());
    s.play_to(351.);
    assert_eq!(s.report().objects, [(331.5, 38002)]);
    for layer in [
        "vpbloodboomstartback_01.ani",
        "vpbloodboomstartfront_02.ani",
    ] {
        assert_eq!(
            s.report()
                .effects
                .iter()
                .filter(|e| e.1.ends_with(layer))
                .count(),
            2
        );
    }
    assert_eq!(
        bottom(&s)[0],
        ([0, 0, 0, 127], dnf_script::BlendMode::Normal)
    );
    assert!(bottom(&s).iter().skip(1).any(|(color, _)| color[0] == 255));
    for path in ["vpbloodboomendbottom_00.ani", "vpbloodboomendback_04.ani"] {
        let layer = s
            .world()
            .effects()
            .iter()
            .find(|draw| draw.track.motion.clock.path.ends_with(path))
            .unwrap();
        assert_eq!(layer.track.scale, 1.3, "{path}");
    }
    s.play_to(540.);
    assert!(s.world().active().is_some());
    s.play_to(585.);
    assert!(s.world().active().is_none());
    assert!(bottom(&s)[0].0[3] < 127);
    s.play_to(700.);
    assert!(bottom(&s)[0].0[3] > 0);
    s.play_to(750.);
    assert!(bottom(&s).is_empty());
}

#[test]
fn rage_and_fatal_blood_use_collision_steps_between_vp2_poses() {
    let mut rage = start("0:3:278", 2);
    rage.play_to(1500.);
    let r = rage.report();
    let near = |time: f64, native: f64| {
        assert!((time - native).abs() < 12., "{time} vs {native}");
    };
    let hits: Vec<_> = r.hits.iter().filter(|h| h.2 != "bleed").collect();
    assert_eq!(hits.len(), 3);
    assert_eq!(r.objects.len(), 3);
    for (i, (spawn, hit)) in [(212., 218.), (218., 228.), (598., 604.)]
        .into_iter()
        .enumerate()
    {
        near(r.objects[i].0, spawn);
        near(hits[i].0, hit);
    }
    near(r.motions[1].0, 424.);
    near(r.end[0].0, 847.);
    let mut fatal = start("0:3:318", 2);
    fatal.play_to(1500.);
    let r = fatal.report();
    assert_eq!(r.contacts.len(), 2);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "attack3").count(), 1);
    near(r.motions[1].0, 355.);
    near(r.contacts[0].0, 364.);
    near(r.contacts[1].0, 535.);
    near(r.end[0].0, 1126.);
    assert!(r.releases[0].1.ends_with("eyelight_00.ani"));
    near(r.releases[0].0, 658.);
}

#[test]
fn fatal_blood_vp1_pairs_the_blades_with_each_swing_and_moves_after_windup() {
    let mut s = start("0:3:318", 1);
    let origin = s.world().actor().pose.x;
    s.play_to(200.);
    assert_eq!(s.world().actor().pose.x, origin);
    s.play_to(1800.);
    let r = s.report();
    let hits: Vec<_> = r.hits.iter().filter(|h| h.2 != "bleed").collect();
    assert_eq!(hits.len(), 4);
    for (i, (back, front)) in [
        ("1hitback_00.ani", "1hitfront_04.ani"),
        ("2hitback_00.ani", "2hitfront_02.ani"),
        ("1hitbackvp_00.ani", "1hitfrontvp_04.ani"),
        ("2hitback_00.ani", "2hitfront_02.ani"),
    ]
    .into_iter()
    .enumerate()
    {
        for name in [back, front] {
            assert!(
                r.effects
                    .iter()
                    .any(|e| e.0 == r.motions[i].0 && e.1.ends_with(name)),
                "{name}"
            );
        }
        assert_eq!(hits[i].2, if i % 2 == 0 { "attack1" } else { "attack2" });
        assert!(
            r.effects
                .iter()
                .any(|e| e.0 == hits[i].0 && e.1.ends_with("fatalbloodvp1dashdust_00.ani"))
        );
    }
    let distance = s.world().actor().pose.x - origin;
    assert!((130. ..165.).contains(&distance), "{distance}");
    assert!(s.world().effects().is_empty());
    assert_eq!(r.effects.len(), r.releases.len());

    let mut extended = start("0:3:318", 1);
    extended.input("right", true);
    extended.play_to(850.);
    extended.input("right", false);
    extended.play_to(1800.);
    assert!(extended.world().actor().pose.x > origin + distance);
}

#[test]
fn bloody_rave_vp1_contacts_on_the_finisher_and_explodes_once_even_on_a_miss() {
    let base = start("0:3:79", 1);
    for hit in [true, false] {
        let mut scene = base.scene().clone();
        scene.options["targets"] = if hit {
            serde_json::json!([{"dx":100, "mode":"lock"}])
        } else {
            serde_json::json!([])
        };
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        s.play_to(3000.);
        let r = s.report();
        assert_eq!(r.motions.len(), 2);
        assert!(r.motions.iter().all(|m| (m.2 - 1.486).abs() < 1e-6));
        let finish = r.motions[1].0;
        assert!((finish - 630.).abs() <= 19.5);
        assert!((r.end[0].0 - 1005.).abs() <= 19.5);
        let [(spawn, 20041)] = r.objects[..] else {
            panic!("{r:?}")
        };
        assert!(spawn > finish && (spawn - 637.).abs() <= 19.5);
        for layer in [
            "startback_00.ani",
            "startfront_00.ani",
            "finishfront_00.ani",
        ] {
            assert_eq!(r.effects.iter().filter(|e| e.1.ends_with(layer)).count(), 2);
        }
        if hit {
            assert_eq!(r.contacts.len(), 2);
            assert_eq!(r.contacts[0].0, spawn);
            let mut blows = r.hits.iter().filter(|h| h.2 == "attack");
            let impact = blows.next().unwrap().0;
            assert!(impact > spawn && (impact - 642.).abs() <= 19.5);
            assert_eq!(impact, r.contacts[1].0);
            assert!(blows.next().is_none());
        } else {
            assert!(r.contacts.is_empty() && r.hits.is_empty());
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn bloody_rave_impact_follows_the_slash_marker_even_on_a_left_facing_miss() {
    for (variant, scale, expected_ms) in [(0, 1., 746.), (2, 1.3, 788.)] {
        let base = start("0:3:79", variant);
        let mut scene = base.scene().clone();
        scene.options["targets"] = serde_json::json!([]);
        scene.options["dir"] = (-1).into();
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        let x = s.world().actor().pose.x;
        s.play_to(900.);
        let [o] = s.world().objects() else {
            panic!("expected just the final slash")
        };
        assert_eq!(o.track.object, Some(20041));
        assert!(
            o.track
                .motion
                .clock
                .path
                .ends_with("bloodyraveimpact_00.ani")
        );
        assert_eq!(o.track.scale, scale);
        let pose = o.track.pose;
        assert_eq!((pose.x, pose.y, pose.z), (x - 200., 265., 100.));
        let r = s.report();
        let at = r.objects.last().unwrap().0;
        assert!((at - expected_ms).abs() <= 20., "{variant}: {at}");
        assert!(r.end.is_empty() && r.hits.is_empty());
        s.play_to(3000.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn bloody_rave_vp2_holds_the_vortex_until_release_timeout_or_interruption() {
    for action in ["release", "timeout", "interrupt"] {
        let mut s = start("0:3:79", 2);
        assert!(s.input("A", true));
        s.advance(1500.);
        assert_eq!(s.world().active().unwrap().stage.motion, "375");
        let [o] = s.world().objects() else {
            panic!("expected the attraction object")
        };
        assert_eq!(o.track.object, Some(109130143));
        assert_eq!(o.track.scale, 1.3);
        assert!(s.report().hits.iter().all(|h| h.2 != "attack"));
        if action == "release" {
            s.input("A", false);
        } else if action == "interrupt" {
            s.input("interrupt", true);
        }
        s.advance(7000.);
        let r = s.report();
        let impacts: Vec<_> = r.objects.iter().filter(|o| o.1 == 20041).collect();
        assert_eq!(impacts.len(), usize::from(action != "interrupt"));
        if action == "release" {
            assert!((1500. ..1750.).contains(&impacts[0].0));
        } else if action == "timeout" {
            assert!((5700. ..5900.).contains(&impacts[0].0));
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn brutal_crusher_vp1_shares_nine_hits_across_three_ground_blasts() {
    let base = start("0:3:348", 1);
    let mut scene = base.scene().clone();
    scene.options["targets"] = serde_json::json!([
        {"dx":100,"mode":"lock"}, // overlaps the main blast and A
        {"dx":300,"mode":"lock"}, // overlaps all three
        {"dx":715,"mode":"lock"}  // only B reaches this bag
    ]);
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.play_to(1600.);
    let objects = s.world().objects();
    assert_eq!(objects.len(), 3);
    assert!(objects[2].depth < objects[0].depth);
    for (o, clip) in objects.iter().zip([
        "brutalcrusherattackfront_01.ani",
        "brutalcrushertalismanattackafront_01.ani",
        "brutalcrushertalismanattackbfront_01.ani",
    ]) {
        assert!(o.track.motion.clock.path.ends_with(clip));
    }
    assert_eq!(
        objects
            .iter()
            .map(|o| o.track.contacts(0))
            .collect::<Vec<_>>(),
        [2, 7, 0]
    );
    let r = s.report();
    let hits = |id| {
        r.hits
            .iter()
            .filter(|(_, target, key, _)| target == id && key == "attack")
            .count()
    };
    assert_eq!((hits("1"), hits("2")), (9, 9));
    assert!((1..9).contains(&hits("3")));
    assert_eq!(r.costs.len(), 1);
    assert_eq!(r.buffs.iter().filter(|(_, b)| b == "crusher").count(), 1);
    assert_eq!(s.world().buffs()["crusher"].until, r.objects[0].0 + 10000.);
    assert!(r.missing.is_empty() && r.refused.is_empty());
    s.play_to(2500.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn brutal_crusher_vp1_mirrors_even_on_a_miss_and_requires_the_boom_marker() {
    let mut base = start("0:3:348", 1);
    base.play_to(200.);
    base.input("interrupt", true);
    base.advance(1500.);
    assert!(base.report().objects.is_empty() && !base.world().has("crusher"));

    let mut scene = base.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    scene.options["dir"] = (-1).into();
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.play_to(1100.);
    let r = s.report();
    assert!(r.hits.is_empty());
    assert_eq!(r.objects.len(), 3);
    assert!(
        r.objects
            .windows(2)
            .all(|p| (95.0..=115.0).contains(&(p[1].0 - p[0].0)))
    );
    let positions = s
        .world()
        .objects()
        .iter()
        .map(|o| {
            assert_eq!(o.track.scale, 0.9);
            (o.track.pose.x, o.track.pose.y)
        })
        .collect::<Vec<_>>();
    assert_eq!(positions, [(469., 255.), (294., 280.), (119., 230.)]);
    assert_eq!(
        r.voices
            .iter()
            .filter(|(_, cue)| cue.starts_with("BRUTAL_CRUSHER_EXP"))
            .count(),
        3
    );
}

#[test]
fn brutal_crusher_ordinary_resets_from_spawn_despite_hit_stop() {
    let base = start("0:3:348", 0);
    for step in [4.2, 19.5] {
        let mut scene = base.scene().clone();
        scene.options["stepMs"] = step.into();
        scene.options["targets"] = serde_json::json!([{"dx":100,"mode":"lock"}]);
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        s.play_to(1500.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert!(matches!(r.objects.as_slice(), [(_, 109107002)]));
        let spawn = r.objects[0].0;
        let hits: Vec<_> = r.hits.iter().filter(|h| h.2 == "attack").collect();
        assert_eq!(hits.len(), 5);
        for (i, hit) in hits.iter().enumerate() {
            let due = spawn + i as f64 * 70.;
            assert!((hit.0 - due).abs() <= step + 1e-6, "{step} {i} {hits:?}");
        }
    }
    let mut scene = base.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    let mut miss = Session::new(base.media().clone(), scene).unwrap();
    miss.play_to(1500.);
    let r = miss.report();
    assert!(matches!(r.objects.as_slice(), [(_, 109107002)]));
    assert!(r.contacts.is_empty() && r.hits.is_empty());
}

#[test]
fn brutal_crusher_other_forms_keep_one_blast_and_five_hits() {
    for variant in [0, 2] {
        let mut other = start("0:3:348", variant);
        other.play_to(2500.);
        let r = other.report();
        assert!(matches!(r.objects.as_slice(), [(_, 109107002)]));
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack").count(), 5);
        assert!(!other.world().has("crusher"));
    }
}

#[test]
fn queued_bursts_are_paid_on_the_fire_marker_and_cancel_with_the_owner() {
    let mut s = start("0:3:279", 1);
    s.play_to(120.);
    s.input("linked", true);
    assert_eq!(s.world().actor().cubes, 98);
    s.input("interrupt", true);
    s.advance(600.);
    assert_eq!(s.world().actor().cubes, 98);
    assert_eq!(s.world().cooldown(348), 0.);
    s.reset();
    s.play_to(120.);
    s.input("linked", true);
    s.play_to(800.);
    let r = s.report();
    assert_eq!(r.begin, [(0., 279), (380.25, 348)]);
    assert_eq!(s.world().actor().cubes, 96);
    assert_eq!(r.objects, [(380.25, 26725), (380.25, 109107002)]);
    let mut v = start("0:3:279", 2).scene().clone();
    v.options["targets"] = serde_json::json!([]);
    let mut miss = Session::new(s.media().clone(), v).unwrap();
    miss.replay();
    assert_eq!(miss.report().refused[0].1, "范围内没有可锁定的目标");
    assert_eq!(miss.world().actor().cubes, 100);
}

#[test]
fn outrage_ordinary_lands_on_the_last_airborne_x_and_keeps_the_eruption_clock() {
    let base = start("0:3:81", 0);
    for dir in [-1, 1] {
        for hit in [true, false] {
            let mut scene = base.scene().clone();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if hit {
                serde_json::json!([{"dx": 100, "mode": "lock"}])
            } else {
                serde_json::json!([])
            };
            let mut s = Session::new(base.media().clone(), scene).unwrap();
            let origin = s.world().actor().pose.x;
            let land = origin + dir as f64 * 128.;
            let center = land + dir as f64 * 150.;
            s.play_to(630.);
            let floor = &s.world().objects()[0].track;
            assert_eq!(floor.object, Some(20043));
            assert_eq!((floor.pose.x, floor.pose.z), (center, 0.));
            assert_eq!(s.world().actor().pose.x, land);
            s.play_to(1400.);
            assert!(s.world().active().is_none());
            let blast = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(20044))
                .unwrap();
            assert_eq!((blast.track.pose.x, blast.track.pose.z), (center, 0.));
            s.play_to(3000.);
            let r = s.report();
            let near = |actual: f64, expected: f64| {
                assert!((actual - expected).abs() <= 19.5, "{actual} vs {expected}");
            };
            near(r.end[0].0, if hit { 1310. } else { 1184. });
            let [(start, 20043), (erupt, 20044)] = r.objects[..] else {
                panic!("{r:?}");
            };
            near(start, 589.);
            near(erupt, 1317.);
            assert!(erupt >= start + 728.);
            assert_eq!(r.contacts.len(), if hit { 8 } else { 0 });
            if hit {
                for (contact, expected) in r
                    .contacts
                    .iter()
                    .zip([589., 594., 1323., 1447., 1574., 1699., 1823., 1953.])
                {
                    near(contact.0, expected);
                }
            }
            let removal = r.removals.iter().find(|e| e.1 == 20044).unwrap();
            near(removal.0, if hit { 2214. } else { 2080. });
            let vents = r
                .effects
                .iter()
                .filter(|e| e.1.contains("bloodexp"))
                .count();
            assert_eq!(vents, if hit { 18 } else { 15 });
            assert_eq!(r.effects.len(), r.releases.len());
        }
    }
}

#[test]
fn outrage_eruptions_retain_the_ground_location_and_use_a_separate_charge() {
    let mut s = start("0:3:81", 2);
    s.play_to(630.);
    let p = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(20043))
        .unwrap()
        .track
        .pose;
    assert_eq!((p.x, p.z), (885., 0.));
    assert_eq!(s.world().cooldown(81), 0.);
    s.input("interrupt", true);
    s.input("left", true);
    s.advance(900.);
    let q = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(20044))
        .unwrap()
        .track
        .pose;
    assert_eq!((p.x, p.y, p.dir), (q.x, q.y, q.dir));
    assert!(s.world().actor().pose.x < 735.);
    s.input("A", true);
    assert!(s.world().cooldown(81) > 0.);
}

#[test]
fn hellbenter_sword_follows_the_actor_then_the_eruption_stays_put() {
    let mut s = start("0:3:85", 0);
    let key = s.scene().key;
    assert!(s.press_skill(key, 0));
    s.input("A", false);
    let ready = s.world().ready_at(85);
    s.advance(1050.);
    let check_blade = |s: &Session| {
        let actor = s.world().actor().pose;
        let blade = s
            .world()
            .effects()
            .iter()
            .find(|e| e.track.motion.clock.path.ends_with("/completesword1.ani"))
            .unwrap()
            .track
            .pose;
        assert_eq!(blade.dir, actor.dir);
        assert_eq!(blade.x, actor.x - actor.dir as f64 * 60.);
    };
    check_blade(&s);
    s.input("left", true);
    s.advance(180.);
    s.input("left", false);
    assert_eq!(s.world().actor().pose.dir, -1);
    check_blade(&s);
    assert!(s.input("X", true));
    s.advance(80.);
    check_blade(&s);
    s.input("X", false);
    let at = s.world().actor().pose.x - 320.;
    assert!(s.press_skill(key, 0));
    s.input("A", false);
    assert_eq!(s.world().ready_at(85), ready);
    assert!(!s.world().has("hellbenter"));
    assert!(
        s.world()
            .effects()
            .iter()
            .all(|e| !e.track.motion.clock.path.contains("completesword"))
    );
    s.advance(1050.);
    assert!(s.world().active().is_none());
    s.input("right", true);
    s.advance(1000.);
    s.input("right", false);
    let p = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(20052))
        .unwrap()
        .track
        .pose;
    assert_eq!((p.x, p.dir), (at, -1));
    s.advance(2800.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(!s.press_skill(key, 0));
}

#[test]
fn hellbenter_buffers_one_tap_and_does_not_wait_for_held_x_to_stop() {
    let mut s = start("0:3:85", 0);
    let key = s.scene().key;
    for delay in [95., 435.] {
        s.reset();
        for dt in [delay, 40., 700.] {
            assert!(s.press_skill(key, 0));
            s.input("A", false);
            s.advance(dt);
        }
        let r = s.report();
        assert_eq!(r.begin.len(), 2);
        assert!((570. ..600.).contains(&r.begin[1].0));
        assert!(r.refused.is_empty());
    }
    s.reset();
    assert!(s.press_skill(key, 0));
    s.advance(64_000.);
    assert_eq!(s.report().begin.len(), 1);
    s.input("A", false);
    assert!(s.input("X", true));
    s.advance(1600.);
    assert!(s.world().active().unwrap().request().finish);
    s.input("X", false);
    s.advance(4700.);
    let r = s.report();
    let starts: Vec<_> = r.begin.iter().filter(|(_, id)| *id == 85).collect();
    assert_eq!(starts.len(), 2);
    assert!((65_340. ..65_370.).contains(&starts[1].0));
    assert_eq!(r.hits.iter().filter(|h| h.2 == "finish").count(), 27);
    assert!(s.world().effects().is_empty());
}

#[test]
fn hellbenter_one_eruption_relays_the_opening_and_three_loops_even_after_recovery() {
    let mut s = start("0:3:85", 0);
    s.replay();
    let r = s.report();
    let at = r.begin[1].0;
    assert_eq!(r.objects.iter().filter(|o| o.1 == 20052).count(), 1);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 30582).count(), 28);
    assert!((130. ..150.).contains(&(r.objects[0].0 - at)));
    assert!((920. ..950.).contains(&(r.end[1].0 - at)));
    // The collision registers 30582. Its damage write follows one update
    // later, which is 19.5 ms once the caster has returned to idle.
    let hits: Vec<_> = r
        .objects
        .iter()
        .filter(|h| h.1 == 30582)
        .skip(1)
        .map(|h| h.0 - at)
        .collect();
    assert_eq!(hits.len(), 27);
    assert!((795. ..835.).contains(&hits[0]));
    assert!((3190. ..3250.).contains(&hits[26]));
    for boundary in [13, 26] {
        assert!((0. ..20.).contains(&(hits[boundary] - hits[boundary - 1])));
    }
    let writes: Vec<_> = r.hits.iter().filter(|h| h.2 == "finish").collect();
    assert_eq!(writes.len(), hits.len());
    for (write, contact) in writes.iter().zip(hits) {
        assert!((0. ..=19.5).contains(&(write.0 - at - contact)));
    }
    assert_eq!(
        r.effects
            .iter()
            .filter(|e| e.1.contains("loopfloor"))
            .count(),
        3
    );
    assert_eq!(r.effects.len(), r.releases.len());
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    assert!(r.refused.is_empty());
    let mut scene = s.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    let mut empty = Session::new(s.media().clone(), scene).unwrap();
    empty.replay();
    let r = empty.report();
    assert!(r.hits.is_empty());
    assert_eq!(r.objects.len(), 1);
    assert!(r.effects.iter().any(|e| e.1.contains("endfloor")));
    assert!(empty.world().objects().is_empty() && empty.world().effects().is_empty());
}

#[test]
fn blood_majin_replaces_the_armed_sword_instead_of_triggering_an_eruption() {
    let mut s = start("0:3:345", 0);
    let key = s.scene().key;
    let sword = key.profession().skill(85);
    assert!(!s.press_skill(key, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "请先施放魔狱血刹");
    assert!(s.report().costs.is_empty());
    assert_eq!(s.world().cooldown(345), 0.);

    assert!(s.press_skill(sword, 0));
    s.input("A", false);
    s.advance(1300.);
    let ready = s.world().ready_at(85);
    assert!(s.world().cooldown(85) > 0.);
    assert!(s.press_skill(key, 0));
    s.input("A", false);
    assert_eq!(s.world().ready_at(85), ready);
    assert_eq!(s.world().cooldown(238), 0.);
    assert!(!s.world().has("hellbenter") && !s.world().flag("bloodSwordArmed"));
    assert!(s.world().timer("hellbenterSword").is_none());
    assert!(
        s.world()
            .effects()
            .iter()
            .all(|e| !e.track.motion.clock.path.contains("/hellbenter/"))
    );
    s.advance(70_000.);
    assert!(matches!(s.report().begin.as_slice(), [(_, 85), (_, 345)]));
    assert!(!s.report().objects.iter().any(|o| o.1 == 20052));
    assert!(!s.press_skill(key, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");

    s.reset();
    for _ in 0..2 {
        assert!(s.press_skill(sword, 0));
        s.input("A", false);
        s.advance(1300.);
    }
    assert!(!s.press_skill(key, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "请先施放魔狱血刹");
}

#[test]
fn blood_majin_turns_after_ready_only_when_a_target_is_behind() {
    let source = start("0:3:345", 0);
    for dir in [-1, 1] {
        for dx in [Some(-100), Some(100), None] {
            let mut scene = source.scene().clone();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = match dx {
                Some(x) => serde_json::json!([{"dx":x,"mode":"lock"}]),
                None => serde_json::json!([]),
            };
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            let x = s.world().actor().pose.x;
            assert!(s.input("linked", true));
            s.input("linked", false);
            s.advance(1100.);
            assert!(s.input("A", true));
            s.input("A", false);
            s.advance(55.);
            assert_eq!(s.world().actor().pose.dir, dir);
            let facing = if dx == Some(-100) { -dir } else { dir };
            s.advance(140.);
            assert_eq!(s.world().actor().pose.dir, facing);
            s.advance(1800.);
            let p = s.world().actor().pose;
            assert_eq!(p.dir, facing);
            if dx.is_some() {
                assert_eq!(p.x, x + 100. * facing as f64);
            } else {
                assert!((p.x - x) * dir as f64 > 0.);
            }
        }
    }
}

#[test]
fn blood_majin_streaks_keep_the_7142_hit_cadence() {
    let mut s = start("0:3:345", 0);
    s.replay();
    let r = s.report();
    let cast = r.begin.iter().find(|e| e.1 == 345).unwrap().0;
    let starts: Vec<_> = r
        .effects
        .iter()
        .filter(|e| e.1.contains("undercover_00"))
        .map(|e| e.0 - cast)
        .collect();
    // Two independent 7142 casts against the bag at x + 100. Allow one
    // world update either side of the native registration interval.
    let bounds = [
        (100., 107.),
        (468., 476.),
        (810., 824.),
        (1038., 1055.),
        (1630., 1653.),
    ];
    assert_eq!(starts.len(), bounds.len());
    for (&ms, (lo, hi)) in starts.iter().zip(bounds) {
        assert!((lo - 19.5..=hi + 19.5).contains(&ms), "{starts:?}");
    }
}

#[test]
fn blood_majin_only_consumes_the_link_after_payment() {
    for variant in [0, 1] {
        let source = start("0:3:345", variant);
        let mut scene = source.scene().clone();
        scene.options["cubes"] = 5.into();
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        if variant == 0 {
            assert!(s.input("linked", true));
            s.input("linked", false);
            s.advance(950.);
        }
        let costs = s.report().costs;
        assert!(!s.input("A", true));
        assert_eq!(s.report().refused.last().unwrap().1, "cubes");
        assert_eq!(s.report().costs, costs);
        assert_eq!(s.world().has("hellbenter"), variant == 0);
        assert_eq!(s.world().timer("hellbenterSword").is_some(), variant == 0);
        assert_eq!(s.world().cooldown(238), 0.);
        assert_eq!(s.world().cooldown(345), 0.);
    }
}

#[test]
fn blood_majin_linked_to_blood_riven_shares_its_cooldown_in_both_directions() {
    let mut s = start("0:3:345", 1);
    let key = s.scene().key;
    let riven = key.profession().skill(238);
    assert!(s.press_skill(riven, 0));
    s.input("A", false);
    let ready = s.world().ready_at(238);
    assert!(s.world().cooldown(238) > 0.);
    s.advance(5000.);
    assert!(!s.press_skill(key, 1));
    assert_eq!(s.report().refused.last().unwrap().1, "血魔·弑天冷却中");
    assert_eq!(s.world().cooldown(345), 0.);
    assert_eq!(s.report().costs.len(), 1);

    s.replay();
    assert!(matches!(s.report().begin.as_slice(), [(_, 345)]));
    assert!(s.report().refused.is_empty());
    assert_eq!(s.world().ready_at(238), ready);
    assert_eq!(s.world().cooldown(85), 0.);
    assert!(!s.press_skill(riven, 0));
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
    s.refresh_cooldowns();
    assert!(s.press_skill(riven, 0));
}

#[test]
fn awakening_recast_and_blood_scar_own_their_followup_hits() {
    let mut s = start("0:3:85", 0);
    s.replay();
    let r = s.report();
    assert_eq!(r.begin, [(0., 85), (1638., 85)]);
    assert_eq!(r.costs[1].1, 0);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "finish").count(), 27);
    assert!(!s.world().has("hellbenter"));
    s.reset();
    s.input("A", true);
    s.input("A", false);
    s.advance(70000.);
    assert_eq!(s.report().begin.len(), 2);
    for (id, v, n) in [
        (278, 0, 11),
        (278, 2, 3),
        (318, 1, 4),
        (318, 2, 1),
        (345, 0, 16),
        (345, 1, 16),
    ] {
        let mut a = start(&format!("0:3:{id}"), v);
        a.replay();
        let r = a.report();
        assert_eq!(
            r.hits.iter().filter(|h| h.2 != "bleed").count(),
            n,
            "{id}/{v}"
        );
        assert!(r.missing.is_empty(), "{id}/{v} {:?}", r.missing);
    }
}

#[test]
fn spirit_release_recalls_saya_and_uses_a_separate_freeze_receiver() {
    let mut s = start("0:2:265", 0);
    s.replay();
    let r = s.report();
    assert_eq!(r.objects[0], (78., 20012));
    assert_eq!(r.objects[1], (97.5, 30582));
    assert_eq!(r.hits[0].0, 102.375);
    assert_eq!(r.hits[0].2, "attack");
    let mut q = start("0:2:232", 0);
    // The catalog demo queues Edict earlier than the measured two-window runs.
    let presses: Vec<_> = q
        .scene()
        .inputs
        .iter()
        .filter(|i| i.down)
        .map(|i| (i.key.as_str(), i.time))
        .collect();
    assert_eq!(presses, [("linked", 0.), ("A", 1100.)]);
    q.replay();
    let r = q.report();
    assert_eq!(r.begin, [(0., 36), (1092., 232)]);
    assert_eq!(r.hits.len(), 8);
    assert_eq!(r.hits.iter().filter(|h| h.0 > r.end[1].0).count(), 2);
    assert!(q.world().objects().is_empty());
    for id in [18, 41, 82] {
        let mut a = start(&format!("0:2:{id}"), 0);
        a.replay();
        assert_eq!(a.report().hits.iter().filter(|h| h.2 == "flame").count(), 5);
    }
}

#[test]
fn dark_flame_stacks_have_separate_clocks_and_overflow_hits() {
    let mut s = start("0:2:82", 0);
    // Manual Kalla A followed by Ghost Whip. Skip the catalog demo's X input.
    assert!(s.input("A", true));
    assert!(s.input("A", false));
    s.advance(1565.794);
    assert!(s.press_skill(dnf_core::SkillKey::new(0, 2, 111), 0));
    assert!(s.input("A", false));
    s.advance(7000.);
    let r = s.report();
    assert_eq!(r.objects.iter().filter(|o| o.1 == 109137648).count(), 3);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "flame").count(), 15);
    for v in 0..3 {
        let mut a = start("0:2:44", v);
        a.replay();
        let r = a.report();
        let attacks: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.2 == "attack")
            .map(|h| h.0)
            .collect();
        assert_eq!(attacks.len(), if v == 2 { 18 } else { 9 });
        let stacks: Vec<_> = r
            .objects
            .iter()
            .filter(|o| o.1 == 109137648)
            .map(|o| o.0)
            .collect();
        assert_eq!(stacks, attacks[..3]);
        let overflow = r.objects.iter().find(|o| o.1 == 30582).unwrap().0;
        assert_eq!(overflow, attacks[3]);
        if v == 2 {
            // The fourth window opens three periods after registration.
            // A 5 ms collision interval divides the 19.5 ms step into four.
            let start = r.objects.iter().find(|o| o.1 == 26398).unwrap().0;
            let step = dnf_sim::control::collision_substeps(a.world().base_step(), Some(5.))[0];
            assert_eq!(overflow, start + (3. * 400. / 18. / step).ceil() * step);
        } else {
            assert_eq!(overflow, 502.125);
        }
    }
}

#[test]
fn spirit_fields_own_their_centers_and_cutter_locks_the_original_target() {
    let mut s = start("0:2:75", 0);
    s.play_to(800.);
    assert!(s.report().hits.is_empty());
    s.input("left", true);
    s.advance(5200.);
    assert_eq!(
        s.report().hits.iter().filter(|h| h.2 == "attack").count(),
        10
    );
    let mut k = start("0:2:262", 2);
    k.replay();
    assert_eq!(
        k.report()
            .hits
            .iter()
            .filter(|h| h.2 == "kalla_floor")
            .count(),
        7
    );
    let mut c = start("0:2:263", 2);
    c.replay();
    assert_eq!(c.report().hits.len(), 3);
    assert_eq!(c.report().hits[0].0, 1462.5);
}

#[test]
fn ghost_slash_and_blades_follow_the_target_and_respect_cancel_windows() {
    let mut s = start("0:2:60", 1);
    s.replay();
    assert_eq!(s.report().begin, [(0., 111), (136.5, 60)]);
    assert_eq!(
        s.report().hits.iter().find(|h| h.2 == "attack").unwrap().0,
        1189.5
    );
    for (id, v, total) in [
        (96, 0, 4),
        (96, 1, 2),
        (264, 1, 2),
        (264, 2, 3),
        (267, 1, 1),
    ] {
        let mut a = start(&format!("0:2:{id}"), v);
        a.replay();
        let r = a.report();
        assert_eq!(r.hits.len(), total, "{id}/{v}");
        assert!(r.missing.is_empty(), "{id}/{v} {:?}", r.missing);
    }
    let mut area = start("0:2:267", 2);
    area.play_to(800.);
    assert_eq!(area.world().cooldown(267), 0.);
    area.input("A", true);
    area.input("A", false);
    area.advance(1800.);
    assert_eq!(
        area.report()
            .objects
            .iter()
            .filter(|o| o.1 == 26700)
            .count(),
        2
    );
}

#[test]
fn ghost_awakening_owners_change_attacks_without_restarting_their_animation() {
    let mut s = start("0:2:87", 0);
    s.replay();
    assert_eq!(s.report().hits.iter().filter(|h| h.2 == "swamp").count(), 7);
    for (id, n) in [(242, 18), (342, 9), (343, 26)] {
        let mut a = start(&format!("0:2:{id}"), 0);
        a.replay();
        let r = a.report();
        assert_eq!(r.hits.len(), n, "{id}");
        assert!(r.missing.is_empty(), "{id} {:?}", r.missing);
        if id == 242 {
            assert_eq!(r.objects.iter().filter(|o| o.1 == 25795).count(), 1);
        }
    }
}

#[test]
fn phantoms_recheck_targets_and_finish_at_their_field() {
    let mut s = start("0:2:240", 1);
    // The preset never re-entered action 79 on either side of 800 ms.
    // This exact instant is the existing Rust manual-input boundary.
    s.play_to(800.);
    let paid = s.report().costs;
    assert_eq!(paid.len(), 1);
    assert!(!s.input("A", true));
    s.advance(1800.);
    let r = s.report();
    assert_eq!(r.refused.len(), 1);
    assert_eq!(r.refused[0].1, "cooldown");
    assert_eq!(r.costs, paid);
    assert_eq!(r.objects.iter().filter(|p| p.1 == 17024).count(), 1);
    assert!(!r.objects.iter().any(|p| matches!(p.1, 17028 | 17029)));
    assert!(r.objects.iter().any(|(t, id)| *id == 17027 && *t > 800.));
    s.advance(4500.);
    let r = s.report();
    assert_eq!(r.objects.iter().filter(|p| p.1 == 17028).count(), 1);
    assert_eq!(r.objects.iter().filter(|p| p.1 == 17029).count(), 1);
    assert_eq!(r.costs, paid);
    for v in 0..3 {
        let mut a = start("0:2:240", v);
        a.replay();
        let r = a.report();
        assert_eq!(
            r.hits.iter().filter(|h| h.2 == "attack1").count(),
            if v == 1 { 26 } else { 33 }
        );
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack2").count(), 4);
    }
}

#[test]
fn asura_brands_and_wave_clocks_survive_the_actor_pose() {
    let mut s = start("0:4:47", 0);
    assert_eq!(s.world().var("brands"), 0.);
    s.play_to(500.);
    assert_eq!(s.world().var("brands"), 1.);
    s.advance(7100.);
    assert_eq!(s.world().var("brands"), 2.);
    let mut pulse = start("0:4:52", 0);
    pulse.play_to(1300.);
    assert_eq!(pulse.report().hits.len(), 2);
    pulse.input("A", true);
    pulse.advance(3300.);
    assert_eq!(pulse.report().hits.len(), 2);
    assert!(pulse.world().has("wave"));
    let mut ice = start("0:4:230", 0);
    ice.replay();
    assert_eq!(
        ice.report().objects.iter().filter(|p| p.1 == 25916).count(),
        2
    );
    let hits = ice.report().hits;
    assert_eq!(hits.iter().filter(|h| h.2 == "attack").count(), 5);
    assert_eq!(hits.iter().filter(|h| h.2 == "lightning").count(), 3);
}

#[test]
fn asura_wave_projectiles_have_independent_flight_and_hit_clocks() {
    let mut orb = start("0:4:2", 0);
    let mut empty = orb.scene().clone();
    empty.options["brands"] = serde_json::json!(0);
    let mut denied = Session::new(orb.media().clone(), empty).unwrap();
    assert!(!denied.input("A", true));
    orb.play_to(2400.);
    assert_eq!(orb.world().var("brands"), 0.);
    let h = orb.report().hits;
    assert_eq!(h.iter().filter(|h| h.2 == "attack").count(), 18);
    assert_eq!(h.iter().filter(|h| h.2 == "finish").count(), 1);
    for (id, v, n) in [(50, 0, 3), (51, 1, 1), (334, 1, 1)] {
        let mut s = start(&format!("0:4:{id}"), v);
        s.replay();
        assert_eq!(
            s.report()
                .hits
                .iter()
                .filter(|h| h.2 != "lightning")
                .count(),
            n
        );
    }
}

#[test]
fn asura_lightning_uses_receiver_clocks_and_a_single_finisher() {
    let mut s = start("0:4:57", 0);
    s.replay();
    assert_eq!(
        s.report().hits.iter().filter(|h| h.2 == "attack2").count(),
        7
    );
    let mut empty = s.scene().clone();
    empty.options["targets"] = serde_json::json!([]);
    let mut miss = Session::new(s.media().clone(), empty).unwrap();
    miss.replay();
    assert!(miss.report().objects.iter().all(|e| e.1 != 30582));
    for (id, n) in [(234, 1), (243, 5), (335, 1), (338, 1)] {
        let mut a = start(&format!("0:4:{id}"), 0);
        a.replay();
        assert_eq!(
            a.report().hits.iter().filter(|h| h.2 == "finish").count(),
            n,
            "{id}"
        );
        assert!(
            // Both cues are in skill 335's unresolved list in the source pack.
            a.report().missing.iter().all(|(_, kind, name)| id == 335
                && kind == "voice"
                && matches!(name.as_str(), "ASURA_EOP_CAST" | "BEAMSWDC_HIT")),
            "{id} {:?}",
            a.report().missing
        );
    }
}

#[test]
fn asura_ex_fields_respect_caps_early_input_and_parallel_infusion() {
    let mut ice = start("0:4:100", 1);
    ice.play_to(850.);
    ice.input("A", true);
    ice.advance(1400.);
    let r = ice.report();
    assert_eq!(r.hits.iter().filter(|h| h.2 == "attack").count(), 3);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "finish").count(), 5);
    // Every VP1 pillar bursts, sharing the five-hit receiver cap above.
    assert_eq!(r.objects.iter().filter(|p| p.1 == 20132).count(), 30);
    let mut fire = start("0:4:99", 2);
    fire.play_to(800.);
    fire.input("linked", true);
    fire.advance(2800.);
    assert_eq!(
        fire.report()
            .objects
            .iter()
            .filter(|p| p.1 == 109126667)
            .count(),
        1
    );
    assert_eq!(fire.report().costs.len(), 2);
    assert_eq!(fire.report().motions.len(), 1);
}

#[test]
fn asura_rift_orbit_and_eye_expire_once_and_restore_control() {
    let mut r = start("0:4:62", 2);
    r.play_to(700.);
    assert!(r.world().timer("rift").is_some());
    assert_eq!(r.world().var("brands"), 0.);
    r.play_to(2000.);
    assert!(r.world().timer("rift").is_none() && r.world().active().is_none());
    let mut o = start("0:4:74", 0);
    o.play_to(790.);
    o.input("jump", true);
    o.advance(1000.);
    assert_eq!(
        o.report()
            .objects
            .iter()
            .filter(|p| p.1 == 109073693)
            .count(),
        1
    );
    assert!(o.world().active().is_none());
    let mut s = start("0:4:88", 0);
    s.play_to(900.);
    for _ in 0..3 {
        s.input("linked", true);
    }
    s.advance(1200.);
    s.input("A", true);
    s.advance(800.);
    assert!(s.world().timer("waveEye").is_none());
    for id in [109037712, 38012, 38014, 38015] {
        assert_eq!(s.report().objects.iter().filter(|p| p.1 == id).count(), 1);
    }
}

#[test]
fn vajra_projects_from_above_and_red_volley_can_be_toggled() {
    let mut s = start("0:4:241", 2);
    s.play_to(2400.);
    s.input("linked", true);
    s.advance(4800.);
    assert!(!s.world().flag("waveAttack"));
    assert_eq!(
        s.report().hits.iter().filter(|h| h.2 == "attack1").count(),
        3
    );
    assert_eq!(
        s.report().hits.iter().filter(|h| h.2 == "attack2").count(),
        1
    );
    assert_eq!(
        s.report()
            .objects
            .iter()
            .filter(|o| o.1 == 109126668)
            .count(),
        1
    );
    let mut a = start("0:4:241", 0);
    a.replay();
    assert_eq!(
        a.report().hits.iter().filter(|h| h.2 == "finish3").count(),
        16
    );
}

#[test]
fn swordghost_upper_is_a_learned_extension_and_dance_charges_only_once() {
    let mut s = start("0:5:304", 0);
    s.replay();
    assert_eq!(s.report().hits.len(), 6);
    assert_eq!(s.report().end[0].1, 304);
    assert_eq!(s.report().motions.len(), 4);
    let mut plain = start("0:5:304", 1);
    plain.replay();
    assert_eq!(plain.report().hits.len(), 3);
    let mut dance = start("0:5:302", 1);
    dance.replay();
    let r = dance.report();
    assert_eq!(r.costs.iter().map(|p| p.2).sum::<i64>(), 5);
    assert_eq!(r.hits.len(), 3);
    assert_eq!(r.motions.len(), 3);
    assert!(r.refused.is_empty());
}

#[test]
fn swordghost_step_tracks_contacts_then_releases_linked_cuts() {
    let mut s = start("0:5:283", 0);
    s.replay();
    assert_eq!(s.report().hits.len(), 3);
    assert!(s.report().hits[0].0 > s.report().end[0].0);
    let mut link = start("0:5:337", 2);
    link.replay();
    let r = link.report();
    assert_eq!(r.hits.len(), 9);
    assert_eq!(r.end[0].2, "parallel");
    assert_eq!(r.actor[0], 1013.);
    let mut cancel = start("0:5:283", 0);
    cancel.input("A", true);
    cancel.advance(120.);
    cancel.input("jump", true);
    assert!(cancel.world().active().is_none());
}

#[test]
fn separated_spirit_carries_its_own_pose_and_retrace_window() {
    let mut s = start("0:5:285", 0);
    assert!(!s.input("A", true));
    s.replay();
    assert_eq!(s.world().actor().pose.x, 1063.);
    assert_eq!(s.world().actor().pose.y, 255.);
    let mut quad = start("0:5:287", 0);
    quad.replay();
    assert_eq!(quad.report().hits.len(), 5);
    let mut unevolved = start("0:5:336", 1);
    unevolved.replay();
    assert_eq!(unevolved.report().hits.len(), 4);
    assert!(quad.world().objects().is_empty());
}

#[test]
fn swordghost_remote_slashes_resolve_only_after_the_spirit_appears() {
    let mut s = start("0:5:298", 1);
    s.replay();
    let r = s.report();
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.states[0].1, "overpower");
    assert_eq!(r.states[0].0, r.hits[0].0);
    let mut spin = start("0:5:294", 1);
    spin.replay();
    assert_eq!(
        spin.report()
            .hits
            .iter()
            .filter(|h| h.2 == "darkwind")
            .count(),
        20
    );
    let mut wind = start("0:5:301", 2);
    wind.replay();
    assert_eq!(wind.report().end[0].2, "parallel");
    assert_eq!(
        wind.report()
            .hits
            .iter()
            .filter(|h| h.2 == "addwindattack")
            .count(),
        3
    );
    assert!(wind.world().has("phantomWind"));
}

#[test]
fn joint_slashes_can_recall_a_spirit_and_release_their_victim() {
    let mut s = start("0:5:291", 0);
    s.input("linked", true);
    s.advance(195.);
    s.input("A", true);
    s.advance(1800.);
    assert_eq!(
        s.report().hits.iter().filter(|h| h.2 == "attack2").count(),
        1
    );
    assert!(s.report().objects.iter().all(|o| o.1 != 26809));
    let mut joint = start("0:5:297", 0);
    joint.replay();
    assert_eq!(joint.report().hits.len(), 4);
    let mut hidden = start("0:5:303", 0);
    hidden.replay();
    assert_eq!(hidden.report().hits.len(), 4);
    assert_eq!(hidden.world().actor().pose.dir, -1);
    assert!(
        !hidden.world().targets()[0]
            .statuses
            .contains_key("overpower")
    );
}

#[test]
fn swordghost_awakenings_preserve_interleaved_contacts_and_caster_stops() {
    let mut pair = start("0:5:337", 0);
    pair.replay();
    let r = pair.report();
    assert_eq!(r.hits.len(), 12);
    // All four live target windows place the spirit's fourth hit first.
    assert_eq!(r.hits[7].2, "vsattack");
    assert_eq!(r.hits[8].2, "bsattack");
    assert!(r.hits[7].0 < r.hits[8].0);
    let mut solo = start("0:5:337", 1);
    solo.replay();
    assert_eq!(solo.report().hits.len(), 7);
    assert_eq!(solo.report().end[0].2, "parallel");
    let mut final_cast = start("0:5:344", 0);
    final_cast.replay();
    let r = final_cast.report();
    assert_eq!(r.hits.len(), 19);
    assert_eq!(r.hits.last().unwrap().2, "finish_exp");
}

#[test]
fn weaponmaster_voice_and_sword_trails_follow_the_active_weapon() {
    let mut s = start("0:1:12", 0);
    s.replay();
    let r = s.report();
    assert!(
        r.effects
            .iter()
            .any(|e| e.1.ends_with("/shortweaponupperslash.ani"))
    );
    assert_eq!(r.voices[1].0, r.hits[0].0);
    let mut slash = start("0:1:8", 1);
    slash.replay();
    assert_eq!(
        slash
            .report()
            .voices
            .iter()
            .filter(|v| v.1.starts_with("WAVE_CAST_SWORD_WHOOSH"))
            .count(),
        7
    );
}

#[test]
fn weaponmaster_can_counter_only_after_a_back_hit_and_chain_a_flow_stance() {
    let mut s = start("0:1:7", 0);
    assert!(!s.input("A", true));
    s.input("A", false);
    assert!(s.input("linked", true));
    s.advance(78.);
    assert!(s.input("A", true));
    s.advance(750.);
    assert_eq!(s.report().hits.len(), 1);
    assert_eq!(s.world().actor().hp, 9500);
    for (v, id, hits) in [(0, 107, 4), (1, 108, 1), (2, 109, 4), (3, 110, 0)] {
        let mut s = start("0:1:105", v);
        s.replay();
        let r = s.report();
        assert_eq!(r.begin[1].1, id);
        assert_eq!(r.hits.len(), hits);
        assert!(r.refused.is_empty());
        assert_eq!(s.world().actor().pose.z, 0.);
    }
}

#[test]
fn flow_mind_rise_repeats_only_the_opening_light_sword_draws() {
    let source = start("0:1:109", 0);
    for (weapon, hit) in [("light", true), ("light", false), ("katana", false)] {
        let mut scene = source.scene().clone();
        scene.options["weapon"] = weapon.into();
        if !hit {
            scene.options["targets"] = serde_json::json!([]);
        }
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.actor[2], 0.);
        assert_eq!(r.hits.len(), if hit { 4 } else { 0 });
        let start = r.motions[1].0;
        if weapon == "light" {
            assert_eq!(r.objects, [(start, 109061806)]);
        }
        for name in ["effect_dodge_light_sword.ani", "line_dodge_light_sword.ani"] {
            let times = |events: &[(f64, String)]| {
                events
                    .iter()
                    .filter(|e| e.1.ends_with(name))
                    .map(|e| e.0)
                    .collect::<Vec<_>>()
            };
            let created = times(&r.effects);
            let released = times(&r.releases);
            if weapon == "light" {
                assert_eq!(created, [start, start]);
                assert_eq!(released.len(), 2);
                assert!(released[0] > start);
                assert_eq!(released[0], released[1]);
            } else {
                assert!(created.is_empty() && released.is_empty());
            }
        }
    }
}

#[test]
fn flow_mind_clash_keeps_hit_cadence_while_the_ground_slide_pauses() {
    let source = start("0:1:107", 0);
    for dir in [-1, 1] {
        for hit in [false, true] {
            let mut scene = source.scene().clone();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if hit {
                serde_json::json!([{"dx": 100, "mode": "lock"}])
            } else {
                serde_json::json!([])
            };
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            let x = s.world().actor().pose.x;
            let forward = |d: f64| x + dir as f64 * d;
            s.play_to(156.);
            assert_eq!(
                s.world().actor().pose.x,
                forward(if hit { 51. } else { 52. })
            );
            if !hit {
                s.play_to(370.5);
                assert_eq!(s.world().actor().pose.x, forward(63.));
                s.play_to(390.);
                assert_eq!(s.world().actor().pose.x, forward(64.));
            }
            s.play_to(546.);
            assert_eq!(s.world().active().unwrap().frame, 8);
            s.play_to(780.);
            let r = s.report();
            assert_eq!(r.actor[0], forward(64.));
            assert_eq!(r.actor[2], 0.);
            assert_eq!(r.end[0].0, if hit { 663. } else { 604.5 });
            assert_eq!(r.contacts.len(), r.hits.len());
            let times: Vec<_> = r.contacts.iter().map(|e| e.0).collect();
            if hit {
                assert_eq!(times, [151.125, 204.75, 253.5, 302.25]);
            } else {
                assert!(times.is_empty());
            }
        }
    }
}

#[test]
fn weaponmaster_switch_buffs_and_twin_blades_are_owned_by_the_current_weapon() {
    let mut s = start("0:1:246", 0);
    s.replay();
    assert_eq!(s.world().actor().weapon, "short");
    let r = s.report();
    assert_eq!(r.begin[0].1, 246);
    assert_eq!(r.hits.len(), 3);
    assert_eq!(r.objects[0].1, 25952);
    let mut s = start("0:1:67", 1);
    s.replay();
    assert_eq!(s.report().hits.len(), 6);
    let mut s = start("0:1:9", 1);
    s.replay();
    let r = s.report();
    assert_eq!(r.hits.len(), 2);
    assert_eq!(r.buffs.len(), 1);
    assert_eq!(r.end[0].0, 541.125);
}

#[test]
fn weaponmaster_dashes_reset_hits_by_frame_and_wave_excludes_the_sword_victim() {
    let mut s = start("0:1:68", 0);
    s.replay();
    assert_eq!(s.report().hits.len(), 5);
    assert_eq!(s.world().actor().pose.x, 801.);
    let mut s = start("0:1:97", 2);
    s.replay();
    let r = s.report();
    assert_eq!(r.contacts.len(), 1);
    assert_eq!(r.hits[0].2, "attack1");
    assert_eq!(r.hits[1..].len(), 20);
    assert!(r.hits[1..].iter().all(|h| h.2 == "attack3"));
    assert_eq!(r.objects[0].1, 20064);
    assert_eq!(s.world().cooldown(97), 0.);
    let mut s = start("0:1:98", 2);
    s.replay();
    assert_eq!(s.world().actor().pose.dir, 1);
    assert_eq!(s.report().hits.len(), 3);
}

#[test]
fn light_sword_charge_crash_substeps_hit_stops_and_keeps_the_dash_distance() {
    let source = start("0:1:68", 0);
    for dir in [-1, 1] {
        for hit in [true, false] {
            let mut scene = source.scene().clone();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if hit {
                serde_json::json!([{"dx": 100, "mode": "lock"}])
            } else {
                serde_json::json!([])
            };
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            let x = s.world().actor().pose.x;
            s.replay();
            let r = s.report();
            let upper = if hit { 351. } else { 214.5 };
            assert_eq!(r.actor[0], x + 188. * dir as f64);
            assert_eq!(r.motions[1].0, upper);
            assert_eq!(r.objects, [(upper, 25536)]);
            assert_eq!(r.removals, [(if hit { 955.5 } else { 819. }, 25536)]);
            assert_eq!(r.end[0].0, if hit { 624. } else { 424.125 });
            let times: Vec<_> = r.contacts.iter().map(|e| e.0).collect();
            if hit {
                assert_eq!(times, [19.5, 68.25, 131.625, 195., 355.875]);
                assert_eq!(r.hits[4].2, "attack2");
            } else {
                assert!(times.is_empty());
            }
            assert_eq!(r.hits.len(), times.len());
        }
    }
}

#[test]
fn light_sword_draw_keeps_the_first_contact_and_releases_the_wave_after_recovery() {
    let source = start("0:1:97", 0);
    for hit in [true, false] {
        let mut scene = source.scene().clone();
        if !hit {
            scene.options["targets"] = serde_json::json!([]);
        }
        let mut s = Session::new(source.media().clone(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(r.motions[1].0, 253.5);
        assert_eq!(r.contacts.len(), usize::from(hit));
        if hit {
            assert_eq!(r.contacts[0].0, 273.);
            assert_eq!(r.hits[0].2, "attack1");
            assert_eq!(r.hits[1..].len(), 20);
            assert!(r.hits[1..].iter().all(|h| h.2 == "attack3"));
        } else {
            assert!(r.hits.is_empty() && r.states.is_empty());
        }
        assert_eq!(r.objects, [(if hit { 390. } else { 326.625 }, 20064)]);
        assert_eq!(r.end[0].0, if hit { 614.25 } else { 550.875 });
        assert_eq!(r.removals, [(if hit { 1365. } else { 1306.5 }, 20064)]);
    }
}

#[test]
fn weaponmaster_hold_uses_milliseconds_and_tornado_lives_past_the_dash() {
    let mut s = start("0:1:97", 0);
    assert!(s.input("A", true));
    s.advance(500.);
    assert_eq!(s.world().active().unwrap().index, 0);
    s.input("A", false);
    s.advance(500.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 1);
    assert_eq!(r.hits.len(), 2);
    assert_eq!(r.hits[0].2, "attack1");
    assert_eq!(r.hits[1].2, "attack3");
    let mut s = start("0:1:72", 1);
    s.replay();
    let r = s.report();
    // Both VP1 captures finish the 13 main hits before recovery. The
    // twister continues drawing independently of the shock ticks.
    let main: Vec<_> = r.hits.iter().filter(|h| h.2 != "attack4").collect();
    assert_eq!(main.len(), 13);
    assert!(main.last().unwrap().0 < r.end[0].0);
    assert!(
        r.removals
            .iter()
            .any(|&(ms, id)| id == 25534 && ms > r.end[0].0)
    );
}

#[test]
fn sword_dance_preserves_deferred_shadow_contacts_after_caster_recovery() {
    // Keep the original bag scenario. At +100, the third unscaled wave
    // has passed its victim. Only the larger VP1 wave still overlaps it.
    for (v, finish, hits, last) in [
        (0, 1330.875, 32, 1467.375),
        (1, 1330.875, 47, 1755.),
        (2, 214.5, 32, 1335.75),
    ] {
        let mut s = start("0:1:73", v);
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), hits);
        assert_eq!(r.contacts.len(), hits + if v == 1 { 4 } else { 0 });
        assert_eq!(r.end[0].0, finish);
        let tail = r.hits.last().unwrap();
        assert_eq!((tail.0, tail.2.as_str()), (last, "attack2_sol"));
        assert!(tail.0 > finish && tail.3 > 0);
        assert_eq!(r.objects.len(), r.removals.len());
        assert_eq!(r.states.len(), usize::from(v == 1));
        if v == 1 {
            assert_eq!(r.targets, [("1".into(), 47)]);
            assert!(r.hits.iter().all(|h| h.3 == 1));
            assert_eq!(r.motions.len(), 25);
            assert_eq!(r.objects[1], (r.motions[1].0, 20035));
            assert!((r.motions[24].0 - 1047.).abs() < 12.);
            let wave: Vec<_> = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack2")
                .map(|h| h.0)
                .collect();
            assert_eq!(wave.len(), 3);
            for (ms, native) in wave.iter().zip([1173., 1466., 1757.]) {
                assert!((ms - native).abs() < 20., "{wave:?}");
            }
            assert!((r.hits.last().unwrap().0 - 1764.).abs() < 25.);
        }
    }
}

#[test]
fn invisible_sword_cut_registers_two_ground_pairs_and_only_one_front_layer() {
    let mut s = start("0:1:113", 0);
    let home = s.world().actor().pose;
    s.play_to(156.);
    let r = s.report();
    let draws: Vec<_> = r
        .effects
        .iter()
        .map(|(ms, path)| (*ms, path.rsplit('/').next().unwrap()))
        .collect();
    assert_eq!(
        draws,
        [
            (0., "startback_00.ani"),
            (0., "startfloor_00.ani"),
            (0., "startfront_18.ani"),
            (4.875, "startback_00.ani"),
            (4.875, "startfloor_00.ani"),
        ]
    );
    let floor: Vec<_> = s
        .world()
        .effects()
        .iter()
        .filter(|fx| fx.track.motion.clock.path.ends_with("/startfloor_00.ani"))
        .collect();
    assert_eq!(floor.len(), 2);
    for fx in floor {
        let p = fx.track.pose;
        assert_eq!((p.x, p.y, p.z, fx.depth), (home.x, home.y, 0., -3));
    }
    s.play_to(720.);
    assert_eq!(s.report().releases.len(), 5);
    assert!(s.world().effects().is_empty());
    assert_eq!(s.world().objects().len(), 1);
    s.reset();
    s.advance(3200.);
    assert!(s.world().objects().is_empty() && s.report().hits.is_empty());
}

#[test]
fn invisible_sword_cut_pauses_its_animation_only_for_successful_contacts() {
    let source = start("0:1:113", 0);
    for step in [4.2, 19.5] {
        for (dir, hit) in [(1, true), (-1, true), (1, false)] {
            let mut scene = source.scene().clone();
            scene.options["stepMs"] = step.into();
            scene.options["dir"] = dir.into();
            // The 7142 bag stays to the right even when the actor turns left.
            scene.options["targets"] = if hit {
                serde_json::json!([{"dx": dir * 100, "mode": "lock"}])
            } else {
                serde_json::json!([])
            };
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            s.replay();
            let r = s.report();
            let &[(a, 109054733), (b, 109054734)] = r.objects.as_slice() else {
                panic!("unexpected slash objects: {:?}", r.objects);
            };
            // The CreateFinish marker is 32 frames into slash A.
            let due = a + 32. * 40. + if hit { 13. * 20. } else { 0. };
            assert!((b - due).abs() <= 2. * step, "{step} {:?}", r.objects);
            assert_eq!(r.removals.len(), 2);
            assert!(s.world().objects().is_empty());
            let audio: Vec<_> = r
                .voices
                .iter()
                .filter(|v| v.1 == "INVISIBLE_SWORDCUT_EXP")
                .map(|v| v.0)
                .collect();
            assert_eq!(audio, [b]);
            if !hit {
                assert!(r.contacts.is_empty() && r.hits.is_empty());
                continue;
            }
            assert_eq!((r.contacts.len(), r.hits.len()), (15, 15));
            for (i, contact) in r.contacts[1..14].iter().enumerate() {
                let due = a + 80. + 100. * i as f64;
                assert!(
                    (contact.0 - due).abs() <= 2. * step,
                    "{step} {i} {contact:?}"
                );
            }
            let last = r.contacts[14].0;
            assert!((last - b - 80.).abs() <= step, "{step} {last} {b}");
            if step == 19.5 {
                assert_eq!((a, b, last), (297.375, 1852.5, 1950.));
            }
        }
    }
}

#[test]
fn weaponmaster_final_weapons_use_scene_time_and_link_the_selected_awakening() {
    let mut s = start("0:1:113", 0);
    s.replay();
    assert_eq!(s.report().hits.len(), 15);
    for (v, id) in [(0, 86), (1, 245)] {
        let mut s = start("0:1:114", v);
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), 14);
        assert_eq!(r.objects.len(), 5);
        let layers = r
            .effects
            .iter()
            .filter(|(_, path)| path.contains("newcertainextermination"))
            .collect::<Vec<_>>();
        assert_eq!(layers.len(), 4);
        assert!(layers[..3].iter().all(|(at, _)| *at == 0.));
        assert!(layers[3].1.ends_with("end_00.ani"));
        assert!((r.hits.last().unwrap().0 - 5288.).abs() < 20.);
        assert_eq!(layers[3].0, r.end[0].0);
        assert!((layers[3].0 - 6000.).abs() < 20.);
        assert!(
            r.releases.iter().any(|(at, name)| {
                name == &layers[3].1 && (at - layers[3].0 - 1180.).abs() < 20.
            })
        );
        for (_, path) in &layers[..3] {
            assert!(
                r.releases
                    .iter()
                    .any(|(at, name)| name == path && *at <= 6080.)
            );
        }
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(s.world().cooldown(id) > 100000.);
    }
}

#[test]
fn weaponmaster_delayed_cuts_require_a_real_mark_and_misses_shorten_the_cooldown() {
    let mut s = start("0:1:235", 2);
    s.replay();
    // Both 8 s VP2 samples have two bound resolutions. The four subsequent
    // 235/30582 receiver writes are periodic, with no new blade contacts.
    use dnf_sim::world::EventKind;
    let mut owners = std::collections::BTreeMap::new();
    let mut cuts = Vec::new();
    let mut periodic = Vec::new();
    for e in s.events() {
        match &e.kind {
            EventKind::Register { object, .. } => {
                owners.insert(e.entity, *object);
            }
            EventKind::Write { key, target, .. } => {
                assert_eq!(e.skill, s.scene().key);
                assert_eq!(target, "1");
                if key == "attack4" {
                    periodic.push(owners[&e.entity]);
                } else {
                    cuts.push((owners[&e.entity], key.as_str()));
                }
            }
            _ => {}
        }
    }
    assert_eq!(cuts, [(30582, "attack2"), (109128388, "attack_sol")]);
    assert_eq!(periodic, [30582; 4]);
    let mut scene = s.scene().clone();
    scene.options["targets"] = serde_json::json!([]);
    let mut empty = Session::new(s.media().clone(), scene).unwrap();
    empty.input("A", true);
    empty.input("A", false);
    empty.advance(700.);
    assert!(empty.report().objects.is_empty());
    assert!((3500.0..4000.).contains(&empty.world().cooldown(235)));
    for v in 0..=2 {
        let mut s = start("0:1:258", v);
        s.replay();
        let r = s.report();
        let keys: Vec<_> = r.hits.iter().map(|h| h.2.as_str()).collect();
        if v == 2 {
            assert_eq!(keys, ["attack3"]);
        } else {
            assert_eq!(keys.len(), 7);
            assert_eq!(keys[0], "attack1");
            assert_eq!(keys[1..6], ["attack2"; 5]);
            assert_eq!(keys[6], "attack3");
        }
        assert_eq!(r.objects[0].1, 26051);
        assert_eq!(r.objects[1..].len(), if v == 2 { 1 } else { 6 });
        assert!(r.objects[1..].iter().all(|o| o.1 == 30582));
    }
}

#[test]
fn meteor_swords_keep_the_original_jump_and_rain_outside_vp2() {
    for (v, n) in [(0, 26), (1, 39)] {
        let mut s = start("0:1:236", v);
        s.replay();
        let r = s.report();
        assert_eq!(
            r.objects
                .iter()
                .filter(|x| (25621..=25626).contains(&x.1))
                .count(),
            38
        );
        assert_eq!(r.hits.len(), n);
        assert_eq!(s.world().actor().pose.z, 0.);
        assert_eq!(r.objects[0].1, 25524);
        assert_eq!(r.objects.len(), 39);
        assert!(r.effects.iter().all(|(_, p)| !p.contains("/vpoption/")));
    }
}

#[test]
fn meteor_vp2_summons_eight_swords_and_recovers_before_the_first_drop() {
    let mut s = start("0:1:236", 2);
    s.play_to(100.);
    let body = s.world().active().unwrap();
    assert!(
        body.motion
            .clock
            .path
            .ends_with("/meteorswordcpbody_body.ani")
    );
    assert!((body.rate - 1.188).abs() < 1e-6);
    let ready = s.world().effects();
    assert_eq!(ready.len(), 16);
    assert!(ready.iter().all(|fx| fx.track.rate == 1.));
    s.play_to(950.);
    assert!(s.world().active().is_none());
    assert!(s.report().objects.is_empty());
    s.play_to(6000.);
    let r = s.report();
    // The 44 collisions are still the 38 blades, 3 sky swords and 3
    // shockwaves. At 6 s the light sword has also paid 10 passive ticks.
    assert_eq!((r.contacts.len(), r.hits.len()), (44, 54));
    let mut direct = [0; 3];
    let mut ticks = Vec::new();
    for e in s.events() {
        if let dnf_sim::world::EventKind::Write { key, .. } = &e.kind {
            match (e.skill.id, key.as_str()) {
                (236, "attack2") => direct[0] += 1,
                (236, "attack4") => direct[1] += 1,
                (236, "attack5") => direct[2] += 1,
                (239, "attack3") => ticks.push(e.time),
                other => panic!("unexpected 236 payment {other:?}"),
            }
        }
    }
    assert_eq!(direct, [38, 3, 3]);
    assert_eq!(ticks.len(), 10);
    assert!((1300.0..1350.).contains(&ticks[0]));
    assert!((5800.0..5880.).contains(&ticks[9]));
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    let count = |id| r.objects.iter().filter(|o| o.1 == id).count();
    assert_eq!(
        (count(109128341), count(109128377), count(25951)),
        (3, 38, 3)
    );
    assert_eq!(r.objects.len(), 44);
    assert!((980.0..1080.).contains(&r.objects[0].0));
    assert_eq!(r.objects[0].1, 109128341);
    for event in s.events() {
        if let dnf_sim::world::EventKind::Register {
            object: 109128377,
            path,
        } = &event.kind
        {
            assert!(path.contains("/vpoption/meteorswordvpattack"), "{path}");
        }
    }
    // Both the occupied and empty 7142 trials registered and released these 94 draws.
    let draws = |suffix: &str| {
        r.effects
            .iter()
            .filter(|(_, p)| p.ends_with(suffix))
            .count()
    };
    for letter in 'a'..='h' {
        assert_eq!(draws(&format!("meteorswordcpreadysword{letter}_00.ani")), 1);
    }
    assert_eq!(draws("meteorswordcpeffect_00.ani"), 8);
    for side in ["front", "bottom"] {
        assert_eq!(draws(&format!("meteorswordvpattack{side}_00.ani")), 38);
        assert_eq!(draws(&format!("meteorswordvpattackfinish{side}_00.ani")), 1);
    }
    assert_eq!(draws("bigswordboom_01.ani"), 3);
    assert_eq!((r.effects.len(), r.releases.len()), (97, 97));
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn meteor_vp2_shortcut_aims_at_the_strongest_target_or_forward_in_an_empty_room() {
    let source = start("0:1:236", 0);
    for dir in [-1, 1] {
        for empty in [false, true] {
            let mut scene = source.scene().clone();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = if empty {
                serde_json::json!([])
            } else {
                serde_json::json!([
                    {"dx": -200, "hp": 10, "mode": "lock"},
                    {"dx": 240, "hp": 1000, "mode": "lock"}
                ])
            };
            let mut s = Session::new(source.media().clone(), scene).unwrap();
            let home = s.world().actor().pose;
            assert!(s.press_skill(source.scene().key, 2));
            s.input("A", false);
            s.advance(1120.);
            let first = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(109128341))
                .unwrap()
                .track
                .from;
            let dx = if empty { 180. } else { 240. };
            assert_eq!((first.x, first.y), (home.x + dx * dir as f64, home.y));
            s.advance(5000.);
            let r = s.report();
            assert_eq!(r.contacts.len(), if empty { 0 } else { 44 });
            assert!(r.contacts.iter().all(|(_, id)| id == "2"));
            assert_eq!(r.objects.len(), 44);
            assert_eq!((r.effects.len(), r.releases.len()), (97, 97));
        }
    }
}

#[test]
fn meteor_vp2_interrupt_before_launch_leaves_no_delayed_rain() {
    let mut s = start("0:1:236", 2);
    s.play_to(200.);
    assert!(s.input("interrupt", true));
    s.advance(5000.);
    let r = s.report();
    assert!(r.objects.is_empty() && r.hits.is_empty());
    assert_eq!((r.effects.len(), r.releases.len()), (16, 16));
}

#[test]
fn tempest_reuses_a_single_ring_and_restores_position_even_after_interrupt() {
    let mut s = start("0:1:86", 0);
    let home = s.world().actor().pose;
    s.input("A", true);
    s.advance(2500.);
    assert_eq!(s.world().objects().len(), 1);
    assert_ne!(s.world().actor().pose.x, home.x);
    for draw in s.world().effects() {
        let t = &draw.track;
        if t.motion.clock.path.ends_with("/swordairglow.ani") {
            assert!(t.elapsed < t.motion.clock.duration_ms);
        }
    }
    assert!(s.input("interrupt", true));
    assert!(s.world().objects().is_empty());
    assert!(s.world().effects().iter().all(|fx| {
        let path = &fx.track.motion.clock.path;
        !path.contains("/hundredsword/swordair") && !path.contains("/hundredsword/swordland")
    }));
    assert_eq!(s.world().actor().pose.x, home.x);
    assert_eq!(s.world().actor().pose.y, home.y);
    s.reset();
    s.replay();
    let report = s.report();
    assert_eq!(report.hits.len(), 26);
    assert_eq!(report.objects.len(), 1);
    // Keep the previous 200 draws distinct from the gathering lights,
    // pre-ring swords, moving silhouettes, pickup bursts and ground dust.
    let mut added = 0;
    for (name, expected) in [
        ("/light3.ani", 8),
        ("/flash1.ani", 1),
        ("/flash2.ani", 1),
        ("/flash3.ani", 1),
        ("/swordspread1.ani", 24),
        ("/swordspread2.ani", 24),
        ("/hundredswordmoveslash", 24),
        ("/sworddisappear1.ani", 24),
        ("/sworddisappear2.ani", 24),
        ("/dust.ani", 12),
    ] {
        let count = report
            .effects
            .iter()
            .filter(|(_, p)| p.contains(name))
            .count();
        assert_eq!(count, expected, "{name}");
        added += count;
    }
    assert_eq!(report.effects.len() - added, 200);
    assert_eq!(report.releases.len(), report.effects.len());
    for layer in [
        "swordairglow.ani",
        "swordair1.ani",
        "swordair2.ani",
        "swordlandglow2.ani",
        "swordlandglow1.ani",
        "swordland1.ani",
        "swordland2.ani",
    ] {
        let draws = report.effects.iter().filter(|(_, p)| p.ends_with(layer));
        assert_eq!(draws.count(), 12, "{layer}");
    }
}

#[test]
fn handling_sword_uses_a_finite_reserve_and_only_one_finisher() {
    use dnf_sim::world::EventKind;
    for (key, v, shots, restored, hits) in [
        ("0:1:245", 0, 1, 5, 18),
        ("0:1:245", 1, 30, 0, 46),
        ("0:1:324", 3, 30, 0, 46),
    ] {
        let mut s = start(key, v);
        s.replay();
        let r = s.report();
        assert_eq!(r.objects.iter().filter(|o| o.1 == 25577).count(), 1);
        assert_eq!(r.objects.iter().filter(|o| o.1 == 25578).count(), 1);
        let end = r.removals.iter().find(|o| o.1 == 25578).unwrap().0;
        // The preset X and automatic barrage still spawn distinct projectiles.
        // Count these separately from both sets of stationary swords. Live
        // 67 and 114 launches reuse their guards and have dedicated tests.
        let mut counts = [0; 3];
        for event in s.events() {
            if let EventKind::Register {
                object: 25576,
                path,
            } = &event.kind
            {
                if path.ends_with("handlingsword_flyingsword_eff_b.ani") {
                    assert!(event.time < end);
                    counts[1] += 1;
                } else {
                    assert!(path.contains("handlingsword_stand_sword_normal_"));
                    counts[if event.time < end { 0 } else { 2 }] += 1;
                }
            }
        }
        assert_eq!(counts, [5, shots, restored], "{key} variant {v}");
        let by_key = |key: &str| r.hits.iter().filter(|hit| hit.2 == key).count();
        assert_eq!(by_key("attack"), usize::from(v == 0));
        assert_eq!(by_key("attack1"), shots);
        assert_eq!(by_key("attack2"), 14);
        assert_eq!(by_key("attack3"), 2);
        assert_eq!(r.hits.len(), hits);
        assert!(!s.world().has("swords"));
    }
}

#[test]
fn striker_low_kicks_do_not_repay_their_own_direct_target_and_uppercut_slides() {
    for (id, object) in [
        (4, 26803),
        (6, 26802),
        (39, 26802),
        (91, 26802),
        (452, 26802),
    ] {
        let mut s = start(&format!("1:2:{id}"), 0);
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), 1);
        assert_eq!(r.objects[0].1, object);
    }
    for v in [0, 1] {
        let mut s = start("1:2:34", v);
        s.replay();
        assert_eq!(
            s.report().costs[0].3.unwrap(),
            if v == 0 { 1800. } else { 2000. }
        );
        // Mastery and the direct cast share the same motion-clock slide.
        assert_eq!(s.world().actor().pose.x, 769.);
    }
}

#[test]
fn striker_training_covers_jump_kick_dash_followups_and_low_mp() {
    for (id, v, hits) in [
        (174, 0, 1),
        (174, 1, 1),
        (174, 2, 1),
        (85, 0, 5),
        (85, 1, 3),
    ] {
        let mut s = start(&format!("1:2:{id}"), v);
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), hits);
        assert_eq!(s.world().actor().pose.z, 0.);
        if id == 85 {
            assert_eq!(r.costs.len(), hits - 1);
        }
    }
    let s = start("1:2:85", 0);
    let mut scene = s.scene().clone();
    scene.options["mp"] = serde_json::json!(80);
    let mut s = Session::new(s.media().clone(), scene).unwrap();
    s.replay();
    assert_eq!(s.world().actor().mp, 28);
    assert!(s.report().refused.iter().any(|r| r.1 == "mp"));
}

#[test]
fn striker_armor_leap_and_rebound_obey_cast_time_and_recovery() {
    let mut s = start("1:2:20", 1);
    assert!(!s.input("A", true));
    s.input("resetCD", true);
    s.input("A", false);
    assert!(s.input("A", true));
    s.advance(600.);
    assert!(s.world().has("superArmor"));
    assert!(s.input("linked", true));
    assert!(s.world().actor().hp > 9500);
    let mut leap = start("1:2:175", 0);
    leap.input("A", true);
    leap.advance(300.);
    leap.input("A", false);
    assert!(leap.world().has("leap"));
    assert!(leap.input("A", true));
    assert!(!leap.world().has("leap"));
    let mut sit = start("1:2:190", 0);
    assert!(sit.input("A", true));
    sit.advance(800.);
    assert!(sit.world().active().is_some());
    sit.input("A", false);
    sit.advance(50.);
    assert!(sit.world().has("rising"));
}

#[test]
fn fighter_decoys_block_projectiles_and_suplex_only_carries_mobile_targets() {
    let mut s = start("1:2:8", 0);
    s.input("A", true);
    s.advance(550.);
    assert_eq!(s.world().objects().len(), 10);
    assert!(s.input("linked", true));
    assert_eq!(s.world().actor().hp, 10000);
    s.advance(250.);
    assert_eq!(s.world().objects().len(), 9);
    let mut s = start("1:2:9", 0);
    s.replay();
    assert!(s.report().hits.is_empty());
    let mut scene = s.scene().clone();
    scene.options["targets"] = serde_json::json!([{"dx":60,"mode":"mobile"}]);
    let mut s = Session::new(s.media().clone(), scene).unwrap();
    s.replay();
    assert_eq!(s.report().hits.len(), 1);
    assert_eq!(s.report().objects[0].1, 109115274);
    assert!(!s.world().targets()[0].statuses.contains_key("grab"));
}

#[test]
fn rising_fist_queues_both_air_followups_until_the_first_rising_update() {
    for (id, hits, landing, x) in [(17, 8, 4967.625, 613.), (58, 4, 1735.5, 928.)] {
        let mut s = start(&format!("1:2:{id}"), 0);
        s.input("linked", true);
        s.advance(78.);
        s.input("A", true);
        s.advance(6000.);
        let r = s.report();
        assert_eq!(r.begin, vec![(0., 83), (229.125, id)]);
        assert_eq!(r.end[0].2, "shift");
        assert_eq!(r.hits.len(), hits, "{id} {:?}", r.hits);
        assert_eq!(r.end[1].0, landing);
        assert_eq!(s.world().actor().pose.x, x);
        assert_eq!(s.world().actor().pose.z, 0.);
    }
}

#[test]
fn striker_focus_is_spent_once_and_the_two_charges_recover_in_order() {
    let mut s = start("1:2:19", 2);
    s.input("A", true);
    s.advance(350.);
    assert!(s.world().has("concentration"));
    s.input("linked", true);
    s.advance(900.);
    assert!(!s.world().has("concentration"));
    assert_eq!(s.report().objects, vec![(399.75, 26806), (399.75, 109128461)]);
    assert_eq!(s.report().hits.len(), 2);
    assert_eq!(s.world().cooldown(102), 0.);
    s.input("linked", true);
    s.advance(950.);
    assert!(s.world().cooldown(102) > 10000.);
    assert_eq!(s.report().hits.len(), 3);
    s.input("linked", true);
    assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
    s.advance(11000.);
    assert_eq!(s.world().cooldown(102), 0.);
}

#[test]
fn six_profession_damage_above_the_training_floor() {
    // Original trial inputs with both final target factors set to 1.
    // They exercise percentage and independent attacks without the 1 HP floor.
    for (key, variant, damage) in [
        ("0:3:103", 0, 11521060),
        ("0:2:111", 0, 810016),
        ("0:4:21", 0, 717463),
        ("0:5:282", 0, 377470),
        ("0:1:72", 0, 1117866),
        ("1:2:47", 1, 390232),
        ("1:2:19", 0, 4989012),
    ] {
        let s = start(key, variant);
        let mut scene = s.scene().clone();
        scene.options["stats"] = serde_json::json!({"targetFactor":1,"finalFactor":1});
        scene.options["criticalChance"] = 0.into();
        let mut s = Session::new(s.media().clone(), scene).unwrap();
        s.input("A", true);
        s.advance(39.);
        s.input("A", false);
        s.advance(1250.);
        assert_eq!(s.report().hits[0].3, damage, "{key}");
    }
}

#[test]
fn striker_shift_commits_only_after_a_valid_follow_up() {
    for (key, v, button) in [
        ("1:2:91", 1, "linked"),
        ("1:2:91", 0, "shift"),
        ("1:2:452", 0, "shift"),
    ] {
        let mut s = start(key, v);
        assert!(s.input("A", true));
        s.input("A", false);
        assert!(!s.input(button, true));
        s.input(button, false);
        assert_eq!(s.world().var("shiftDue"), 0.);
        s.advance(100.);
        assert!(s.input(button, true));
        s.input(button, false);
        assert_eq!(s.world().active().unwrap().skill(), 80);
        assert_eq!(s.world().var("shiftDue"), s.world().now() + 700.);
        s.advance(900.);
        assert_eq!(s.report().end[0].2, "shift");
        if v == 1 {
            assert_eq!(s.world().buffs()["superArmor"].until, 32000.);
        }
    }
    let mut off = start("1:2:91", 2);
    off.input("A", true);
    off.advance(100.);
    assert!(!off.input("linked", true));
    assert_eq!(off.world().active().unwrap().skill(), 6);
}

#[test]
fn striker_selection_uses_the_new_skills_speed_and_keeps_existing_cooldowns() {
    let mut s = start("1:2:124", 0);
    assert!(s.input("linked", true));
    s.input("linked", false);
    assert!((s.world().active().unwrap().rate - 1.558).abs() < 1e-6);
    s.advance(500.);
    assert!(s.input("linked", true));
    s.input("linked", false);
    s.advance(1500.);
    assert!(s.world().active().is_none());
    let cooldown = s.world().cooldown(71);
    assert!(cooldown > 0.);
    assert!(s.select("1:2:47".parse().unwrap(), 0));
    assert!((s.world().actor().speed - 167.8).abs() < 1e-6);
    assert_eq!(s.world().cooldown(71), cooldown);
}
