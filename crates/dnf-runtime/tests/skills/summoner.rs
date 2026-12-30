//! Internal-event timings use the stationary bag at (713, 255).
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn session(id: u32, variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(3, 2, id), variant).unwrap();
    scene.inputs.clear();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}
fn tap(s: &mut Session, key: &str) {
    assert!(s.input(key, true), "{key}: {:?}", s.report().refused);
    s.input(key, false);
}
fn near(at: f64, expected: f64) {
    assert!((at - expected).abs() < 19.5, "{at} vs {expected}");
}
fn check_times(actual: impl Iterator<Item = f64>, expected: &[f64]) {
    let times: Vec<_> = actual.collect();
    assert_eq!(times.len(), expected.len(), "{times:?} vs {expected:?}");
    for (at, &reference) in times.into_iter().zip(expected) {
        near(at, reference);
    }
}

#[test]
fn u020_moonshade_bites_only_the_whipped_target_five_times() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(20, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(2800.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 309.);
        if bag {
            check_times(
                r.contacts.iter().map(|o| o.0),
                &[106., 610., 1110., 1613., 2114., 2615.],
            );
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [30582; 5]
            );
        } else {
            assert!(r.contacts.is_empty() && r.objects.is_empty());
        }
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
#[test]
fn u020_a_failed_recast_does_not_reset_moonshade() {
    for delay in [613., 1043., 2297.] {
        let mut s = session(20, 0, 1, true);
        tap(&mut s, "A");
        s.advance(delay);
        assert!(!s.press_skill(SkillKey::new(3, 2, 20), 0), "{delay}");
        s.advance(2900. - delay);
        let r = s.report();
        assert_eq!(r.contacts.len(), 6);
        assert_eq!(r.costs.len(), 1);
    }
}
#[test]
fn u020_a_bystander_cannot_take_over_an_existing_bite_sequence() {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 20), 0).unwrap();
    scene.options["targets"] =
        json!([{"x":713,"y":255,"mode":"lock"},{"x":1113,"y":255,"mode":"lock"}]);
    for (id, x) in [("1", 1113), ("2", 713)] {
        scene.inputs.push(dnf_runtime::Input {
            time: 360.,
            key: "target".into(),
            down: true,
            params: json!({"id":id,"x":x,"y":255}),
        });
    }
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(2800.);
    assert_eq!(s.world().targets()[0].pose.x, 1113.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 6);
    assert!(r.contacts.iter().all(|o| o.1 == "1"));
}

fn check_lesser_spirit(id: u32, template: u32, family: &str, height: f64, landing: f64) {
    for (entry, dir, bag) in [(id, 1, true), (315, -1, true), (315, 1, false)] {
        let mut s = session(entry, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(265.);
        let path = format!("monster/spirit/mage{family}spirit/animation/summon.ani");
        let prep = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.stage.motion == path)
            .unwrap()
            .track;
        let x = 613. + 100. * f64::from(dir);
        assert_eq!(prep.object, Some(48024));
        assert_eq!([prep.pose.x, prep.pose.y, prep.pose.z], [x, 255., 0.]);
        assert!(s.report().summons.is_empty());
        s.advance(235.);
        s.input("left", true);
        s.advance(900.);
        s.input("left", false);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.begin[0].1, 315);
        assert_eq!(r.costs.len(), 1);
        near(r.end[0].0, 417.);
        check_times(
            r.summons.iter().filter(|o| o.1 == template).map(|o| o.0),
            &[landing],
        );
        let unit = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(template))
            .unwrap()
            .track;
        assert_eq!([unit.pose.x, unit.pose.y, unit.pose.z], [x, 255., height]);
        assert!(unit.stage.summon);
        assert!(
            r.contacts.is_empty()
                && s.world()
                    .objects()
                    .iter()
                    .all(|o| o.track.object != Some(48024))
        );
    }
}
#[test]
fn u021_ador_appears_after_the_fire_summoning_circle() {
    check_lesser_spirit(21, 60007, "fire", 0., 1260.);
}

fn spirit_contacts(id: u32, x: Option<i32>, until: f64) -> Vec<f64> {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 315), 0).unwrap();
    scene.options["targets"] = match x {
        Some(x) => json!([{"x":x,"y":255,"mode":"lock"}]),
        None => json!([]),
    };
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(until);
    assert!(s.report().missing.is_empty());
    s.world()
        .events()
        .iter()
        .filter(|e| {
            e.skill == SkillKey::new(3, 2, id)
                && matches!(e.kind, dnf_sim::world::EventKind::Accept { .. })
        })
        .map(|e| e.time)
        .collect()
}
#[test]
fn u021_ador_double_hits_at_the_landing_even_after_the_caster_recovers() {
    check_times(
        spirit_contacts(21, Some(713), 7000.).into_iter(),
        &[3418., 3473., 4490., 4541., 5563., 5617., 6635., 6686.],
    );
    for x in [Some(1113), None] {
        assert!(spirit_contacts(21, x, 7000.).is_empty());
    }
}

#[test]
fn u022_naias_alternates_direct_hits_with_a_delayed_ice_wave() {
    check_lesser_spirit(22, 60006, "water", 40., 1061.);
    check_times(
        spirit_contacts(22, Some(713), 7000.).into_iter(),
        &[3319., 4958., 4974., 6617., 6635.],
    );
    for x in [Some(1113), None] {
        assert!(spirit_contacts(22, x, 7000.).is_empty());
    }
}
#[test]
fn u022_ice_wave_does_not_move_with_the_target() {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 22), 0).unwrap();
    scene.inputs.push(dnf_runtime::Input {
        time: 4390.,
        key: "target".into(),
        down: true,
        params: json!({"id":"1","x":1113,"y":255}),
    });
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(5000.);
    let wave = &s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(30380))
        .unwrap()
        .track;
    assert_eq!(wave.pose.x, 713.);
    assert_eq!(wave.pose.z, 0.);
    assert_eq!(wave.pose.dir, -1);
    assert_eq!(wave.frame, 9);
    assert!(
        !dnf_sim::world::attack_bounds(wave).is_empty(),
        "{} {} {} {}",
        wave.start,
        wave.elapsed,
        wave.frame,
        wave.stage.motion
    );
    s.play_to(5460.);
    assert!(
        !s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(30380))
    );
    assert_eq!(
        s.world()
            .events()
            .iter()
            .filter(
                |e| e.skill.id == 22 && matches!(e.kind, dnf_sim::world::EventKind::Accept { .. })
            )
            .count(),
        1
    );
}

#[test]
fn u023_stalker_lands_first_and_strikes_once_per_cycle() {
    check_lesser_spirit(23, 60008, "dark", 0., 962.);
    check_times(
        spirit_contacts(23, Some(713), 7000.).into_iter(),
        &[3118., 4175., 5231., 6290.],
    );
    for x in [Some(1113), None] {
        assert!(spirit_contacts(23, x, 7000.).is_empty());
    }
}

#[test]
fn u024_wisp_shares_water_landing_height_but_has_its_own_hit_clock() {
    check_lesser_spirit(24, 60009, "light", 40., 1063.);
    check_times(
        spirit_contacts(24, Some(713), 7000.).into_iter(),
        &[3308., 4366., 5425., 6487.],
    );
    for x in [Some(1113), None] {
        assert!(spirit_contacts(24, x, 7000.).is_empty());
    }
}

