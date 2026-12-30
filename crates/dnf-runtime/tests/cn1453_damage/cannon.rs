use super::*;

fn cast(vp: u32, released: bool, targets: serde_json::Value) -> Session {
    let mut preset = scene(305, vp);
    preset.options["targets"] = targets;
    let mut s = start(preset);
    if released {
        assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
        s.input("A", false);
        s.advance(2600.);
        assert!(s.world().flag("infighterAggressive"));
        s.drain_events();
    }
    assert!(s.press_skill(SkillKey::new(14, 5, 305), vp));
    s.input("A", false);
    s
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 10., "{actual} vs {expected}");
}

#[test]
fn connected_cannons_cover_the_action_in_white_and_only_release_dims_the_windup() {
    let whites = |s: &Session| {
        s.world()
            .screen_flashes(true)
            .filter_map(|(c, _)| (c[..3] == [255; 3]).then_some(c[3]))
            .collect::<Vec<_>>()
    };
    for released in [false, true] {
        for vp in 0..=2 {
            let mut s = cast(vp, released, json!([{"dx":100,"mode":"lock"}]));
            s.advance(350.);
            assert!(whites(&s).is_empty());
            let tint = s
                .world()
                .screen_flashes(false)
                .filter_map(|(c, _)| (c[..3] == [0; 3]).then_some(c[3]))
                .collect::<Vec<_>>();
            if released {
                assert_eq!(tint.len(), 1);
                assert!((74..=80).contains(&tint[0]));
            } else {
                assert!(tint.is_empty());
            }
            s.advance(250.);
            assert_eq!(whites(&s), [if released { 150 } else { 90 }]);
            s.advance(170.);
            assert!(whites(&s).is_empty());
            s.advance(220.);
            assert_eq!(s.world().screen_flashes(false).count(), 0);
        }
        let mut miss = cast(2, released, json!([]));
        miss.advance(600.);
        assert!(whites(&miss).is_empty());
    }
}

#[test]
fn automatic_mass_pistol_light_uses_its_own_pivot_clock_and_single_instance() {
    for released in [false, true] {
        let mut s = cast(
            2,
            released,
            json!([{"dx":100,"mode":"lock"},{"dx":150,"mode":"lock"}]),
        );
        s.advance(500.);
        let actor = s.world().actor().pose;
        let (leaf, dx, z, life) = if released {
            ("atmasspistolaggressivegiganticcannon.ani", 48., 77., 840.)
        } else {
            ("atmasspistolb_11.ani", 43., 80., 640.)
        };
        let light = s
            .world()
            .effects()
            .iter()
            .find(|fx| fx.track.motion.clock.path.ends_with(leaf))
            .unwrap();
        let pose = light.track.pose;
        assert_eq!((pose.x - actor.x, pose.y, pose.z), (dx, actor.y, z));
        assert_eq!(light.track.rate, 1.);
        let birth = light.track.start;
        let entity = light.track.origin.entity;
        s.advance(390.);
        let track = &s
            .world()
            .effects()
            .iter()
            .find(|fx| fx.track.origin.entity == entity)
            .unwrap()
            .track;
        assert_eq!(track.pose, pose);
        near(track.elapsed, s.world().now() - birth);
        s.advance(1000.);
        let mut events = vec![];
        for e in s.events() {
            match &e.kind {
                EventKind::FxCreate { path } | EventKind::FxRelease { path }
                    if path.contains("/atmasspistol/") =>
                {
                    assert_eq!(e.entity, entity);
                    events.push(e.time)
                }
                _ => {}
            }
        }
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], birth);
        near(events[1] - birth, life);
    }
    for (vp, rank, targets) in [
        (0, 1, json!([{"dx":100}])),
        (1, 1, json!([{"dx":100}])),
        (2, 0, json!([{"dx":100}])),
        (2, 1, json!([])),
    ] {
        let mut sc = controlled(305, vp);
        sc.options["passives"]["300"] = rank.into();
        sc.options["targets"] = targets;
        let s = play(sc);
        assert!(!s.events().iter().any(
            |e| matches!(&e.kind, EventKind::FxCreate{path} if path.contains("/atmasspistol/"))
        ));
    }
}

