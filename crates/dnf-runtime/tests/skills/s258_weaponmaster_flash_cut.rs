//! Flash Cut, 7142 light sword, rank 18. Facing left never moves the bag.
//! Only the ground casts were observed with explicit VP selection.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::{EventKind, attack_bounds};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const CUT: SkillKey = SkillKey::new(0, 1, 258);

fn scene(vp: u32, dir: i32) -> Scenario {
    let mut sc = Scenario::new(CUT, vp).unwrap();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn near(actual: f64, native: f64) {
    assert!((actual - native).abs() <= 19.5, "{actual} vs {native} ms");
}

fn bg_depths(s: &Session) -> [i32; 2] {
    ["flashcutbg_01.ani", "flashcutbg_02.ani"].map(|name| {
        let mut layers = s.world().effects().iter().filter(|fx| {
            fx.track.request().key == CUT && fx.track.motion.clock.path.ends_with(name)
        });
        let depth = layers.next().expect("missing Flash Cut layer").depth;
        assert!(layers.next().is_none());
        depth
    })
}

#[test]
fn ground_beam_draws_over_the_actor_and_bag_even_on_a_miss() {
    // All 2,322 complete 7142 draw groups place BG_02 before the body
    // and BG_01 after it. Creation order is the reverse of draw order.
    for vp in 0..=2 {
        for (dir, empty) in [(1, false), (-1, false), (1, true)] {
            let mut sc = scene(vp, dir);
            if empty {
                sc.options["targets"] = json!([]);
            }
            let mut s = start(sc);
            s.play_to(450.);
            assert_eq!(bg_depths(&s), [1, -3]);
            s.play_to(2100.);
            assert!(s.world().effects().is_empty());
            if empty {
                assert!(s.report().hits.is_empty());
            }
        }
    }
}

#[test]
fn ground_finisher_writes_before_sensor_removal_without_reordering_earlier_cuts() {
    for (vp, dir) in [(0, 1), (1, 1), (2, 1), (2, -1)] {
        let mut s = start(scene(vp, dir));
        s.play_to(2100.);
        // Compare actual event order. The final two entities update at
        // the same time, so comparing only millisecond timestamps misses it.
        let mut events = s
            .events()
            .iter()
            .filter(|e| e.skill == CUT)
            .filter_map(|e| {
                let step = match &e.kind {
                    EventKind::Register { object: 30582, .. } => "spawn",
                    EventKind::Write { key, .. } if key != "attack1" => key.as_str(),
                    EventKind::Remove { object: 26051 } => "sensor",
                    EventKind::Remove { object: 30582 } => "receiver",
                    _ => return None,
                };
                Some((step, e.entity))
            });
        let repeats = if vp == 2 { 0 } else { 5 };
        for _ in 0..repeats {
            let (spawn, id) = events.next().unwrap();
            assert_eq!(spawn, "spawn");
            assert_eq!(events.next(), Some(("attack2", id)));
            assert_eq!(events.next(), Some(("receiver", id)));
        }
        let (spawn, id) = events.next().unwrap();
        assert_eq!(spawn, "spawn");
        assert_eq!(events.next(), Some(("attack3", id)));
        assert_eq!(events.next().unwrap().0, "sensor");
        assert_eq!(events.next(), Some(("receiver", id)));
        assert!(events.next().is_none());
    }
}

#[test]
fn mind_uses_the_same_receiver_but_keeps_its_own_order() {
    let mind = SkillKey::new(0, 1, 235);
    let mut s = start(Scenario::new(mind, 2).unwrap());
    s.play_to(1620.);
    let receiver = s
        .world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(30582))
        .unwrap();
    assert_eq!(receiver.track.request().key, mind);
    assert_eq!(receiver.track.stage.order, 0);
    let r = s.report();
    assert_eq!(
        r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
        [109128379, 30582, 109128388]
    );
    assert_eq!(r.hits[0].2, "attack2");
}

