use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

fn start(v: u32, dir: i32, seed: u32, empty: bool) -> Session {
    let mut scene = Scenario::new("0:1:72".parse().unwrap(), v).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["seed"] = seed.into();
    scene.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"hp":4675375616_i64,"mode":"lock"}])
    };
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn strong_assault_uses_the_upward_dash_but_the_first_slash_layer() {
    for dir in [1, -1] {
        let mut s = start(2, dir, 2, false);
        s.replay();
        let r = s.report();
        assert_eq!(r.objects.iter().map(|x| x.1).collect::<Vec<_>>(), [25534]);
        assert!(r.motions[0].1.ends_with("rapidmoveslashready2.ani"));
        assert!(r.motions[1].1.ends_with("rapidmoveslashmove2.ani"));
        assert_eq!(
            r.hits.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(),
            [
                "attack2",
                "attack_sol",
                "attack_sol",
                "attack_sol",
                "attack_sol"
            ]
        );
        assert!((r.hits[4].0 - 187.).abs() < 12.);
        assert_eq!(r.actor[0], if dir > 0 { 1260. } else { 196. });
        for fx in ["slash1.ani", "move2front_05.ani", "move1back_00.ani"] {
            assert!(r.effects.iter().any(|x| x.1.ends_with(fx)), "{fx}");
        }
        assert!(!r.effects.iter().any(|x| x.1.ends_with("slash2.ani")));
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn practice_attack_checks_the_front_of_the_assault_dash_only() {
    // Shift is a practice-room attack injection, not live incoming-hit evidence.
    for (v, ms, behind) in [
        (2, 39., false),
        (2, 195., false),
        (2, 195., true),
        (2, 780., false),
        (0, 195., false),
        (1, 195., false),
    ] {
        let mut s = start(v, 1, 2, true);
        s.play_to(ms);
        if behind {
            s.input("down", true);
        }
        s.input("shift", true);
        s.input("shift", false);
        let taken = 10000 - s.world().actor().hp;
        if v == 2 && ms == 195. && !behind {
            // The shared guard calculation truncates its f64 result.
            assert!((49..=50).contains(&taken));
        } else {
            assert_eq!(taken, 500);
        }
    }
}

#[test]
fn twister_moves_independently_and_keeps_both_layers_until_retirement() {
    for v in 0..=2 {
        for dir in [1, -1] {
            let mut s = start(v, dir, 2, false);
            s.play_to(253.5);
            let cyclone = || {
                s.world()
                    .objects()
                    .iter()
                    .find(|o| o.track.object == Some(25534))
                    .unwrap()
            };
            assert_eq!(cyclone().track.scale, if v == 1 { 1.7 } else { 1. });
            if v == 1 {
                assert_eq!(cyclone().track.pose.x, 713.);
            } else {
                assert!((cyclone().track.pose.x - 613.).abs() < 10.);
            }
            let tail = if v == 1 { 1617. } else { 617. };
            s.play_to(tail - 32.);
            assert!(
                s.world()
                    .effects()
                    .iter()
                    .any(|e| e.track.stage.motion == "tornadoloopback_00")
            );
            s.play_to(tail + 60.);
            let o = &s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(25534))
                .unwrap()
                .track;
            assert_eq!(o.stage.motion, "tornadoendfront_00");
            let x = o.pose.x;
            if v == 1 {
                assert_eq!(x, 713.)
            } else {
                assert!((488.0..=496.).contains(&((x - 613.) * dir as f64)), "{x}");
            }
            assert!(o.strike().unwrap().closed);
            assert!(
                s.world()
                    .effects()
                    .iter()
                    .any(|e| e.track.stage.motion == "tornadoendback_00" && e.track.pose.x == x)
            );
            s.play_to(tail + 530.);
            let r = s.report();
            assert!(s.world().objects().is_empty());
            assert!(r.releases.iter().any(
                |e| e.1.ends_with("tornadoendback_00.ani") && (e.0 - tail - 480.).abs() < 19.5
            ));
            assert!(
                r.releases
                    .iter()
                    .any(|e| e.1.ends_with("move1back_00.ani") && (e.0 - 677.).abs() < 19.5)
            );
        }
    }
}

#[test]
fn each_light_sword_contact_and_the_twister_have_separate_clocks() {
    for v in [0, 1] {
        for dir in [1, -1] {
            let mut s = start(v, dir, 2, false);
            s.replay();
            let r = s.report();
            assert!(r.states.is_empty());
            let blade: Vec<_> = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack1")
                .map(|h| h.0)
                .collect();
            let twister: Vec<_> = r
                .hits
                .iter()
                .filter(|h| h.2 == "attack_sol")
                .map(|h| h.0)
                .collect();
            assert_eq!(blade.len(), 2);
            assert!(
                (blade[0] - 114.).abs() < 10. && (blade[1] - 320.).abs() < 10.,
                "{blade:?}"
            );
            assert_eq!(twister.len(), if v == 1 { 11 } else { 4 });
            assert!((twister[0] - 119.).abs() < 10.);
            for (i, t) in twister[1..].iter().enumerate() {
                assert!((t - 124. - 32. * i as f64).abs() < 12., "{twister:?}");
            }
            assert_eq!(r.targets[0].1, 0);
            assert_eq!(r.actor[0], if dir > 0 { 1248. } else { 196. });
            assert_eq!(r.costs, [(0., 236, 1, Some(18000.))]);
            assert!(r.refused.is_empty() && r.missing.is_empty());
        }
    }
}

#[test]
fn light_sword_shock_starts_on_a_blade_hit_and_has_an_independent_clock() {
    // Independent long observations with the same fixed bag have both outcomes.
    // Vary the status RNG only. Never count attack4 as a twister or blade strike.
    for (v, seed, first, count) in [
        (0, 10_000, Some(122.), 25),
        (0, 2, None, 0),
        (0, 20_261_220, Some(330.), 24),
        // VP1 long C/D proc on the actor, A/E on the delayed blade.
        (1, 10_000, Some(122.), 25),
        (1, 20_261_220, Some(330.), 24),
        (1, 2, None, 0),
        (2, 10_000, Some(122.), 25),
        (2, 20_261_220, None, 0),
    ] {
        let mut s = start(v, -1, seed, false);
        s.replay();
        let r = s.report();
        let ticks: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.2 == "attack4")
            .map(|h| h.0)
            .collect();
        assert_eq!(r.hits.len() - ticks.len(), [6, 13, 5][v as usize]);
        assert_eq!(ticks.len(), count, "variant {v} seed {seed}: {ticks:?}");
        if let Some(first) = first {
            assert!(r.states.iter().any(|e| e.1 == "shock"));
            for (i, ms) in ticks.iter().enumerate() {
                assert!((ms - first - 501.5 * i as f64).abs() < 19.5, "{ticks:?}");
            }
        } else {
            assert!(ticks.is_empty() && r.states.is_empty(), "{r:?}");
        }
        assert_eq!(r.targets[0].1, 0);
        assert!(r.missing.is_empty());
    }
}