#[test]
fn u030_follow_finishes_the_full_buff_motion_with_or_without_minions() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(30, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(255.);
        assert!(!s.world().has("summonFollow"));
        s.advance(95.);
        assert!(s.world().has("summonFollow"));
        let r = s.report();
        near(r.end[0].0, 306.);
        assert!((r.motions[0].2 - 4.582).abs() < 0.01, "{:?}", r.motions);
        check_times(r.effects.iter().map(|o| o.0), &[1., 87.]);
        assert!(r.contacts.is_empty() && r.objects.is_empty());
    }
}
#[test]
fn u030_second_cast_releases_only_the_follow_order() {
    for (entry, count) in [(315, 4), (310, 15)] {
        let mut s = session(entry, 0, 1, true);
        tap(&mut s, "A");
        s.advance(3270.);
        let key = SkillKey::new(3, 2, 30);
        assert!(s.press_skill(key, 0), "{:?}", s.report().refused);
        s.input("A", false);
        s.advance(750.);
        let formation = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .map(|o| &o.track)
                .filter(|t| t.stage.summon)
                .map(|t| (t.pose.x, t.value("summonFollow")))
                .collect::<Vec<_>>()
        };
        let before = formation(&s);
        assert_eq!(before.len(), count);
        assert!(before.iter().all(|&(_, on)| on == 1.));
        s.input("right", true);
        s.advance(600.);
        s.input("right", false);
        s.advance(575.);
        assert!(formation(&s)[0].0 > before[0].0);
        assert!(s.press_skill(key, 0));
        s.input("A", false);
        s.advance(490.);
        assert!(!s.world().has("summonFollow"));
        let after = formation(&s);
        assert_eq!(after.len(), count);
        assert!(after.iter().all(|&(_, on)| on == 0.));
        s.input("left", true);
        s.advance(600.);
        s.input("left", false);
        assert_eq!(formation(&s), after);
    }
}

fn ring_trial(id: u32, dir: i32, x: Option<i32>, end: f64) -> Session {
    ring_option(id, 0, dir, x, end)
}
fn ring_option(id: u32, v: u32, dir: i32, x: Option<i32>, end: f64) -> Session {
    let mut scene = Scenario::new(SkillKey::new(3, 2, id), v).unwrap();
    scene.options["targets"] = match x {
        Some(x) => json!([{"x":x,"y":255,"mode":"lock"}]),
        None => json!([]),
    };
    scene.options["dir"] = dir.into();
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(end);
    let r = s.report();
    assert!(
        r.missing
            .iter()
            .all(|(_, kind, name)| kind == "voice" && name == "R_POSTICUSLUNA_AUXO_DEPOSIT"),
        "{:?}",
        r.missing
    );
    assert_eq!(r.begin[0].1, 310);
    assert_eq!(r.summons.len(), 15);
    assert!(r.motions.is_empty());
    s
}
#[test]
fn u044_sandor_lands_before_attacking_and_faces_independently_of_placement() {
    for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
        let s = ring_trial(44, dir, x, 5850.);
        let knight = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(901))
            .unwrap()
            .track;
        near(knight.start, 890.);
        near(knight.pose.x, 913.);
        assert_eq!(knight.pose.dir, dir);
        let r = s.report();
        let expected: &[f64] = if x == Some(713) {
            &[3130., 3875., 4940., 5688.]
        } else {
            &[]
        };
        check_times(
            r.summon_contacts.iter().filter(|q| q.1 == 901).map(|q| q.0),
            expected,
        );
        assert_eq!(knight.skill(), 44);
    }
}

#[test]
fn u045_aukuso_spit_returns_to_the_bag_and_roots_use_their_own_window() {
    for dir in [1, -1] {
        let s = ring_trial(45, dir, Some(713), 5850.);
        let r = s.report();
        let unit = 109012315;
        assert_eq!(r.summons.iter().filter(|q| q.1 == unit).count(), 1);
        let births = |id| {
            r.summon_objects
                .iter()
                .filter(move |q| q.1 == unit && q.2 == id)
                .map(|q| q.0)
        };
        check_times(births(109072410), &[3045.]);
        check_times(births(109072415), &[3256.]);
        check_times(births(30582), &[3363., 3765., 4168., 4567., 4969., 5368.]);
        check_times(births(109072405), &[3726., 4734.]);
        check_times(
            r.summon_contacts
                .iter()
                .filter(|q| q.1 == unit)
                .map(|q| q.0),
            &[3367., 3769., 3851., 4172., 4571., 4862., 4973., 5371.],
        );
        assert_eq!(r.summon_removals.iter().filter(|q| q.1 == unit).count(), 10);
        check_times(
            r.summon_removals
                .iter()
                .filter(|q| q.1 == unit && q.2 == 109072405)
                .map(|q| q.0),
            &[4684., 5689.],
        );
    }
    for x in [None, Some(1500)] {
        let r = ring_trial(45, 1, x, 5850.).report();
        assert!(!r.summon_objects.iter().any(|q| q.1 == 109012315));
        assert!(!r.summon_contacts.iter().any(|q| q.1 == 109012315));
    }
}

#[test]
fn u045_spit_passes_the_bag_before_the_tracker_turns_back() {
    let mut s = ring_trial(45, -1, Some(713), 3290.);
    let pose = |s: &Session, id| {
        s.world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(id))
            .unwrap()
            .track
            .pose
    };
    let spit = pose(&s, 109072410);
    let flower = pose(&s, 109012315);
    assert_eq!((spit.x, spit.z, spit.dir), (flower.x - 310., 0., -1));
    let tracker = pose(&s, 109072415);
    assert!(tracker.x > spit.x && tracker.x < 713. && tracker.dir == 1);
    s.advance(120.);
    let tracker = pose(&s, 109072415);
    assert_eq!((tracker.x, tracker.y, tracker.z), (713., 256., 0.));
}

#[test]
fn u046_louise_owns_the_option_and_her_attacks_after_the_ring_cast() {
    for v in 0..=2 {
        for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
            let s = ring_option(46, v, dir, x, 5850.);
            let r = s.report();
            assert_eq!(r.begin.len(), 1);
            for m in s
                .world()
                .objects()
                .iter()
                .map(|o| &o.track)
                .filter(|t| t.stage.summon)
            {
                assert_eq!(
                    m.variant(),
                    match m.object {
                        Some(902) => v,
                        Some(917) => 2,
                        _ => 0,
                    }
                );
            }
            let births = |id| {
                r.summon_objects
                    .iter()
                    .filter(move |q| q.1 == 902 && q.2 == id)
                    .map(|q| q.0)
            };
            let contacts = r.summon_contacts.iter().filter(|q| q.1 == 902).map(|q| q.0);
            if x != Some(713) {
                assert!(!r.summon_objects.iter().any(|q| q.1 == 902));
                check_times(contacts, &[]);
                continue;
            }
            check_times(births(48012), &[2873., 4657.]);
            check_times(births(30360), &[3850., 5462.]);
            check_times(births(30361), &[3888., 5471.]);
            check_times(births(30554), &[5660.]);
            if v == 2 {
                for id in 30364..=30368 {
                    assert_eq!(births(id).count(), 0);
                }
                check_times(births(109086981), &[3886.]);
                check_times(births(30582), &[4096., 4596., 5096., 5596.]);
                check_times(
                    contacts,
                    &[
                        3890., 3900., 4093., 4097., 4596., 5096., 5470., 5479., 5596.,
                    ],
                );
            } else {
                for id in 30364..=30368 {
                    check_times(births(id), &[3875.]);
                }
                assert_eq!(births(109086981).count() + births(30582).count(), 0);
                check_times(
                    contacts,
                    &[
                        3885., 3892., 4281., 4281., 4598., 4759., 4915., 5470., 5475.,
                    ],
                );
            }
        }
    }
    assert!(Scenario::new(SkillKey::new(3, 2, 46), 3).is_err());
    assert!(Scenario::new(SkillKey::new(3, 2, 310), 1).is_err());
}

#[test]
fn u047_echeverria_laser_faces_the_bag_and_strikes_it_four_times() {
    for v in 0..=2 {
        for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
            let mut s = ring_option(47, v, dir, x, 5070.);
            let unit = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(904))
                .unwrap();
            assert_eq!(unit.track.variant(), v);
            let laser = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(30555));
            if x == Some(713) {
                let t = &laser.unwrap().track;
                assert_eq!((t.pose.dir, t.pose.z, t.pose.y), (-1, 60., 255.));
                assert_eq!(t.pose.x, 713. + 104.);
                near(t.start, 4916.);
                assert_eq!(t.variant(), v);
            } else {
                assert!(laser.is_none());
            }
            s.advance(780.);
            let r = s.report();
            let expected: &[f64] = if x == Some(713) {
                &[4923., 5024., 5125., 5228.]
            } else {
                &[]
            };
            check_times(
                r.summon_contacts.iter().filter(|e| e.1 == 904).map(|e| e.0),
                expected,
            );
            assert_eq!(
                r.summon_removals
                    .iter()
                    .filter(|e| e.1 == 904 && e.2 == 30555)
                    .count(),
                usize::from(x == Some(713))
            );
            assert_eq!(r.begin.len(), 1);
            assert_eq!(r.targets.iter().map(|e| e.1).sum::<i64>(), 0);
        }
    }
}