#[test]
fn dash_contact_spawns_one_wave_and_only_the_wave_settles() {
    for released in [false, true] {
        for vp in 0..=2 {
            let mut s = cast(vp, released, json!([{"dx":100,"mode":"lock"}]));
            let start = s.world().now();
            let x = s.world().actor().pose.x;
            s.advance(200.);
            assert_eq!(s.world().actor().pose.x - x, -60.);
            s.advance(300.);
            let after_dash = if vp == 1 { -20. } else { -60. };
            assert_eq!(s.world().actor().pose.x - x, after_dash);
            assert!(strikes(&s).is_empty());
            // C18/C28 and C03/C29 place the shockwave 60 and 20 units
            // left of the same bag. Its center stays 100 ahead of the fist.
            // The earlier 315 can still be on screen at the dash.
            let wave = |s: &Session| {
                s.world()
                    .objects()
                    .iter()
                    .find(|o| matches!(o.track.object, Some(109128437 | 109135259)))
                    .unwrap()
                    .track
                    .pose
            };
            let pose = wave(&s);
            assert_eq!(pose.x - x, after_dash + 100.);
            assert_eq!((pose.y, pose.z), (s.world().actor().pose.y, 65.));
            s.advance(400.);
            assert_eq!(wave(&s), pose);
            assert_eq!(s.world().actor().pose.x - x, after_dash + 60.);
            s.advance(950.);
            let report = s.report();
            assert!(report.missing.is_empty(), "{:?}", report.missing);
            let [(born, id)] = report.objects.as_slice() else {
                panic!("{:?}", report.objects)
            };
            assert_eq!(*id, if released { 109135259 } else { 109128437 });
            let mut entity = 0;
            let mut despawn = None;
            let mut actor = Vec::new();
            let mut waves = Vec::new();
            let mut frames = Vec::new();
            for e in s.events() {
                match &e.kind {
                    EventKind::Register { object, .. } if object == id => entity = e.entity,
                    EventKind::Frame { frame } if entity != 0 && e.entity == entity => {
                        frames.push((*frame, e.time));
                    }
                    EventKind::Accept { .. } if e.entity == 0 => actor.push(e.time),
                    EventKind::Accept { .. } => {
                        assert_eq!(e.entity, entity);
                        waves.push(e.time)
                    }
                    EventKind::Remove { object } if object == id => {
                        assert_eq!(e.entity, entity);
                        despawn = Some(e.time)
                    }
                    _ => {}
                }
            }
            assert_ne!(entity, 0);
            assert_eq!(actor, [*born]);
            assert_eq!(waves.len(), 1);
            near(waves[0] - born, 60.);
            assert_eq!(
                frames.iter().take(4).map(|v| v.0).collect::<Vec<_>>(),
                [0, 1, 2, 3]
            );
            let pause = if released || vp == 2 { 100. } else { 80. };
            near(despawn.unwrap() - born, 1140. + pause);
            near(frames[2].1 - frames[1].1, 60. + pause);
            near(frames[3].1 - frames[2].1, 60.);
            // Anchor to a visible wave frame in each native recording.
            // The WGC presentation delay is separate from actor contact.
            match (released, vp) {
                (false, 0) => near(frames[2].1 - frames[0].1, 702.3624 - 502.3802), // C18
                (false, 1) => near(frames[2].1 - frames[0].1, 709.5365 - 505.3799), // C29
                (false, 2) => near(frames[2].1 - frames[1].1, 743.3754 - 580.8715), // C28
                (true, 0) => near(frames[3].1 - frames[0].1, 771.6267 - 488.3160),  // C23
                (true, 1) => near(frames[2].1 - frames[0].1, 727.7429 - 498.5870),  // C25
                _ => {}
            }
            assert!(s.world().objects().is_empty());
            let hits = strikes(&s);
            assert_eq!(hits.len(), if vp == 2 { 2 } else { 1 });
            assert_eq!(
                (hits[0].0, hits[0].1, hits[0].2),
                (waves[0], entity, "attack")
            );
            if vp == 2 {
                assert_eq!((hits[1].1, hits[1].2), (entity, "massPistol"));
                assert!(hits[1].0 > hits[0].0);
                let impact: Vec<_> = s
                    .events()
                    .iter()
                    .filter_map(|e| match &e.kind {
                        EventKind::Voice { key, gain, pan, .. } if key == "FG_HIT_01" => {
                            Some((e.skill.id, e.entity, e.time, *gain, *pan))
                        }
                        _ => None,
                    })
                    .collect();
                let target_pan = ((s.world().targets()[0].pose.x - 785.) / 1000.) as f32;
                assert_eq!(impact, [(300, entity, hits[1].0, 0.10, target_pan)]);
            }
            // Independent actor observations. 305 VP2 after 315 only has
            // a partial receipt so far, and is not a timing reference.
            let observed = match (released, vp) {
                (false, 0) => Some((471.8339, 1086.6379)), // C06x01t0
                (false, 1) => Some((474.7371, 1093.9125)), // C29x00t0
                (false, 2) => Some((477.1533, 1090.7283)), // C28x00t0
                (true, 0) => Some((464.1716, 1053.1669)),  // C23x01t0
                (true, 1) => Some((458.9712, 1051.4794)),  // C25x00t0
                _ => None,
            };
            if let Some((hit, idle)) = observed {
                near(*born - start, hit);
                near(report.end.last().unwrap().0 - start, idle);
            }
        }
    }
}