#[test]
fn delayed_shock_spends_time_from_its_own_blade_contact() {
    // Mastery 21/22/23 give 11990/12123/12256 ms. The delayed 25th tick
    // fits at rank 23. The two rolls at seed 0x25ce both succeed.
    for (rank, seed, count, first) in [
        (21, 0x25ce, 24, 121.875),
        (22, 0x25ce, 25, 121.875),
        (22, 20_261_220, 24, 326.625),
        (23, 20_261_220, 25, 326.625),
    ] {
        let base = start(1, 1, seed, false);
        let mut scene = base.scene().clone();
        scene.options["passives"] = json!({"4":rank});
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        s.replay();
        let r = s.report();
        let ticks: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.2 == "attack4")
            .map(|h| h.0)
            .collect();
        assert_eq!(r.hits.len() - ticks.len(), 13);
        assert_eq!(r.states.len(), 1);
        assert_eq!(ticks[0], first);
        assert_eq!(ticks.len(), count, "rank {rank} seed {seed}: {ticks:?}");
        assert!(ticks.windows(2).all(|t| (t[1] - t[0] - 501.5).abs() < 19.5));
    }
}

#[test]
fn shock_reapplication_preserves_each_targets_first_tick_and_deadline() {
    let base = start(1, 1, 20_261_220, false);
    let mut scene = base.scene().clone();
    // The first target rolls only on 20029, the second on both strikes.
    scene.options["targets"] = json!([
        {"id":"late","x":713,"mode":"lock"},
        {"id":"early","x":680,"mode":"lock"},
        {"id":"immune","x":720,"mode":"immune"},
        {"id":"resistant","x":705,"mode":"lock","controlImmune":true},
        {"id":"dead","x":690,"hp":1}
    ]);
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(r.states.len(), 2);
    assert!(!r.hits.iter().any(|h| h.1 == "immune"));
    assert_eq!(r.hits.iter().filter(|h| h.1 == "dead").count(), 1);
    assert_eq!(r.hits.iter().filter(|h| h.1 == "resistant").count(), 13);
    for (id, count, first) in [("early", 25, 121.875), ("late", 24, 326.625)] {
        let times: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.1 == id && h.2 == "attack4")
            .map(|h| h.0)
            .collect();
        assert_eq!(times[0], first);
        assert_eq!(times.len(), count, "{id}: {times:?}");
        assert!(times.windows(2).all(|t| (t[1] - t[0] - 501.5).abs() < 19.5));
    }
    assert_eq!(r.hits.iter().filter(|h| h.2 == "attack4").count(), 49);
}