#[test]
fn u047_echeverria_laser_pierces_in_one_direction_only() {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 47), 0).unwrap();
    scene.options["targets"] = json!([
        {"x":713,"y":255,"mode":"lock"},
        {"x":500,"y":255,"mode":"lock"},
        {"x":980,"y":255,"mode":"lock"},
        {"x":600,"y":335,"mode":"lock"}
    ]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    let counts: Vec<_> = r
        .targets
        .iter()
        .map(|(id, _)| {
            r.summon_contacts
                .iter()
                .filter(|q| q.1 == 904 && q.2 == *id)
                .count()
        })
        .collect();
    assert_eq!(counts, [4, 4, 0, 0]);
}

#[test]
fn u076_dead_murker_alternates_scythe_attacks_while_the_swarm_ticks() {
    for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
        let s = ring_trial(76, dir, x, 5850.);
        let r = s.report();
        let seen = x == Some(713);
        let object = r
            .summon_objects
            .iter()
            .filter(|e| e.1 == 60021 && e.2 == 30573)
            .map(|e| e.0);
        check_times(object, if seen { &[3523.] } else { &[] });
        check_times(
            r.summon_contacts
                .iter()
                .filter(|e| e.1 == 60021)
                .map(|e| e.0),
            if seen {
                &[4326., 4527., 4811., 5525., 5835.]
            } else {
                &[]
            },
        );
        if seen {
            let swarm = &s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(30573))
                .unwrap()
                .track;
            assert_eq!(
                (swarm.pose.x, swarm.pose.y, swarm.pose.z),
                (646., 255., 10.)
            );
            assert_eq!(swarm.count, 2);
            let unit = &s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(60021))
                .unwrap()
                .track;
            assert_eq!(unit.count, 3);
            assert_eq!(unit.skill(), 76);
        }
    }
}

#[test]
fn u077_glaerin_four_markers_share_only_one_triple_strike() {
    for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
        let mut s = ring_trial(77, dir, x, 5185.);
        let bolts = s
            .world()
            .objects()
            .iter()
            .map(|o| &o.track)
            .filter(|t| t.skill() == 77 && t.object == Some(30562))
            .collect::<Vec<_>>();
        if x == Some(713) {
            assert_eq!(
                bolts.iter().map(|t| t.pose.x).collect::<Vec<_>>(),
                [691., 691., 616., 541.]
            );
            assert_eq!(bolts.iter().filter(|t| t.strike().is_some()).count(), 1);
            assert!(bolts.iter().all(|t| t.pose.y == 255. && t.pose.z == 0.));
        } else {
            assert!(bolts.is_empty());
        }
        s.advance(665.);
        let r = s.report();
        let born = |id| {
            r.summon_objects
                .iter()
                .filter(move |q| q.1 == 60022 && q.2 == id)
                .map(|q| q.0)
        };
        let contacts = r
            .summon_contacts
            .iter()
            .filter(|q| q.1 == 60022)
            .map(|q| q.0);
        if x == Some(713) {
            check_times(born(48012), &[4060., 4060., 4113., 4166., 4663., 5669.]);
            check_times(born(30562), &[5055., 5055., 5108., 5161.]);
            check_times(born(30560), &[5658.]);
            check_times(contacts, &[5060., 5239., 5417., 5663.]);
        } else {
            assert_eq!(born(48012).count(), 0);
            check_times(contacts, &[]);
        }
    }
}

#[test]
fn u077_the_first_targeted_bolt_survives_its_second_pulse_only() {
    let mut s = ring_trial(77, 1, Some(713), 6070.);
    let r = s.report();
    check_times(
        r.summon_contacts
            .iter()
            .filter(|q| q.1 == 60022)
            .map(|q| q.0),
        &[5060., 5239., 5417., 5663., 5913.],
    );
    let bolt = &s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(30560))
        .unwrap()
        .track;
    assert_eq!(bolt.count, 2);
    s.advance(230.);
    let r = s.report();
    check_times(
        r.summon_removals
            .iter()
            .filter(|q| q.1 == 60022 && q.2 == 30560)
            .map(|q| q.0),
        &[6165.],
    );
}

#[test]
fn u078_aquarius_launches_three_spears_and_drops_blocks_from_three_heights() {
    for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
        let mut s = ring_trial(78, dir, x, 5850.);
        let r = s.report();
        let births = |id| {
            r.summon_objects
                .iter()
                .filter(move |e| e.1 == 60020 && e.2 == id)
                .map(|e| e.0)
        };
        let contacts = r
            .summon_contacts
            .iter()
            .filter(|e| e.1 == 60020)
            .map(|e| e.0);
        if x != Some(713) {
            assert!(!r.summon_objects.iter().any(|q| q.1 == 60020));
            check_times(contacts, &[]);
            continue;
        }
        check_times(births(30574), &[3878., 3952., 4027.]);
        check_times(births(48012), &[5309.; 3]);
        check_times(births(30561), &[5804.; 3]);
        check_times(contacts, &[4253., 4327., 4402., 4600.]);
        let heights = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .map(|o| &o.track)
                .filter(|t| t.object == Some(30561))
                .map(|t| t.pose.z)
                .collect::<Vec<_>>()
        };
        assert_eq!(heights(&s), [120., 240., 360.]);
        s.advance(480.);
        let z = heights(&s);
        assert_eq!(z.len(), 3);
        for ((&actual, start), born) in z.iter().zip([120., 240., 360.]).zip(births(30561)) {
            let descent = (s.world().now() - born - 405.) * 0.6;
            assert!((actual - (start - descent)).abs() < 0.1, "{z:?} at {born}");
        }
        s.advance(600.);
        let r = s.report();
        check_times(
            r.summon_contacts
                .iter()
                .filter(|e| e.1 == 60020)
                .map(|e| e.0)
                .skip(4),
            &[6213., 6346., 6546.],
        );
        check_times(
            r.summon_removals
                .iter()
                .filter(|e| e.1 == 60020 && e.2 == 30561)
                .map(|q| q.0),
            &[6412., 6612., 6812.],
        );
    }
}

#[test]
fn u079_flame_hulk_keeps_vertical_waves_separate_from_its_own_slashes() {
    for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
        let mut s = ring_trial(79, dir, x, 3740.);
        let wave = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(30564));
        if x == Some(713) {
            let wave = &wave.unwrap().track;
            assert_eq!(wave.pose.z, 123.);
            assert_eq!(wave.pose.dir, -1);
            assert_eq!(wave.count, 1);
            assert_eq!(wave.skill(), 79);
        } else {
            assert!(wave.is_none());
        }
        s.advance(2110.);
        let r = s.report();
        let unit = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(60023))
            .unwrap()
            .track;
        let contacts = r
            .summon_contacts
            .iter()
            .filter(|e| e.1 == 60023)
            .map(|e| e.0);
        if x == Some(713) {
            assert_eq!(unit.count, 4);
            check_times(
                r.summon_objects
                    .iter()
                    .filter(|e| e.1 == 60023 && e.2 == 30564)
                    .map(|e| e.0),
                &[3532., 5210.],
            );
            check_times(
                r.summon_removals
                    .iter()
                    .filter(|e| e.1 == 60023 && e.2 == 30564)
                    .map(|e| e.0),
                &[4087., 5766.],
            );
            check_times(contacts, &[3444., 3536., 3962., 5122., 5215., 5640.]);
        } else {
            assert_eq!(unit.count, 0);
            check_times(contacts, &[]);
            assert!(!r.summon_objects.iter().any(|e| e.1 == 60023));
        }
    }
}