#[test]
fn each_delayed_write_has_its_own_source_and_the_last_one_finishes() {
    for vp in 0..=2 {
        let mut s = start(scene(vp, 1));
        s.play_to(2100.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty(), "{r:?}");
        assert_eq!(r.begin, [(0., 258)]);
        assert_eq!(r.costs, [(0., 2604, 5, Some(45000.))]);
        let fast = vp == 1;
        let dash = if fast { 129. } else { 321. };
        let delayed = if fast { 663. } else { 854. };
        assert_eq!(r.motions.len(), 3);
        assert_eq!(r.motions[0].2, if fast { 4.072 } else { 1.629 });
        near(r.motions[1].0, dash);
        near(r.motions[2].0, dash + 218.);
        near(r.end[0].0, dash + 837.);
        assert_eq!(r.effects.len(), 2);
        assert_eq!(r.releases.len(), 2);
        for (cue, ms) in [
            ("FLASHCUT_READY", 0.),
            ("SM_BOONGSAN", dash),
            ("SM_FLASHCUT", dash + 18.),
            ("FLASHCUT", dash + 18.),
            ("FLASHCUT_END", dash + 269.),
        ] {
            let calls: Vec<_> = r.voices.iter().filter(|v| v.1 == cue).collect();
            assert_eq!(calls.len(), 1);
            near(calls[0].0, ms);
        }
        for i in 0..2 {
            assert!(
                r.effects[i]
                    .1
                    .ends_with(&format!("flashcutbg_0{}.ani", i + 1))
            );
            assert_eq!(r.effects[i].1, r.releases[i].1);
            near(r.effects[i].0, dash + 18.);
            near(r.releases[i].0, dash + 638. + 40. * i as f64);
        }
        let mut live = BTreeMap::new();
        let mut used = BTreeSet::new();
        let mut writes = vec![];
        let mut cast = None;
        for e in s.events().iter().filter(|e| e.skill == CUT) {
            match &e.kind {
                EventKind::Begin { level, variant, .. } => {
                    assert_eq!((*level, *variant), (18, vp));
                    cast = Some(e.cast);
                }
                EventKind::Register { object, .. } => {
                    assert_eq!(Some(e.cast), cast);
                    assert!(live.insert(e.entity, (*object, e.time)).is_none());
                }
                EventKind::Write {
                    key,
                    damage_input,
                    net,
                    target,
                    ..
                } => {
                    let (object, born) = live[&e.entity];
                    assert_eq!(Some(e.cast), cast);
                    assert!(used.insert(e.entity), "a receiver wrote twice");
                    assert_eq!((target.as_str(), *net), ("1", 0));
                    assert!((0. ..=10.).contains(&(e.time - born)));
                    writes.push((e.time, object, key.as_str(), damage_input.unwrap().attack));
                }
                EventKind::Remove { object } => {
                    let (id, born) = live.remove(&e.entity).unwrap();
                    assert_eq!(*object, id);
                    if id == 26051 {
                        near(e.time, delayed + if vp == 2 { 0. } else { 500. });
                    } else {
                        assert!(used.contains(&e.entity));
                        assert!((5. ..=19.5).contains(&(e.time - born)));
                    }
                }
                _ => {}
            }
        }
        assert!(
            live.is_empty() && s.world().objects().is_empty() && s.world().effects().is_empty()
        );
        assert_eq!(r.objects[0].1, 26051);
        assert_eq!(r.contacts.len(), r.objects.len());
        near(r.contacts[0].0, dash + 6.);
        if vp == 2 {
            assert_eq!(r.objects.len(), 2);
            assert_eq!(writes, [(writes[0].0, 30582, "attack3", 1_982_902)]);
            near(writes[0].0, delayed);
        } else {
            assert_eq!(r.objects.len(), 7);
            assert_eq!(writes.len(), 7);
            near(writes[0].0, dash + 6.);
            assert_eq!(writes[0], (writes[0].0, 26051, "attack1", 436_160));
            for (i, &(time, object, key, attack)) in writes[1..].iter().enumerate() {
                assert_eq!(object, 30582);
                near(time, delayed + i as f64 * 100.);
                if i == 5 {
                    assert_eq!((key, attack), ("attack3", 1_189_701));
                } else {
                    assert_eq!((key, attack), ("attack2", 71_288));
                }
            }
        }
    }
}