#[test]
fn manual_continuation_reverses_once_unless_steered_and_costs_only_once() {
    for v in 0..=2 {
        for (hold, again, steer) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, true, true),
        ] {
            let mut s = start(v, 1, 2, true);
            let key = s.scene().key;
            assert!(s.press_skill(key, v));
            s.advance(39.);
            if !hold {
                s.input("A", false);
            }
            s.advance(156.);
            if again {
                assert!(s.press_skill(key, v));
                s.input("A", false);
            }
            if steer {
                s.input("right", true);
            }
            s.advance(429.);
            if hold {
                s.input("A", false);
            }
            if steer {
                s.input("right", false);
            }
            s.advance(2800.);
            let r = s.report();
            let extra = v != 2 && (hold || again);
            assert_eq!(r.motions.len(), if extra { 4 } else { 2 });
            assert_eq!(
                r.objects.iter().filter(|e| e.1 == 25534).count(),
                if extra { 2 } else { 1 }
            );
            assert_eq!(
                s.world().actor().pose.dir,
                if extra && !steer { -1 } else { 1 }
            );
            assert_eq!(r.costs.len(), 1);
            assert!(r.hits.is_empty() && r.states.is_empty() && r.refused.is_empty());
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
            assert!(!s.press_skill(key, v));
            assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
            assert_eq!(s.report().costs, r.costs);
            s.reset();
            assert!(s.press_skill(key, v));
        }
    }
}

#[test]
fn no_phantom_hits_without_hypervigilance_or_an_affordable_cast() {
    let base = start(0, 1, 10_000, false);
    let mut scene = base.scene().clone();
    scene.options["passives"] = json!({"239":0,"4":8});
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(r.objects.iter().map(|x| x.1).collect::<Vec<_>>(), [20029]);
    assert_eq!(r.hits.len(), 2);
    assert!(r.states.is_empty());
    assert!(!r.effects.iter().any(|e| e.1.contains("tornado")));
    for (k, value) in [("mp", 235), ("cubes", 0)] {
        let mut scene = base.scene().clone();
        scene.options[k] = value.into();
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        assert!(!s.input("A", true));
        s.advance(2500.);
        let r = s.report();
        assert_eq!(r.refused.len(), 1);
        assert!(
            r.costs.is_empty() && r.hits.is_empty() && r.objects.is_empty() && r.effects.is_empty()
        );
        assert_eq!(s.world().cooldown(72), 0.);
    }
}

#[test]
fn reset_discards_a_live_twister_and_pending_shock_then_allows_a_clean_recast() {
    let mut s = start(1, 1, 10_000, false);
    s.play_to(700.);
    assert!(s.world().active().is_none());
    assert!(!s.world().objects().is_empty() && !s.world().effects().is_empty());
    assert!(s.report().hits.iter().any(|h| h.2 == "attack4"));
    s.reset();
    s.advance(15000.);
    assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    assert!(s.report().hits.is_empty() && s.report().states.is_empty());
    assert!(s.input("A", true));
    s.input("A", false);
    s.advance(19000.);
    // The second dash starts far beyond the stationary bag. Only the homing
    // twister returns to it, without another blade contact or delayed blade.
    assert_eq!(s.world().actor().pose.x, 1248.);
    let before = s.report().hits.len();
    assert_eq!(
        s.report().hits.iter().filter(|h| h.2 != "attack4").count(),
        13
    );
    assert!(s.input("A", true));
    s.input("A", false);
    s.advance(3000.);
    assert_eq!(s.report().end.len(), 2);
    let r = s.report();
    assert_eq!(r.hits[before..].len(), 11);
    assert!(r.hits[before..].iter().all(|h| h.2 == "attack_sol"));
    assert_eq!(r.objects.iter().filter(|e| e.1 == 20029).count(), 1);
}