#[test]
fn u080_freet_breath_and_bite_are_direct_but_the_fireball_needs_contact() {
    for (dir, x) in [
        (1, Some(713)),
        (-1, Some(713)),
        (1, Some(513)),
        (1, None),
        (1, Some(1500)),
    ] {
        let s = ring_trial(80, dir, x, 5850.);
        let r = s.report();
        let placed = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(60030))
            .unwrap();
        let landed = x == Some(713) || x == Some(513);
        assert_eq!(placed.track.count, if landed { 2 } else { 0 });
        let contacts = r
            .summon_contacts
            .iter()
            .filter(|e| e.1 == 60030)
            .map(|e| e.0);
        check_times(contacts, if landed { &[3371., 4231., 5032.] } else { &[] });
        check_times(
            r.summon_objects
                .iter()
                .filter(|e| e.1 == 60030 && e.2 == 30565)
                .map(|e| e.0),
            if landed { &[4227.] } else { &[] },
        );
        check_times(
            r.summon_removals
                .iter()
                .filter(|e| e.1 == 60030 && e.2 == 30565)
                .map(|e| e.0),
            if landed { &[4235.] } else { &[] },
        );
    }
}

#[test]
fn u080_guided_ring_member_demos_run_through_the_captured_attacks() {
    for (id, unit, hits) in [
        (44, 901, 4),
        (45, 109012315, 8),
        (46, 902, 9),
        (47, 904, 4),
        (76, 60021, 5),
        (77, 60022, 4),
        (78, 60020, 4),
        (79, 60023, 6),
        (80, 60030, 3),
    ] {
        let scene = Scenario::new(SkillKey::new(3, 2, id), 0).unwrap();
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(r.begin, [(0., 310)]);
        let times: Vec<_> = r
            .summon_contacts
            .iter()
            .filter(|q| q.1 == unit)
            .map(|q| q.0)
            .collect();
        assert_eq!(times.len(), hits, "member {id} at {} ms: {times:?}", r.time);
    }
}

fn dark_lunacy(variant: u32, dir: i32, bag: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 85), variant).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["hp"] = 5000.into();
    scene.options["targets"] = if bag {
        json!([{"x":713,"y":255,"mode":"lock"}])
    } else {
        json!([])
    };
    Session::new(crate::media(), scene).unwrap()
}

#[test]
fn u085_after_ring_separates_louise_from_six_meteor_volleys() {
    use dnf_sim::world::EventKind;
    let key = SkillKey::new(3, 2, 85);
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = dark_lunacy(v, dir, bag);
            assert!(!s.press_skill(key, v));
            s.replay();
            let r = s.report();
            assert!(r.refused.is_empty(), "{v} {:?}", r.refused);
            let mut voices = Vec::new();
            if bag {
                voices.push("R_POSTICUSLUNA_AUXO_DEPOSIT");
            }
            if v != 1 {
                voices.extend(["R_WZ_BLACK_LUNATIC", "BLACK_LUNATIC_START"]);
            }
            assert!(r.missing.iter().all(|m| m.1 == "voice"));
            assert_eq!(
                r.missing.iter().map(|m| m.2.as_str()).collect::<Vec<_>>(),
                voices
            );
            let at = r.begin[1].0;
            near(r.end[1].0 - at, 461.);
            let events = || s.world().events().iter().filter(|e| e.skill == key);
            let count = |id| {
                events()
                    .filter(
                        |e| matches!(e.kind, EventKind::Register { object, .. } if object == id),
                    )
                    .count()
            };
            let hits: Vec<_> = events()
                .filter(|e| matches!(e.kind, EventKind::Accept { .. }))
                .map(|e| e.time - at)
                .collect();
            let hp = s.world().actor().hp;
            assert!(
                (hp - if v == 2 { 7400 } else { 5000 }).abs() <= 2,
                "{v} hp={hp}"
            );
            if v == 1 {
                assert_eq!(
                    (count(109117408), count(109086982), count(109086983)),
                    (1, 0, 0)
                );
                assert_eq!(count(109127721), if bag { 18 } else { 0 });
                if bag {
                    let expected: Vec<_> = (0..6)
                        .flat_map(|n| {
                            (0..3).map(move |j| 2124. + 1265. * n as f64 + 100. * j as f64)
                        })
                        .collect();
                    check_times(hits.iter().copied(), &expected);
                }
            } else {
                assert_eq!(
                    (count(109117408), count(109086982), count(109086983)),
                    (0, 1, 5)
                );
                assert_eq!(
                    events()
                        .filter(|e| matches!(e.kind, EventKind::Remove { object: 109086983 }))
                        .count(),
                    3
                );
                assert_eq!(count(109127721), 0);
                if bag {
                    assert_eq!(
                        (count(109083760), count(109086979), count(109086980)),
                        (24, if v == 2 { 6 } else { 5 }, 10)
                    );
                    assert_eq!(hits.len(), if v == 2 { 41 } else { 37 }, "{v} {hits:?}");
                    near(hits[0], 519.);
                    near(hits[1], if v == 2 { 1286. } else { 1512. });
                } else {
                    assert_eq!(count(109083760) + count(109086979) + count(109086980), 0);
                }
            }
            if !bag {
                assert!(hits.is_empty());
            }
            s.advance(6000.);
            assert!(
                !s.world()
                    .objects()
                    .iter()
                    .any(|o| o.track.request().key == key)
            );
            s.reset();
            assert_eq!(s.world().actor().hp, 5000);
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn u085_turning_only_swaps_the_outer_meteors() {
    for dir in [1, -1] {
        let mut s = dark_lunacy(1, dir, true);
        s.play_to(5400.);
        let rocks: Vec<_> = s
            .world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(109127721))
            .map(|o| (o.track.from.x, o.track.from.y))
            .collect();
        let dx = 129. * dir as f64;
        assert_eq!(rocks, [(613., 298.), (613. + dx, 234.), (613. - dx, 234.)]);
    }
}

#[test]
fn u094_field_freezes_only_on_hits_and_vp2_follows_the_caster() {
    for v in [0, 2] {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(94, v, dir, bag);
            tap(&mut s, "A");
            s.advance(240.);
            let field = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(25527))
                .unwrap();
            assert_eq!(
                field.track.pose.x,
                613. + if v == 2 { 0. } else { 200. * dir as f64 }
            );
            s.advance(11000.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{:?}", r.missing);
            near(r.end[0].0, 414.);
            near(r.objects[0].0, 109.);
            let caught = bag && (v == 2 || dir == 1);
            let expected: Vec<_> = if !caught {
                vec![]
            } else if v == 2 {
                (0..20).map(|n| 372. + 500. * f64::from(n)).collect()
            } else {
                (0..15).map(|n| 371. + 150.6 * f64::from(n)).collect()
            };
            check_times(r.contacts.iter().map(|o| o.0), &expected);
            near(
                r.removals[0].0,
                if v == 2 {
                    10876.
                } else if caught {
                    3596.
                } else {
                    2834.
                },
            );
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
            let hp = s.world().actor().hp;
            tap(&mut s, "shift");
            assert_eq!(hp - s.world().actor().hp, if v == 2 { 425 } else { 500 });
            s.advance(35000.);
            assert!(!s.world().has("moonshadeGuard"));
        }
    }
}

#[test]
fn u094_infection_spends_one_shared_pool_only_on_preexisting_minions() {
    use dnf_sim::world::EventKind;
    let key = SkillKey::new(3, 2, 94);
    for before in [true, false] {
        let mut s = session(94, 1, 1, true);
        let ring = SkillKey::new(3, 2, 310);
        if before {
            assert!(s.press_skill(ring, 0));
            s.input("A", false);
            s.advance(3100.);
        }
        assert!(s.press_skill(key, 1), "{:?}", s.report().refused);
        s.input("A", false);
        s.advance(500.);
        if !before {
            assert!(s.press_skill(ring, 0));
            s.input("A", false);
        }
        s.advance(8000.);
        let events = || s.world().events().iter().filter(|e| e.skill == key);
        let expected = if before { 30 } else { 0 };
        assert_eq!(
            events()
                .filter(|e| matches!(e.kind, EventKind::Register { object: 30582, .. }))
                .count(),
            expected
        );
        assert_eq!(
            events()
                .filter(|e| matches!(e.kind, EventKind::Accept { .. }))
                .count(),
            expected
        );
        assert!(!events().any(|e| matches!(
            e.kind,
            EventKind::Register { object: 25527, .. } | EventKind::Missing { .. }
        )));
        assert_eq!(s.world().var("moonshadeCharges"), 30. - expected as f64);
        s.advance(8000.);
        assert!(!s.world().has("moonshadeInfection"));
    }
}

