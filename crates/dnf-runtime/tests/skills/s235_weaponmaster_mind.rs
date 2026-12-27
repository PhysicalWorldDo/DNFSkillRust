//! 7142 light sword, Lv21. Locked targets distinguish contacts and receiver
//! writes without inferring HP loss. Passive switches are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MIND: SkillKey = SkillKey::new(0, 1, 235);

fn scene(v: u32, dir: i32, targets: Value) -> Scenario {
    let mut sc = Scenario::new(MIND, v).unwrap();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = targets;
    sc
}

fn fixed(v: u32, dir: i32) -> Scenario {
    scene(v, dir, json!([{"x":713,"y":255,"mode":"lock"}]))
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn near(actual: f64, expected: f64) {
    // One 19.5 ms practice tick around the paired long-window samples.
    assert!(
        (actual - expected).abs() <= 19.5,
        "{actual} vs {expected} ms"
    );
}

#[test]
fn sensing_precedes_the_cuts_and_periodic_writes_keep_their_source() {
    for v in 0..=2 {
        let mut s = start(fixed(v, 1));
        s.play_to(8000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 235)]);
        assert_eq!(r.costs, [(0., 2180, 3, Some(31500.))]);
        assert!(r.missing.is_empty() && r.refused.is_empty(), "{r:?}");
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        assert!(r.objects[0].0 < r.contacts[0].0);
        near(r.objects[0].0, if v == 2 { 106. } else { 162. });
        near(r.contacts[0].0, if v == 2 { 132. } else { 193. });
        near(r.end[0].0, if v == 2 { 485. } else { 546. });
        let mut owners = BTreeMap::new();
        let mut main = Vec::new();
        let mut periodic = Vec::new();
        for e in s.events() {
            match &e.kind {
                EventKind::Register { object, .. } => {
                    owners.insert(e.entity, *object);
                }
                EventKind::Write {
                    key,
                    damage_input,
                    net,
                    target,
                    ..
                } => {
                    assert_eq!(e.skill, MIND);
                    assert_eq!(target, "1");
                    assert_eq!(*net, 0);
                    let owner = owners[&e.entity];
                    if key == "attack4" {
                        assert_eq!(owner, if v == 2 { 30582 } else { 25531 });
                        periodic.push(e.time);
                    } else {
                        main.push((e.time, owner, key.as_str(), damage_input.unwrap().attack));
                    }
                }
                _ => {}
            }
        }
        assert_eq!(r.contacts.len(), 1 + main.len());
        let removal = |id| r.removals.iter().find(|x| x.1 == id).unwrap().0;
        if v == 2 {
            assert_eq!(
                r.objects.iter().map(|x| x.1).collect::<Vec<_>>(),
                [109128379, 30582, 109128388]
            );
            assert_eq!(main.len(), 2);
            near(main[0].0, 1588.);
            assert_eq!(main[0], (main[1].0, 30582, "attack2", 1137322));
            assert_eq!(main[1], (main[0].0, 109128388, "attack_sol", 560486));
            near(removal(109128379), 2725.);
            near(removal(109128388), 2170.);
        } else {
            assert_eq!(r.objects.len(), 1);
            assert_eq!(main.len(), 8);
            for (i, &(time, owner, key, attack)) in main[..6].iter().enumerate() {
                near(time, 411. + 150. * i as f64);
                assert_eq!((owner, key, attack), (25531, "attack1", 121766));
            }
            near(main[6].0, 1168.);
            near(main[7].0, 1394.);
            assert!((0. ..=5.).contains(&(main[6].0 - main[5].0)));
            assert_eq!(main[6], (main[6].0, 25531, "attack2", 406122));
            assert_eq!(main[7], (main[7].0, 25531, "attack_sol", 560486));
            near(removal(25531), 1977.);
        }
        assert_eq!(periodic.len(), if v == 2 { 4 } else { 6 });
        assert!(periodic[0] > main[0].0);
        for (i, time) in periodic.iter().enumerate() {
            near(*time, main[0].0 + 5. + 500. * i as f64);
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn vp2_loop_end_overlaps_the_mark_before_the_two_finishing_objects() {
    let mut s = start(fixed(2, 1));
    for (ms, closing) in [(600., false), (910., true), (1500., true), (1650., false)] {
        s.play_to(ms);
        let obj = &s.world().objects()[0];
        assert_eq!(obj.track.object, Some(109128379));
        assert_eq!(obj.anchor, Some(0));
        assert_eq!(obj.track.pose.z, 111.);
        assert_eq!(
            s.world()
                .effects()
                .iter()
                .any(|e| e.track.stage.motion == "swordofmindcploopend_00"),
            closing
        );
        if ms < 1580. {
            assert_eq!(obj.track.stage.motion, "swordofmindcploop_00");
            assert_eq!(s.world().objects().len(), 1);
            assert!(s.report().hits.is_empty());
        } else {
            assert_eq!(obj.track.stage.motion, "swordofmindcpfinish_00");
            assert_eq!(s.world().objects().len(), 3);
        }
    }
}

#[test]
fn spin_survives_the_stance_change_and_only_vp1_draws_two_mirages_then_smoke() {
    for v in 0..=2 {
        for dir in [-1, 1] {
            let mut s = start(scene(v, dir, json!([])));
            s.play_to(350.);
            let layers = s.world().effects();
            let spin = layers
                .iter()
                .find(|e| e.track.stage.motion == "charge_spin_eff")
                .unwrap();
            assert_eq!(spin.track.scale, if v == 1 { 1.5 } else { 1. });
            let mut bodies = Vec::new();
            for e in layers
                .iter()
                .filter(|e| e.track.stage.motion == "swordofmindmiragebody")
            {
                assert_eq!(e.track.draw_alpha, 100);
                assert_eq!(e.track.pose.x, 613. - 70. * dir as f64);
                bodies.push(e.track.pose.y as i32);
            }
            bodies.sort_unstable();
            if v == 1 {
                assert_eq!(bodies, [205, 305]);
            } else {
                assert!(bodies.is_empty());
            }
            s.play_to(710.);
            let layers = s.world().effects();
            assert!(!layers.iter().any(|e| matches!(
                e.track.stage.motion.as_str(),
                "charge_spin_eff" | "swordofmindmiragebody"
            )));
            assert_eq!(
                layers
                    .iter()
                    .filter(|e| e.track.stage.motion == "smokefront_00")
                    .count(),
                if v == 1 { 2 } else { 0 }
            );
            s.play_to(1900.);
            assert!(s.world().effects().is_empty() && s.report().missing.is_empty());
        }
    }
}

#[test]
fn vp1_mirage_arcs_follow_each_body_before_the_smoke_even_without_a_mark() {
    for v in 0..=2 {
        for sc in [fixed(v, 1), fixed(v, -1), scene(v, 1, json!([]))] {
            let mut s = start(sc);
            for (time, frame) in [(195., 0), (260., 1), (365., 3)] {
                s.play_to(time);
                let layers = s.world().effects();
                let mut arcs = Vec::new();
                for arc in layers
                    .iter()
                    .filter(|e| e.track.stage.motion == "slashfront_00")
                {
                    let t = &arc.track;
                    assert_eq!(t.skill(), 235);
                    assert_eq!(t.rate, 1.);
                    assert_eq!(t.frame, frame);
                    assert_eq!(t.draw_alpha, 255);
                    assert!(t.strike().is_none());
                    assert!(layers.iter().any(|body| {
                        body.track.stage.motion == "swordofmindmiragebody"
                            && body.track.pose == t.pose
                            && body.track.frame == t.frame
                            && body.track.origin.cast == t.origin.cast
                    }));
                    arcs.push(t.pose.y as i32);
                }
                arcs.sort_unstable();
                if v == 1 {
                    assert_eq!(arcs, [205, 305]);
                } else {
                    assert!(arcs.is_empty());
                }
            }
            s.play_to(500.);
            assert!(!s.world().effects().iter().any(|e| matches!(
                e.track.stage.motion.as_str(),
                "slashfront_00" | "smokefront_00"
            )));
            if v == 1 {
                assert_eq!(
                    s.world()
                        .effects()
                        .iter()
                        .filter(|e| e.track.stage.motion == "swordofmindmiragebody")
                        .count(),
                    2
                );
            }
            s.play_to(1800.);
            let r = s.report();
            assert!(r.missing.is_empty());
            for events in [&r.effects, &r.releases] {
                assert_eq!(
                    events
                        .iter()
                        .filter(|e| e.1.ends_with("/slashfront_00.ani"))
                        .count(),
                    if v == 1 { 2 } else { 0 }
                );
            }
        }
    }
}

#[test]
fn back_empty_far_and_immune_targets_do_not_arm_marks_or_pay_for_them() {
    for v in 0..=2 {
        for sc in [
            fixed(v, -1),
            scene(v, 1, json!([])),
            scene(v, 1, json!([{"x":1400,"y":255}])),
            scene(v, 1, json!([{"x":713,"mode":"immune"}])),
        ] {
            let mut s = start(sc);
            s.play_to(700.);
            if v == 2 {
                assert!((3500. ..4000.).contains(&s.world().cooldown(235)));
            }
            s.play_to(4850.);
            let r = s.report();
            assert!(r.objects.is_empty() && r.contacts.is_empty() && r.hits.is_empty());
            assert_eq!(s.press_skill(MIND, v), v == 2);
        }
    }
}

#[test]
fn only_the_highest_hp_mark_triggers_the_passive_and_control_immunity_blocks_shock() {
    for v in 0..=2 {
        for rank in [0, 14] {
            let mut sc = scene(
                v,
                1,
                json!([
                    {"x":713,"y":255,"hp":500,"mode":"lock","controlImmune":true},
                    {"x":725,"y":255,"hp":900,"mode":"lock"}
                ]),
            );
            sc.options["passives"] = json!({"239":rank});
            let mut s = start(sc);
            s.play_to(700.);
            assert_eq!(s.world().objects().len(), 2);
            for obj in s.world().objects() {
                assert_eq!(
                    obj.track.value("top") > 0.,
                    rank > 0 && obj.anchor == Some(1)
                );
            }
            s.play_to(4000.);
            let r = s.report();
            assert_eq!(r.hits.iter().filter(|h| h.2 == "attack2").count(), 2);
            let ticks: Vec<_> = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack4")
                .map(|h| h.1.as_str())
                .collect();
            assert_eq!(ticks, vec!["2"; if v == 2 { 4 } else { 6 }]);
            // The two practice targets overlap the same cross attack.
            assert_eq!(
                r.hits.iter().filter(|h| h.2 == "attack_sol").count(),
                if rank > 0 { 2 } else { 0 }
            );
        }
    }
}

#[test]
fn post_recovery_uppercut_cannot_take_over_the_mark_and_reset_drops_pending_hits() {
    for v in 0..=2 {
        let mut s = start(fixed(v, 1));
        s.play_to(900.);
        assert!(s.world().active().is_none());
        assert!(s.press_skill(SkillKey::new(0, 1, 46), 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(3300.);
        let report = s.report();
        assert_eq!(
            report.begin.iter().map(|e| e.1).collect::<Vec<_>>(),
            [235, 46]
        );
        assert!(
            s.events()
                .iter()
                .any(|e| e.skill.id == 46 && matches!(e.kind, EventKind::Write { .. }))
        );
        let late = s.events().iter().filter(|e| e.skill==MIND && e.time>900. && matches!(&e.kind,EventKind::Write{key,..} if key=="attack2" || key=="attack_sol")).count();
        assert_eq!(late, 2);
        assert!(!s.press_skill(MIND, v));
        s.reset();
        s.play_to(820.);
        assert!(!s.world().objects().is_empty());
        s.reset();
        s.advance(4100.);
        assert!(
            s.report().hits.is_empty()
                && s.world().objects().is_empty()
                && s.world().effects().is_empty()
        );
    }
}

#[test]
fn holding_delays_sensing_and_failed_cost_checks_create_nothing() {
    for v in 0..=2 {
        let mut s = start(fixed(v, 1));
        assert!(s.press_skill(MIND, v));
        s.advance(620.);
        assert!(s.report().objects.is_empty() && s.report().contacts.is_empty());
        s.input("A", false);
        s.advance(4000.);
        assert_eq!(s.report().hits.len(), if v == 2 { 6 } else { 14 });
        for (mp, cubes, reason) in [(2179, 3, "mp"), (2180, 2, "cubes")] {
            let mut sc = fixed(v, 1);
            sc.options["mp"] = mp.into();
            sc.options["cubes"] = cubes.into();
            let mut refused = start(sc);
            refused.play_to(3600.);
            let r = refused.report();
            assert_eq!(r.refused, [(0., reason.into())]);
            assert!(
                r.costs.is_empty()
                    && r.begin.is_empty()
                    && r.objects.is_empty()
                    && r.hits.is_empty()
            );
        }
    }
}