#[test]
fn the_back_edge_only_reaches_the_fixed_bag_with_vp2_and_empty_never_pays() {
    for vp in 0..=2 {
        for empty in [true, false] {
            let dir = if empty { 1 } else { -1 };
            let mut sc = scene(vp, dir);
            if empty {
                sc.options["targets"] = json!([]);
            }
            let mut s = start(sc);
            s.play_to(2100.);
            let r = s.report();
            let hit = vp == 2 && !empty;
            assert_eq!(r.contacts.len(), if hit { 2 } else { 0 });
            assert_eq!(r.objects.len(), if hit { 2 } else { 1 });
            assert_eq!(r.hits.len(), usize::from(hit));
            if hit {
                assert_eq!(r.hits[0].2, "attack3");
                near(r.hits[0].0, 856.);
            }
            if !empty {
                assert_eq!(s.world().targets()[0].pose.x, 713.);
            }
            let stop = match (vp, empty) {
                (2, true) => 1204.,
                (2, false) => 202.,
                (_, true) => 983.,
                (_, false) => 243.,
            };
            assert_eq!(&r.actor[..3], &[stop, 255., 0.]);
            assert_eq!(r.effects.len(), 2);
            assert_eq!(r.removals.len(), r.objects.len());
            let removed = r.removals.iter().find(|x| x.1 == 26051).unwrap().0;
            near(removed, if vp == 2 { 856. } else { r.end[0].0 });
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn the_dash_starts_before_the_background_and_stops_at_the_recorded_edge() {
    for vp in 0..=2 {
        for dir in [-1, 1] {
            let mut s = start(scene(vp, dir));
            let stop = match (vp, dir) {
                (2, 1) => 1204.,
                (2, _) => 202.,
                (_, 1) => 983.,
                _ => 243.,
            };
            for i in 0..=8 {
                s.play_to(if vp == 1 { 136.5 } else { 331.5 } + 19.5 * i as f64);
                let t = s.world().active().unwrap();
                assert_eq!(t.index, 1);
                let u = (t.elapsed / 97.).min(1.);
                let pose = s.world().actor().pose;
                let expected = (613. + (stop - 613.) * u * (2. - u)).trunc();
                assert_eq!(
                    (pose.x, pose.y, pose.z),
                    (expected, 255., 0.),
                    "vp{vp} dir {dir} t={} stop={}",
                    t.elapsed,
                    t.frame_start(2)
                );
            }
            let effects = s.world().effects();
            assert_eq!(effects.len(), 2);
            for fx in effects {
                let p = fx.track.pose;
                assert_eq!((p.y, p.z, p.dir), (185., 0., dir));
                // On 4.875 ms substeps the last axis step before the
                // marker is at 19.5 ms, X=746 or 826 facing right.
                let x = if dir < 0 {
                    533.
                } else if vp == 2 {
                    776.
                } else {
                    696.
                };
                assert_eq!(p.x, x);
            }
            if dir == -1 {
                let bounds = attack_bounds(&s.world().objects()[0].track);
                assert_eq!(bounds.len(), 1);
                let right = if vp == 2 { 686.14 } else { 659. };
                assert!((bounds[0][3] - right).abs() < 0.01);
            }
        }
    }
}

#[test]
fn candidates_that_missed_died_or_arrived_too_late_do_not_receive_cuts() {
    for vp in [0, 1] {
        let mut sc = scene(vp, 1);
        sc.options["targets"] = json!([
            {"id":"hit","x":713,"mode":"lock"},
            {"id":"evade","x":724,"evasion":1.0},
            {"id":"dead","x":730,"hp":1},
            {"id":"late","x":1300,"mode":"lock"}
        ]);
        let mut enter = Input::new(if vp == 1 { 510. } else { 700. }, "target", true);
        enter.params = json!({"id":"late","x":713,"y":255});
        sc.inputs.push(enter);
        let mut s = start(sc);
        s.play_to(2100.);
        let r = s.report();
        assert_eq!(s.world().targets()[3].pose.x, 713.);
        assert_eq!(s.world().targets()[2].hp, 0);
        assert_eq!(r.hits.len(), 8);
        assert_eq!(r.hits.iter().filter(|x| x.1 == "hit").count(), 7);
        assert!(r.hits.iter().any(|x| x.1 == "dead" && x.2 == "attack1"));
        assert_eq!(r.objects.len(), 7);
        assert_eq!(r.hits.last().unwrap().2, "attack3");
    }
}

#[test]
fn only_a_landed_vp1_can_chain_and_released_cuts_keep_the_original_cast() {
    let follow = SkillKey::new(0, 1, 9);
    for (vp, dir, ms, allowed) in [
        (0, 1, 720., false),
        (1, 1, 240., false),
        (1, -1, 720., false),
        (1, 1, 720., true),
        (2, 1, 720., false),
    ] {
        let mut s = start(scene(vp, dir));
        s.play_to(ms);
        let cast = s.world().active().unwrap().origin.cast;
        assert_eq!(s.press_skill(follow, 0), allowed);
        s.input("A", false);
        s.play_to(2100.);
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| {
                if e.skill == CUT
                    && let EventKind::Write { key, .. } = &e.kind
                {
                    assert_eq!(e.cast, cast);
                    return Some(key.as_str());
                }
                None
            })
            .collect();
        assert_eq!(
            writes.len(),
            if dir == -1 {
                0
            } else if vp == 2 {
                1
            } else {
                7
            }
        );
        if allowed {
            assert_eq!(writes.last(), Some(&"attack3"));
            assert_eq!(s.report().begin[1].1, follow.id);
        }
    }
}

#[test]
fn interruption_reset_and_a_new_cast_cannot_reuse_a_contact() {
    for vp in 0..=2 {
        let mut s = start(scene(vp, 1));
        s.play_to(490.);
        assert!(s.input("interrupt", true));
        s.advance(1600.);
        assert_eq!(s.report().objects.len(), 1);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        s.reset();
        assert!(s.events().is_empty());
        assert!(s.press_skill(CUT, vp));
        s.input("A", false);
        s.advance(1600.);
        let r = s.report();
        assert_eq!(r.hits.len(), if vp == 2 { 1 } else { 7 });
        assert!(!s.press_skill(CUT, vp));
        s.refresh_cooldowns();
        // The first lunge has left the fixed bag behind.
        assert!(s.press_skill(CUT, vp));
        s.input("A", false);
        s.advance(2000.);
        let recast = s.report();
        assert_eq!(recast.hits, r.hits);
        assert_eq!(recast.objects.len(), r.objects.len() + 1);
        assert_eq!(recast.costs.len(), 2);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        s.reset();
        s.play_to(900.);
        s.reset();
        s.advance(1400.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(s.report().hits.is_empty());
    }
}

#[test]
fn a_recast_during_the_last_two_pulses_cannot_move_or_duplicate_them() {
    for vp in [0, 1] {
        let mut s = start(scene(vp, 1));
        s.play_to(if vp == 1 { 1000. } else { 1200. });
        assert!(s.world().active().is_none());
        let first = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(26051))
            .unwrap()
            .track
            .origin
            .cast;
        assert_eq!(s.report().hits.len(), 5);
        s.refresh_cooldowns();
        assert!(s.press_skill(CUT, vp));
        s.input("A", false);
        let second = s.world().active().unwrap().origin.cast;
        assert_ne!(first, second);
        s.advance(1700.);
        let r = s.report();
        assert_eq!(r.hits.len(), 7);
        assert_eq!(r.hits[6].2, "attack3");
        near(r.hits[6].0, if vp == 1 { 1163. } else { 1354. });
        for e in s.events() {
            if matches!(
                e.kind,
                EventKind::Write { .. } | EventKind::Register { object: 30582, .. }
            ) {
                assert_eq!(e.cast, first);
            }
        }
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn practice_bag_and_locked_receiver_use_the_same_keys_and_passive_inputs() {
    for vp in 0..=2 {
        let mut reference = vec![];
        for mode in ["lock", "bag", "off"] {
            let mut sc = if mode == "lock" {
                scene(vp, 1)
            } else {
                Scenario::new(CUT, vp).unwrap()
            };
            if mode == "off" {
                sc.options["passives"] = json!({"239":0});
            }
            let mut s = start(sc);
            assert_eq!(s.world().actor().pose.x, 613.);
            let bag = &s.world().targets()[0];
            assert_eq!((bag.pose.x, bag.pose.y), (713., 255.));
            assert_eq!(bag.pose.dir, if mode == "lock" { 1 } else { -1 });
            s.play_to(2100.);
            let attacks: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| {
                    if let EventKind::Write {
                        key, damage_input, ..
                    } = &e.kind
                    {
                        Some((key.clone(), damage_input.unwrap().attack))
                    } else {
                        None
                    }
                })
                .collect();
            if mode == "lock" {
                reference = attacks;
            } else if mode == "bag" {
                assert_eq!(attacks, reference);
                assert!(s.report().hits.iter().all(|x| x.3 > 0));
            } else {
                assert_eq!(attacks.len(), reference.len());
                for ((key, off), (name, on)) in attacks.iter().zip(&reference) {
                    assert_eq!(key, name);
                    // Undo the -100 offset before comparing the +500 modifier.
                    assert!((2 * (on + 100) - 3 * (off + 100)).abs() <= 3);
                }
            }
        }
    }
}

#[test]
fn practice_air_input_requires_vp2_and_lands_before_recovery() {
    // The real preset Z key was unbound. This uses explicit practice
    // shortcuts and does not establish native airborne activation.
    for vp in 0..=2 {
        let mut s = start(scene(vp, 1));
        s.input("jump", true);
        s.advance(350.);
        s.input("jump", false);
        assert!(s.world().actor().pose.z > 0.);
        assert_eq!(s.press_skill(CUT, vp), vp == 2);
        s.input("A", false);
        if vp == 2 {
            assert_eq!(s.world().active().unwrap().stage.motion, "421");
            s.advance(350.);
            assert_eq!(s.world().active().unwrap().stage.motion, "162");
            assert!(s.world().actor().pose.z > 0.);
            assert_eq!(bg_depths(&s), [-2, -3]);
            s.advance(200.);
            assert_eq!(s.world().active().unwrap().stage.motion, "422");
            assert_eq!(s.world().actor().pose.z, 0.);
        }
        s.advance(1800.);
        assert_eq!(s.world().actor().pose.z, 0.);
        assert_eq!(s.report().hits.len(), usize::from(vp == 2));
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
    }
    for (option, value, allowed) in [
        ("z", 175, true),
        ("z", 176, false),
        ("mp", 2603, false),
        ("cubes", 4, false),
    ] {
        let mut sc = scene(2, 1);
        sc.options[option] = value.into();
        let mut s = start(sc);
        assert_eq!(s.press_skill(CUT, 2), allowed);
        s.advance(2100.);
        assert_eq!(s.report().costs.len(), usize::from(allowed));
        assert_eq!(s.report().hits.len(), usize::from(allowed));
    }
}