#[test]
fn u094_following_field_reacquires_before_the_next_reset() {
    for (turn, expected) in [(4330., 6), (7600., 7)] {
        let mut s = session(94, 2, 1, true);
        tap(&mut s, "A");
        s.advance(1120.);
        s.input("up", true);
        s.advance(1580.);
        s.input("up", false);
        s.advance(turn - 2700.);
        assert_eq!(s.report().contacts.len(), 3);
        s.input("down", true);
        s.advance(1580.);
        s.input("down", false);
        s.advance(12050. - turn - 1580.);
        let hits = s.report().contacts;
        assert_eq!(hits.len(), expected, "{hits:?}");
        assert!((turn + 150. ..turn + 260.).contains(&hits[3].0));
        near(hits[4].0, if expected == 6 { 4872. } else { 7874. });
        if expected == 7 {
            assert!(hits[4].0 - hits[3].0 < 100.);
        }
    }
}

#[test]
fn u094_no_infection_target_without_minions_or_in_an_empty_ring() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(94, 1, dir, bag);
        if !bag {
            assert!(s.press_skill(SkillKey::new(3, 2, 310), 0));
            s.input("A", false);
            s.advance(3100.);
        }
        assert!(s.press_skill(SkillKey::new(3, 2, 94), 1));
        s.advance(16480.);
        let r = s.report();
        assert!(r.contacts.is_empty());
        assert!(!r.objects.iter().any(|o| o.1 == 30582 || o.1 == 25527));
        assert!(!s.world().has("moonshadeInfection"));
    }
}

#[test]
fn u096_the_moon_places_lamos_after_recovery_and_only_her_hand_has_five_contacts() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(96, 0, dir, bag);
        tap(&mut s, "A");
        s.advance(2500.);
        assert!(s.world().active().is_none());
        assert!(s.report().summons.is_empty());
        assert_eq!(s.world().objects()[0].track.pose.z, 350.);
        s.advance(10000.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        near(r.end[0].0, 258.);
        near(r.objects[0].0, 117.);
        near(r.removals.iter().find(|o| o.1 == 25706).unwrap().0, 6946.);
        assert_eq!(r.summons.len(), 1);
        assert_eq!(r.summons[0].1, 914);
        near(r.summons[0].0, 3614.);
        let unit = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(914))
            .unwrap()
            .track;
        assert_eq!((unit.pose.x, unit.pose.z), (613. + 200. * dir as f64, 0.));
        if bag {
            assert!(r.summon_objects.iter().all(|x| (x.1, x.2) == (914, 25707)));
            let times = if dir == 1 {
                vec![
                    3618., 4420., 5717., 5801., 5883., 5965., 6100., 6840., 6954., 7307., 7857.,
                    8271., 10053., 10162., 10662., 11308., 11712.,
                ]
            } else {
                vec![
                    3776., 5320., 5407., 5495., 5581., 5714., 6613., 6723., 7228., 7863., 8272.,
                    9682., 9802., 10156., 10923., 11331., 12422.,
                ]
            };
            check_times(
                r.summon_contacts.iter().filter(|o| o.1 == 914).map(|o| o.0),
                &times,
            );
            near(r.summon_removals[0].0 - r.summon_objects[0].0, 1542.);
        } else {
            assert!(r.summon_objects.is_empty() && r.contacts.is_empty());
        }
    }
}

#[test]
fn u096_hive_uses_the_present_summon_without_paying_for_another() {
    let key = SkillKey::new(3, 2, 96);
    let mut s = Session::new(crate::media(), Scenario::new(key, 0).unwrap()).unwrap();
    s.play_to(2450.);
    assert!(!s.press_skill(key, 0));
    s.advance(1758.);
    assert!(!s.press_skill(key, 0));
    // The 6090 ms sequence has 6336 ms between the two input receipts.
    // At 6090 ms the other sampled opener's hand can still be attacking.
    s.advance(2128.);
    let cd = s.world().cooldown(96);
    assert!(s.press_skill(key, 0), "{:?}", s.report().refused);
    s.advance(1050.);
    let r = s.report();
    assert_eq!(r.summons.len(), 1);
    assert_eq!(r.costs.len(), 1);
    assert!(
        r.motions.iter().any(|(at, path, rate)| *at == r.begin[1].0
            && path.ends_with("eclipsehivecast.ani")
            && *rate == 2.291),
        "{:?} {:?} {:?}",
        r.motions,
        r.begin,
        r.end
    );
    let second = r.begin[1].0;
    near(second, 6336.);
    near(r.end[1].0 - second, 464.);
    near(cd - s.world().cooldown(96), 1050.);
    check_times(
        r.summon_contacts
            .iter()
            .filter(|o| o.0 > second)
            .map(|o| o.0 - second),
        &[435., 518., 873.],
    );
    s.replay();
    assert_eq!(s.report().summon_contacts.len(), 17);
}

fn dismiss_after(id: u32, at: f64, bag: bool) -> Session {
    let mut s = session(129, 0, 1, bag);
    if id != 129 {
        assert!(s.press_skill(SkillKey::new(3, 2, id), 0));
        s.input("A", false);
        s.advance(at);
    }
    assert!(
        s.press_skill(SkillKey::new(3, 2, 129), 0),
        "{:?}",
        s.report().refused
    );
    s.input("A", false);
    s
}

#[test]
fn u129_dismissal_keeps_flying_objects_and_hailom_returns_on_a_room_tick() {
    for (id, at, bag, n, landing) in [
        (129, 0., true, 0, 3544.),
        (129, 0., false, 0, 2339.),
        (315, 2223., true, 4, 6550.),
        (310, 3321., true, 15, 6550.),
        (310, 3296., false, 15, 5340.),
    ] {
        let mut s = dismiss_after(id, at, bag);
        let units = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.stage.summon)
                .count()
        };
        s.advance(800.);
        assert_eq!(units(&s), n);
        s.advance(120.);
        assert_eq!(units(&s), 0);
        s.advance(463.);
        assert!(!s.press_skill(SkillKey::new(3, 2, 129), 0));
        s.advance(7800.);
        let r = s.report();
        near(r.end.last().unwrap().0 - at, 319.);
        assert!(
            r.missing
                .iter()
                .all(|m| m.1 == "voice" && m.2 == "R_POSTICUSLUNA_AUXO_DEPOSIT"),
            "{:?}",
            r.missing
        );
        assert_eq!(units(&s), 1, "{id} {:?}", r.summons);
        assert_eq!(r.summons.last().unwrap().1, 918);
        near(r.summons.last().unwrap().0, landing);
        if id == 310 && bag {
            for (obj, when) in [(30362, 1865.), (30363, 2839.)] {
                let born = r
                    .summon_objects
                    .iter()
                    .find(|o| o.1 == 902 && o.2 == obj)
                    .unwrap();
                near(born.0 - at, when);
            }
            let hits = r
                .summon_contacts
                .iter()
                .filter(|o| o.1 == 902 && o.0 > at + 1800.)
                .map(|o| o.0 - at);
            check_times(hits, &[2597., 2670., 2843., 4650., 6701., 8760.]);
        }
        if !bag || id == 129 {
            assert!(r.contacts.is_empty());
        }
    }
}

#[test]
fn u129_lamos_leaves_after_four_end_hits_without_a_hand() {
    let mut s = dismiss_after(96, 3805., true);
    s.advance(1890.);
    assert!(
        s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(914))
    );
    s.advance(800.);
    assert!(
        !s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(914))
    );
    let r = s.report();
    assert!(r.summon_objects.is_empty());
    check_times(
        r.summon_contacts
            .iter()
            .filter(|o| o.0 > 3805. && o.1 == 914)
            .map(|o| o.0 - 3805.),
        &[493., 618., 822., 1030.],
    );
}