#[test]
fn lock_on_rejects_unavailable_targets_before_payment_and_checks_both_axes() {
    for dir in [-1, 1] {
        let mut sc = controlled(305, 1);
        // Keep the preset attack speed at the 500 ms pose check.
        sc.options["prepared"] = true.into();
        sc.options["x"] = 785.into();
        sc.options["y"] = 240.into();
        sc.options["dir"] = dir.into();
        sc.options["targets"] = json!([
            {"dx":-1,"hp":3000}, {"dx":501,"hp":3000},
            {"dx":200,"dy":121,"hp":3000}, {"dx":120,"hp":3000,"mode":"immune"}
        ]);
        let mut s = start(sc.clone());
        let resources = (s.world().actor().mp, s.world().actor().cubes);
        assert!(!s.press_skill(sc.key, 1));
        assert_eq!(s.report().refused, [(0., "noTarget".into())]);
        assert_eq!((s.world().actor().mp, s.world().actor().cubes), resources);
        assert_eq!(s.world().cooldown(305), 0.);
        let targets = sc.options["targets"].as_array_mut().unwrap();
        targets.push(json!({"id":"edge","dx":500,"dy":120,"hp":2000,"mode":"lock"}));
        targets.push(json!({"id":"near","dx":100,"hp":1000,"mode":"lock"}));
        let mut s = start(sc);
        assert!(s.press_skill(s.scene().key, 1));
        s.input("A", false);
        s.advance(500.);
        let p = s.world().actor().pose;
        assert_eq!((p.x, p.y), (785. + 380. * f64::from(dir), 360.));
        s.advance(800.);
        let p = s.world().actor().pose;
        assert_eq!((p.x, p.y), (785. + 440. * f64::from(dir), 360.));
        assert!(
            s.events()
                .iter()
                .any(|e| matches!(&e.kind, EventKind::Write{target,..} if target=="edge"))
        );
    }
}