#[test]
fn the_group_divisor_is_not_a_twister_contact_budget() {
    let catalog = dnf_catalog::six_profession_catalog();
    let skill = catalog.find_text("0:1:72").unwrap();
    let key = skill.manifest["damageKeys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["name"] == "attack_sol")
        .unwrap();
    // Integers are the native damage_compute values truncated for DamageInput.
    // 239 at level 14 gives a 4.7 scale for all three groups.
    for (v, group, divisor, strikes, attack) in [
        (0, 3, 8, 4, 51_372),
        (1, 5, 33, 11, 12_378),
        (2, 7, 4, 4, 102_845),
    ] {
        let row = skill.manifest["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["group"] == group && g["selector"] == v)
            .unwrap();
        let multi = row["multi"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m[0] == key["key"])
            .unwrap();
        assert_eq!(multi[2], divisor);
        let mut s = start(v, 1, 2, false);
        s.replay();
        let values: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    key, damage_input, ..
                } if key == "attack_sol" => Some(damage_input.unwrap().attack),
                _ => None,
            })
            .collect();
        assert_eq!(values, vec![attack; strikes]);
        let mut scene = s.scene().clone();
        scene.options["passives"] = json!({"239":0});
        let mut without = Session::new(s.media().clone(), scene).unwrap();
        without.replay();
        let r = without.report();
        assert!(!r.objects.iter().any(|o| o.1 == 25534));
        assert!(!r.hits.iter().any(|h| h.2 == "attack_sol"));
        assert_eq!(
            r.hits.iter().filter(|h| h.2 != "attack4").count(),
            if v == 2 { 1 } else { 2 }
        );
    }
}

#[test]
fn keeping_the_key_down_does_not_create_a_third_dash() {
    // Manual Session input only. The native single-press captures establish
    // neither the continuation window nor an extra VP1 dash.
    for v in 0..=2 {
        let mut s = start(v, 1, 2, false);
        assert!(s.input("A", true));
        s.advance(3200.);
        s.input("A", false);
        let r = s.report();
        let dashes = if v == 2 { 1 } else { 2 };
        assert_eq!(r.motions.len(), 2 * dashes);
        assert_eq!(r.objects.iter().filter(|o| o.1 == 25534).count(), dashes);
        // On the return path the ordinary twister contacts late and closes
        // after only three hits. The homing variant has time for all eleven.
        let split = r.motions.get(2).map_or(f64::INFINITY, |m| m.0);
        let mut counts = [0; 2];
        for h in r.hits.iter().filter(|h| h.2 == "attack_sol") {
            counts[usize::from(h.0 >= split)] += 1;
        }
        assert_eq!(counts, [[4, 3], [11, 11], [4, 0]][v as usize]);
        assert_eq!(r.costs.len(), 1);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn default_bag_and_locked_capture_agree_on_vp1_strikes_but_not_net_damage() {
    let mut locked = start(1, 1, 20_261_220, false);
    let scene = Scenario::new(locked.scene().key, 1).unwrap();
    let mut bag = Session::new(locked.media().clone(), scene).unwrap();
    locked.replay();
    bag.replay();
    let a = locked.report();
    let b = bag.report();
    let trace = |r: &dnf_runtime::Report| {
        r.hits
            .iter()
            .filter(|h| h.2 != "attack4")
            .map(|h| (h.0, h.2.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(trace(&a), trace(&b));
    assert_eq!(trace(&a).len(), 13);
    assert_eq!(a.targets[0].1, 0);
    assert!(b.targets[0].1 > 0);
}

#[test]
fn blade_mastery_and_the_passive_twister_are_independent() {
    let base = start(0, 1, 10_000, false);
    let mut scene = base.scene().clone();
    scene.options["passives"] = json!({"239":0});
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(r.objects.iter().map(|o| o.1).collect::<Vec<_>>(), [20029]);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "attack1").count(), 2);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "attack4").count(), 25);
    assert!(!r.hits.iter().any(|h| h.2 == "attack_sol"));
    let mut scene = base.scene().clone();
    scene.options["weapon"] = "short".into();
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(s.world().actor().weapon, "short");
    assert_eq!(r.objects.iter().map(|o| o.1).collect::<Vec<_>>(), [25534]);
    assert_eq!(r.hits.len(), 5);
    assert!(r.states.is_empty() && !r.hits.iter().any(|h| h.2 == "attack4"));
}

#[test]
fn homing_chooses_the_nearer_bag_and_counts_repeats_per_target() {
    let base = start(1, 1, 10_000, false);
    let mut scene = base.scene().clone();
    scene.options["targets"] = json!([
        {"id":"far","x":713,"mode":"lock","controlImmune":true},
        {"id":"near","x":680,"mode":"lock","controlImmune":true},
        {"id":"ignored","x":740,"mode":"immune"}
    ]);
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    s.play_to(253.5);
    let twister = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(25534))
        .unwrap();
    assert_eq!(twister.track.pose.x, 680.);
    s.play_to(2700.);
    let r = s.report();
    assert!(r.states.is_empty() && !r.hits.iter().any(|h| h.2 == "attack4"));
    assert!(!r.hits.iter().any(|h| h.1 == "ignored"));
    for id in ["far", "near"] {
        assert_eq!(
            r.hits
                .iter()
                .filter(|h| h.1 == id && h.2 == "attack_sol")
                .count(),
            11
        );
        assert_eq!(
            r.hits
                .iter()
                .filter(|h| h.1 == id && h.2 == "attack1")
                .count(),
            2
        );
    }
}