#[test]
fn u168_collisions_hold_once_while_the_large_bottle_clears_nearby_targets() {
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(168, v, dir, bag);
            tap(&mut s, "A");
            s.advance(750.);
            let r = s.report();
            assert!(r.missing.is_empty(), "{v} {:?}", r.missing);
            near(r.end[0].0, 295.);
            near(r.objects[0].0, 165.);
            let bottle = &s.world().objects()[0].track;
            let caught = dir == 1 && bag;
            if caught {
                check_times(
                    r.contacts.iter().map(|o| o.0),
                    &[match v {
                        0 => 176.,
                        1 => 569.,
                        _ => 168.,
                    }],
                );
                let status = &s.world().targets()[0].statuses;
                if v == 2 {
                    assert!(status.contains_key("blind") && status.contains_key("slow"));
                    assert!(!status.contains_key("overpower"));
                    assert_eq!((bottle.pose.x, bottle.pose.z), (713., 111.));
                } else {
                    assert!(status.contains_key("overpower"));
                }
            } else {
                assert!(r.contacts.is_empty() && r.states.is_empty());
                near(
                    bottle.pose.x,
                    613. + dir as f64 * if v == 1 { 246. } else { 348. },
                );
            }
            s.advance(3250.);
            assert!(s.world().targets().iter().all(|b| b.statuses.is_empty()));
            if v != 2 || !caught {
                let r = s.report();
                let at = match (v, caught) {
                    (1, true) => 1406.,
                    (1, false) => 1358.,
                    (_, false) => 1450.,
                    _ => 1014.,
                };
                near(r.removals[0].0, at);
                assert!(s.world().objects().is_empty());
            }
        }
    }
}

#[test]
fn u168_two_charges_are_spent_and_recovered_individually() {
    let key = SkillKey::new(3, 2, 168);
    for v in 0..=2 {
        let mut s = session(168, v, 1, true);
        tap(&mut s, "A");
        s.advance(1910.);
        assert_eq!(s.press_skill(key, v), v == 1);
        s.input("A", false);
        s.advance(1950.);
        assert!(!s.press_skill(key, v));
        if v == 1 {
            near(s.world().cooldown(168), 11140.);
            s.advance(11200.);
            assert!(s.press_skill(key, 1));
            near(s.world().cooldown(168), 14940.);
        }
    }
}

#[test]
fn u168_long_hold_and_tap_both_keep_one_victim_through_the_tenth_hit() {
    for held in [55., 980.] {
        let mut scene = Scenario::new(SkillKey::new(3, 2, 168), 2).unwrap();
        scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock","id":"first"},{"x":714,"y":255,"mode":"lock","id":"second"}]);
        scene.inputs[1].time = held;
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert!(r.contacts.iter().all(|o| o.1 == "first"));
        check_times(
            r.contacts.iter().map(|o| o.0),
            &[
                167., 1722., 3276., 4834., 6384., 7935., 9493., 11049., 12600., 14154.,
            ],
        );
        assert_eq!(r.objects.len(), 1);
        assert!(r.removals.is_empty());
        s.advance(10000.);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn u168_the_large_blast_can_hold_two_targets_in_different_frames() {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 168), 1).unwrap();
    scene.options["targets"] = json!([
        {"id":"initial","x":713,"y":255,"mode":"lock"},
        {"id":"edge","x":1050,"y":255,"mode":"lock"},
        {"id":"outside","x":1140,"y":255,"mode":"lock"}
    ]);
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.play_to(420.);
    assert!(s.report().contacts.is_empty());
    let p = s.world().objects()[0].track.pose;
    assert!(p.z > 130.);
    s.play_to(1000.);
    let r = s.report();
    assert_eq!(
        r.contacts.iter().map(|o| o.1.as_str()).collect::<Vec<_>>(),
        ["initial", "edge"]
    );
    near(r.contacts[1].0 - r.contacts[0].0, 110.);
    assert!(s.world().targets()[1].statuses.contains_key("overpower"));
    assert!(s.world().targets()[2].statuses.is_empty());
}

fn order(s: &mut Session, id: u32) {
    assert!(
        s.press_skill(SkillKey::new(3, 2, id), 0),
        "{id} {:?}",
        s.report().refused
    );
    s.input("A", false);
}

#[test]
fn u302_wait_keeps_the_same_spirits_and_resumes_without_backlogged_hits() {
    for whip in [false, true] {
        let mut s = session(302, 0, 1, true);
        order(&mut s, 315);
        s.advance(3500.);
        let ids = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .filter(|o| o.track.stage.summon)
                .map(|o| o.track.origin.entity)
                .collect::<Vec<_>>()
        };
        let first = ids(&s);
        assert_eq!(first.len(), 4);
        let count = s.report().summon_contacts.len();
        order(&mut s, 302);
        assert!(s.world().has("summonWait"));
        s.advance(1780.);
        if whip {
            order(&mut s, 20);
        }
        s.advance(if whip { 3040. } else { 1750. });
        let waiting = s.report();
        assert_eq!(waiting.summon_contacts.len(), count);
        assert_eq!(waiting.contacts.len() - count, if whip { 6 } else { 0 });
        assert_eq!(ids(&s), first);
        order(&mut s, 302);
        assert!(!s.world().has("summonWait"));
        s.advance(970.);
        let r = s.report();
        let at = r.begin.last().unwrap().0;
        near(r.end.last().unwrap().0 - at, 341.);
        let hits = r
            .summon_contacts
            .iter()
            .filter(|o| o.0 > at)
            .map(|o| o.0 - at);
        check_times(
            hits,
            if whip {
                &[105., 105., 160., 165., 169.]
            } else {
                &[150., 150., 201., 236., 246.]
            },
        );
        assert_eq!(ids(&s), first);
        assert_eq!(r.summons.len(), 4);
        s.reset();
        assert!(!s.world().has("summonWait"));
    }
}

#[test]
fn u302_wait_allows_in_flight_needles_and_the_lamos_landing() {
    let mut s = session(302, 0, 1, true);
    order(&mut s, 310);
    s.advance(3530.);
    order(&mut s, 302);
    s.advance(3500.);
    let r = s.report();
    assert!(s.world().has("summonWait"));
    assert_eq!(r.summons.len(), 15);
    assert!(r.summon_objects.iter().any(|o| o.0 > 3530. && o.2 == 30364));
    assert!(r.summon_contacts.iter().any(|o| o.0 > 4500. && o.1 == 902));
    assert!(
        !r.summon_objects
            .iter()
            .any(|o| o.0 > 3530. && matches!(o.2, 30360 | 30555 | 30565))
    );
    order(&mut s, 302);
    s.advance(850.);
    let r = s.report();
    assert!(r.summon_contacts.iter().any(|o| o.0 > 7030. && o.1 == 904));
    assert_eq!(r.summons.len(), 15);

    let mut s = session(302, 0, 1, true);
    order(&mut s, 302);
    s.advance(1550.);
    order(&mut s, 96);
    s.advance(6300.);
    let r = s.report();
    assert_eq!(r.summons.len(), 1);
    assert_eq!(r.summon_contacts.len(), 1);
    assert!(r.summon_objects.is_empty());
    order(&mut s, 96);
    s.advance(1500.);
    assert_eq!(s.report().summon_contacts.len(), 4);
    assert!(s.world().has("summonWait"));
}

#[test]
fn u302_louise_can_resume_a_finished_volley_but_not_during_dark_lunacy() {
    for dark in [false, true] {
        let mut s = session(302, 0, 1, true);
        order(&mut s, 310);
        s.advance(3600.);
        if dark {
            order(&mut s, 85);
        }
        s.advance(2600.);
        order(&mut s, 302);
        s.advance(2000.);
        order(&mut s, 302);
        s.advance(1600.);
        let r = s.report();
        assert_eq!(
            r.summon_objects
                .iter()
                .any(|o| o.0 > 8200. && o.1 == 902 && o.2 == 30360),
            !dark
        );
    }
}