#[test]
fn lock_on_reduction_applies_during_the_cast_and_ends_on_return() {
    for vp in 0..=2 {
        let mut sc = controlled(305, vp);
        // A stagger would interrupt the cast and turn the remaining
        // samples into idle damage. Test reduction independently.
        for ms in [200., 500., 800.] {
            let mut sample = dnf_runtime::Input::new(ms, "damage", true);
            sample.params = json!({"amount":100,"interrupt":false});
            sc.inputs.push(sample);
        }
        let mut s = start(sc);
        let hp = s.world().actor().hp;
        s.play_to(820.);
        assert_eq!(s.world().active().unwrap().skill(), 305);
        let expected = if vp == 1 { 30 } else { 100 };
        assert_eq!(hp - s.world().actor().hp, 3 * expected);
        s.advance(500.);
        assert!(s.world().active().is_none());
        assert!(s.input("damage", true));
        assert_eq!(hp - s.world().actor().hp, 3 * expected + 100);
    }
}

#[test]
fn forward_on_press_commits_the_missed_dash_in_both_facings() {
    for (dir, key) in [(-1, "left"), (1, "right")] {
        for vp in [0, 2] {
            let mut sc = controlled(305, vp);
            sc.options["dir"] = dir.into();
            sc.options["targets"] = json!([]);
            let mut s = start(sc);
            let x = s.world().actor().pose.x;
            assert!(s.input(key, true));
            assert!(s.press_skill(s.scene().key, vp));
            s.input("A", false);
            s.input(key, false);
            s.advance(200.);
            assert_eq!(s.world().actor().pose.x - x, -60. * f64::from(dir));
            s.advance(1000.);
            assert_eq!(s.world().actor().pose.x - x, 300. * f64::from(dir));
            assert!(s.report().objects.is_empty());
        }
    }
}

#[test]
fn lethal_wave_or_missing_mass_pistol_never_replays_a_follow_up_on_the_victim() {
    for (rank, hp) in [(1, 1), (0, 1_000_000)] {
        let mut sc = controlled(305, 2);
        sc.options["passives"]["300"] = rank.into();
        sc.options["targets"] = json!([{"dx":100,"hp":hp}]);
        let s = play(sc);
        assert_eq!(strikes(&s).len(), 1);
        assert_eq!(s.world().targets()[0].hp == 0, hp == 1);
        assert!(
            !s.events()
                .iter()
                .any(|e| matches!(&e.kind, EventKind::Voice{key,..} if key=="FG_HIT_01"))
        );
    }
}

#[test]
fn wave_catches_other_targets_using_its_own_box_after_release() {
    for released in [false, true] {
        let mut s = cast(
            0,
            released,
            json!([
                {"id":"lead","dx":100,"mode":"lock"},
                {"id":"splash","dx":300,"mode":"lock"},
                {"id":"past-normal","dx":336,"mode":"lock"},
                {"id":"far","dx":440,"mode":"lock"},
                {"id":"past-released","dx":506,"mode":"lock"},
                {"id":"immune","dx":220,"mode":"immune"}
            ]),
        );
        s.advance(1900.);
        assert_eq!(s.report().objects.len(), 1);
        let ids: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write { target, .. } => Some(target.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            ids,
            if released {
                vec!["lead", "splash", "past-normal", "far"]
            } else {
                vec!["lead", "splash"]
            }
        );
    }
}

#[test]
fn missing_dash_uses_finish_b_and_never_creates_a_shockwave() {
    for (vp, elapsed) in [(0, 1072.3332), (2, 1074.748)] {
        let mut s = cast(vp, false, json!([]));
        let x = s.world().actor().pose.x;
        s.advance(1850.);
        let report = s.report();
        near(report.end[0].0, elapsed);
        assert!(report.objects.is_empty() && report.contacts.is_empty() && report.hits.is_empty());
        assert!(s.events().iter().any(
            |e| matches!(&e.kind,EventKind::Motion{path,..} if path.ends_with("finishb_body.ani"))
        ));
        assert_eq!(s.world().actor().pose.x, x);
    }
}