#[test]
fn u310_lesser_spirits_and_hodor_attack_from_the_ring_in_both_directions() {
    for dir in [1, -1] {
        let mut s = ring_trial(310, dir, Some(713), 3200.);
        for (id, unit) in [
            (21, 60007),
            (22, 60006),
            (23, 60008),
            (24, 60009),
            (25, 900),
            (311, 917),
        ] {
            let member = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(unit))
                .unwrap();
            assert_eq!(member.track.request().key, SkillKey::new(3, 2, id));
        }
        s.replay();
        let r = s.report();
        assert_eq!(r.summons.len(), 15);
        let hits = |unit| {
            r.summon_contacts
                .iter()
                .filter(move |o| o.1 == unit)
                .map(|o| o.0)
        };
        check_times(hits(60007), &[3430., 3485., 4501., 4552., 5571., 5626.]);
        check_times(hits(60006), &[3334., 4977., 4994.]);
        check_times(hits(60008), &[3138., 4196., 5255.]);
        check_times(hits(60009), &[3317., 4377., 5436.]);
        check_times(
            hits(900),
            &[
                3524., 3532., 4023., 4024., 4024., 4024., 4024., 4521., 4722., 4923., 5676.,
            ],
        );
        let children: Vec<_> = r
            .summon_objects
            .iter()
            .filter(|o| o.1 == 900)
            .map(|o| o.2)
            .collect();
        assert_eq!(
            children,
            [
                30370, 30371, 30372, 30372, 30372, 30372, 30372, 30372, 30372, 30372
            ]
        );
        assert!(r.motions.is_empty());
        assert_eq!(r.contacts.len(), r.summon_contacts.len());
    }
    for x in [None, Some(1500)] {
        let s = ring_trial(310, 1, x, 5850.);
        let r = s.report();
        assert!(r.contacts.is_empty());
        assert!(r.summon_objects.is_empty());
    }
}

#[test]
fn u310_scattered_summons_can_pursue_a_stationary_target() {
    for (dx, dy) in [(300., 0.), (48., 73.)] {
        let mut scene = Scenario::new(SkillKey::new(3, 2, 310), 0).unwrap();
        scene.options["targets"] = json!([{"x":913. - dx, "y":255. - dy, "mode":"lock"}]);
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(5850.);
        let r = s.report();
        for unit in [60007, 60006, 60008, 60009, 900] {
            assert!(
                r.summon_contacts.iter().any(|o| o.1 == unit),
                "{unit} at {dx} {dy}"
            );
        }
    }
}

#[test]
fn u311_kuruta_keeps_its_own_variant_and_does_not_double_count_the_wallop() {
    for v in 0..=2 {
        for (dir, x) in [(1, Some(713)), (-1, Some(713)), (1, None), (1, Some(1500))] {
            let s = ring_option(311, v, dir, x, 5850.);
            for t in s
                .world()
                .objects()
                .iter()
                .map(|o| &o.track)
                .filter(|t| t.stage.summon)
            {
                assert_eq!(t.variant(), if t.object == Some(917) { v } else { 0 });
            }
            let r = s.report();
            let expected: &[f64] = if x != Some(713) {
                &[]
            } else if v == 2 {
                &[3252., 3879., 4597., 5633.]
            } else {
                &[3162., 4294., 5011.]
            };
            check_times(
                r.summon_contacts.iter().filter(|o| o.1 == 917).map(|o| o.0),
                expected,
            );
            assert!(!r.summon_objects.iter().any(|o| o.1 == 917));
            assert_eq!(r.begin, [(0., 310)]);
        }
    }
    let s = ring_trial(310, 1, Some(713), 10100.);
    check_times(
        s.report()
            .summon_contacts
            .iter()
            .filter(|o| o.1 == 917)
            .map(|o| o.0),
        &[
            3255., 3877., 4587., 5629., 6631., 7251., 7962., 9004., 9999.,
        ],
    );
}

#[test]
fn u311_roar_and_wallop_have_distinct_windups() {
    for v in 0..=2 {
        let mut s = ring_option(311, v, 1, Some(713), 2900.);
        let pattern = |s: &Session| {
            s.world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(917))
                .unwrap()
                .track
                .value("tauPattern") as u32
        };
        assert_eq!(pattern(&s), 3);
        s.play_to(3200.);
        assert_eq!(pattern(&s), if v == 2 { 3 } else { 0 });
        for (at, expected) in if v == 2 {
            [(3760., 2), (4400., 1), (5500., 1)]
        } else {
            [(4200., 2), (4850., 1), (5840., 1)]
        } {
            s.play_to(at);
            assert_eq!(pattern(&s), expected, "{at} variant {v}");
        }
    }
}

#[test]
fn u312_anger_interrupts_the_existing_bull_and_restarts_with_the_opener() {
    let key = SkillKey::new(3, 2, 312);
    for v in 0..=2 {
        for (dir, bag) in [(1, true), (-1, true), (1, false)] {
            let mut s = session(312, v, dir, bag);
            assert!(!s.press_skill(key, v));
            assert!(s.report().costs.is_empty());
            order(&mut s, 310);
            s.advance(3600.);
            let unit = |s: &Session| {
                s.world()
                    .objects()
                    .iter()
                    .find(|o| o.track.object == Some(917))
                    .unwrap()
                    .track
                    .origin
                    .entity
            };
            let actor = unit(&s);
            let at = s.world().time();
            let paid = s.report().costs.len();
            if v == 2 && !bag {
                assert!(!s.press_skill(key, v));
                assert!(s.report().begin.len() == 1 && s.report().costs.len() == paid);
                continue;
            }
            assert!(s.press_skill(key, v), "{:?}", s.report().refused);
            s.input("A", false);
            s.advance(4200.);
            assert_eq!(unit(&s), actor);
            let r = s.report();
            assert_eq!(r.begin.len(), 2);
            assert_eq!(r.summons.len(), 15);
            assert_eq!(r.motions.len(), if v == 2 { 0 } else { 2 });
            near(r.end[1].0 - at, if v == 2 { 0. } else { 801. });
            let expected: &[f64] = match (v, dir, bag) {
                (_, _, false) => &[],
                (2, _, _) => &[7., 561., 951., 1333., 1718., 2199.],
                (_, -1, _) => &[445.],
                (1, _, _) => &[446., 1705.],
                _ => &[440., 994., 1377., 1765., 2152., 2636.],
            };
            let hits = || {
                r.summon_contacts
                    .iter()
                    .filter(|o| o.1 == 917 && o.0 >= at)
                    .map(|o| o.0 - at)
            };
            check_times(hits().filter(|&t| t < 2800.), expected);
            if bag {
                near(
                    hits().nth(expected.len()).unwrap(),
                    [3700., 3040., 3210.][v as usize],
                );
            }
        }
    }
}
#[test]
fn u312_dismissed_or_unrelated_summons_cannot_take_the_order() {
    for lead in [315, 310] {
        let mut s = session(312, 0, 1, true);
        order(&mut s, lead);
        s.advance(3200.);
        if lead == 310 {
            order(&mut s, 129);
            s.advance(2500.);
        }
        let paid = s.report().costs.len();
        for v in 0..=2 {
            assert!(!s.press_skill(SkillKey::new(3, 2, 312), v));
        }
        assert_eq!(s.report().costs.len(), paid);
    }
}

#[test]
fn u314_eclipse_keeps_the_bites_and_pulses_independent_until_lamos_returns() {
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let mut s = session(314, 0, dir, bag);
        order(&mut s, 96);
        s.advance(4700.);
        let at = s.world().time();
        order(&mut s, 314);
        s.advance(2600.);
        assert!(!s.press_skill(SkillKey::new(3, 2, 96), 0));
        s.advance(3600.);
        let r = s.report();
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert_eq!(r.summons.len(), 1);
        assert_eq!(r.summons[0].1, 914);
        assert!(
            r.motions
                .iter()
                .any(|o| o.1.ends_with("/bugfallcastbodycast.ani"))
        );
        near(
            r.motions
                .iter()
                .find(|o| o.1.ends_with("/bugfallcastbodyshoot.ani"))
                .unwrap()
                .0
                - at,
            795.,
        );
        near(r.end[1].0 - at, 1208.);
        for (list, due) in [(&r.effects, 797.), (&r.releases, 1862.)] {
            near(
                list.iter()
                    .find(|o| o.1.ends_with("/mealcasteffect_08.ani"))
                    .unwrap()
                    .0
                    - at,
                due,
            );
        }
        if bag {
            let attacks = || {
                r.summon_contacts
                    .iter()
                    .filter(|o| o.1 == 914 && o.0 >= at)
                    .map(|o| o.0 - at)
            };
            check_times(
                attacks().take(14),
                &[
                    909., 1221., 1531., 1838., 2147., 2455., 2459., 2555., 2656., 2755., 2860.,
                    2959., 3059., 4267.,
                ],
            );
            near(
                attacks().nth(14).unwrap(),
                if dir == 1 { 5313. } else { 5692. },
            );
            assert_eq!(
                r.contacts.len() - r.summon_contacts.len(),
                usize::from(dir == 1)
            );
        } else {
            assert!(r.contacts.is_empty());
        }
    }
}

#[test]
fn u314_the_order_needs_a_ready_lamos_and_survives_dismissal_before_placement() {
    let key = SkillKey::new(3, 2, 314);
    let mut s = session(314, 0, 1, true);
    assert!(!s.press_skill(key, 0));
    order(&mut s, 96);
    s.advance(3644.);
    assert_eq!(s.report().summons.len(), 1);
    assert!(!s.press_skill(key, 0));
    s.advance(900.);
    order(&mut s, 129);
    s.advance(2310.);
    assert!(!s.press_skill(key, 0));
    assert_eq!(s.report().costs.len(), 2);
    s.reset();
    order(&mut s, 96);
    s.advance(2800.);
    order(&mut s, 129);
    s.advance(1840.);
    let at = s.world().time();
    order(&mut s, 314);
    s.advance(4750.);
    assert_eq!(
        s.report()
            .summon_contacts
            .iter()
            .filter(|o| o.1 == 914 && o.0 >= at)
            .count(),
        14
    );
}

#[test]
fn u315_the_wink_cannot_replace_active_or_cooling_spirits() {
    let key = SkillKey::new(3, 2, 315);
    for (lead, delay) in [(315, 2535.), (310, 3487.)] {
        let mut s = session(315, 0, 1, true);
        order(&mut s, lead);
        s.advance(delay);
        assert_eq!(s.world().cooldown(315), 0.);
        for id in 21..=24 {
            assert!(s.world().cooldown(id) > 0.);
        }
        assert!(!s.press_skill(key, 0));
        assert_eq!(s.report().begin.len(), 1);
        order(&mut s, 129);
        s.advance(2800.);
        assert!(!s.press_skill(key, 0));
        assert_eq!(s.report().costs.len(), 2);
        s.advance(5200.);
        order(&mut s, 315);
        let before = s.report().summons.len();
        s.advance(1500.);
        assert_eq!(s.report().summons.len(), before + 4);
        s.advance(10100.);
        assert!(!s.press_skill(key, 0));
        assert_eq!(s.report().costs.len(), 3);
    }
}
#[test]
fn u315_the_guided_wink_includes_each_spirits_first_attack() {
    for id in [21, 22, 23, 24, 315] {
        let mut s = Session::new(
            crate::media(),
            Scenario::new(SkillKey::new(3, 2, id), 0).unwrap(),
        )
        .unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(r.summons.len(), 4);
        assert_eq!(r.begin, [(0., 315)]);
        for (_, unit) in &r.summons {
            assert!(
                r.summon_contacts.iter().any(|o| o.1 == *unit),
                "{id} {unit}"
            );
        }
    }
}

#[test]
fn u393_only_the_opening_contact_freezes_the_caster() {
    use dnf_sim::world::EventKind;
    for (dir, bag) in [(1, true), (-1, true), (1, false)] {
        let key = SkillKey::new(3, 2, 393);
        let mut s = session(393, 0, dir, bag);
        order(&mut s, 310);
        s.advance(3700.);
        let at = s.world().time();
        order(&mut s, 393);
        s.advance(3800.);
        let r = s.report();
        assert_eq!(r.motions.len(), 2);
        let shift = if bag { 0. } else { 60. };
        near(r.motions[1].0 - at, 836. - shift);
        near(r.end[1].0 - at, 2198. - shift);
        let effect =
            |suffix: &str| r.effects.iter().find(|o| o.1.ends_with(suffix)).unwrap().0 - at;
        near(effect("/highestecheverrae_08.ani"), 2041.);
        near(effect("/explosionfront_08.ani"), 1582. - shift);
        assert_eq!(
            r.effects
                .iter()
                .filter(|o| o.1.ends_with("/laser_body.ani"))
                .count(),
            7
        );
        for (id, start, end) in [(109072041, 1022., 2385.), (109072040, 1580., 3140.)] {
            near(
                r.objects.iter().find(|o| o.1 == id).unwrap().0 - at,
                start - shift,
            );
            near(
                r.removals.iter().find(|o| o.1 == id).unwrap().0 - at,
                end - shift,
            );
        }
        let expected: &[f64] = match (dir, bag) {
            (_, false) => &[],
            (-1, true) => &[395.],
            _ => &[
                395., 1027., 1100., 1175., 1250., 1325., 1400., 1475., 1550., 1587., 1625.,
            ],
        };
        check_times(
            s.world()
                .events()
                .iter()
                .filter(|e| e.skill == key && matches!(e.kind, EventKind::Accept { .. }))
                .map(|e| e.time - at),
            expected,
        );
        assert_eq!(
            r.summon_contacts
                .iter()
                .filter(|o| o.1 == 904 && o.0 >= at)
                .count(),
            if bag { 4 } else { 0 }
        );
        assert_eq!(r.summons.len(), 15);
    }
}
#[test]
fn u393_uses_the_live_king_after_other_inputs_but_never_after_dismissal() {
    for id in [30, 129] {
        let mut s = session(393, 0, 1, true);
        let key = SkillKey::new(3, 2, 393);
        assert!(!s.press_skill(key, 0));
        order(&mut s, 310);
        s.advance(3200.);
        order(&mut s, id);
        s.advance(2500.);
        assert_eq!(s.press_skill(key, 0), id == 30);
    }
}

#[test]
fn u394_the_direct_attack_requires_a_victim_but_both_room_waves_are_unconditional() {
    for dir in [1, -1] {
        for bag in [true, false] {
            let mut s = session(394, 0, dir, bag);
            tap(&mut s, "A");
            s.advance(7000.);
            let r = s.report();
            assert!(r.missing.is_empty());
            assert_eq!(&r.actor[..3], &[613., 255., 0.]);
            near(r.motions[1].0, 181.);
            near(r.end[0].0, 6302.);
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 30582).count(),
                usize::from(bag)
            );
            assert_eq!(r.objects.len(), 2 + usize::from(bag));
            for (id, ms) in [(109071987, 3364.), (109071988, 4622.)] {
                near(r.objects.iter().find(|o| o.1 == id).unwrap().0, ms);
            }
            if bag {
                check_times(r.contacts.iter().map(|o| o.0), &[1468., 3367., 4627.]);
            } else {
                assert!(r.contacts.is_empty());
            }
        }
    }
}

#[test]
fn u394_lamos_survives_the_awakening_and_can_be_summoned_after_it() {
    for (lead, delay, follow) in [(96, 7709., 394), (394, 16797., 96)] {
        let mut s = session(394, 0, 1, true);
        order(&mut s, lead);
        s.advance(delay);
        order(&mut s, follow);
        s.advance(7000.);
        let r = s.report();
        assert_eq!(r.summons.len(), 1);
        assert_eq!(r.summons[0].1, 914);
        assert_eq!(r.contacts.len() - r.summon_contacts.len(), 3);
        assert!(
            r.summon_contacts
                .iter()
                .any(|o| o.1 == 914 && o.0 > delay && o.0 < delay + 6300.)
        );
        assert_eq!(r.begin.len(), 2);
    }
}

#[test]
fn u394_returning_late_cannot_reopen_the_waves_collision() {
    let mut scene = Scenario::new(SkillKey::new(3, 2, 394), 0).unwrap();
    for (time, z) in [(1020., 700.), (3510., 0.)] {
        scene.inputs.push(dnf_runtime::Input {
            time,
            key: "target".into(),
            down: true,
            params: json!({"id":"1","x":713,"y":255,"z":z}),
        });
    }
    let mut s = Session::new(crate::media(), scene).unwrap();
    s.replay();
    let r = s.report();
    assert!(!r.objects.iter().any(|o| o.1 == 30582));
    check_times(r.contacts.iter().map(|o| o.0), &[4628.]);
}
