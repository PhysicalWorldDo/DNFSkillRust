//! 7142 right-facing preset, 82 then 262. Both clocks use the real queue gap.
//! Native S never consumed the input. The unprepared world, resource checks,
//! retained buffs and the empty room are practice controls. No explicit VP
//! succeeded in those recordings.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const SWORD: SkillKey = SkillKey::new(0, 2, 262);
const KALLA: SkillKey = SkillKey::new(0, 2, 82);
const WHIP: SkillKey = SkillKey::new(0, 2, 111);
const BAG_HP: i64 = 4_675_375_616;
const GAPS: [f64; 2] = [1584.554, 1560.265];
const TAIL: f64 = 11500.;

fn scene(key: SkillKey, variant: u32) -> Scenario {
    let mut sc = Scenario::new(key, variant).unwrap();
    sc.options["level"] = 37.into();
    sc.options["speed"] = json!(148.5);
    sc.options["targets"] = json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":BAG_HP}]);
    // Discard the catalog's X attacks. Only the two delivered skills are used.
    sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
    sc.until = TAIL;
    sc
}

fn pair(gap: f64) -> Scenario {
    let mut sc = scene(KALLA, 0);
    sc.inputs.extend([
        Input::new(gap, "linked", true),
        Input::new(gap + 39., "linked", false),
    ]);
    sc.until += gap;
    sc
}

fn session(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

#[test]
fn no_kalla_rejects_before_cost_cooldown_or_spawn() {
    for variant in 0..=2 {
        let mut sc = scene(SWORD, variant);
        sc.options["prepared"] = false.into();
        let mut s = session(sc);
        let before = s.report().actor;
        assert!(!s.world().has("kalla") && !s.world().has("keiga"));
        s.play_to(TAIL);
        let r = s.report();
        assert_eq!(r.refused, [(0., "需要冥炎之卡洛".to_owned())]);
        assert_eq!(r.actor, before);
        assert!(s.world().ready_at(262).is_none());
        assert!(r.begin.is_empty() && r.motions.is_empty() && r.costs.is_empty());
        assert!(r.objects.is_empty() && r.effects.is_empty() && r.missing.is_empty());
        assert!(r.contacts.is_empty() && r.hits.is_empty());
    }
}

#[test]
fn preset_kalla_can_start_the_sword_without_a_manual_summon() {
    let mut s = session(scene(SWORD, 2));
    assert_eq!(s.world().buffs()["kalla"].origin.cast, 0);
    s.play_to(500.);
    assert_eq!(s.report().begin, [(0., 262)]);
    assert_eq!(s.world().active().unwrap().stage.motion, "392");
    assert!(s.world().has("kallaGuard"));
    s.play_to(TAIL);
    let r = s.report();
    assert_eq!(r.costs.len(), 1);
    assert_eq!(r.end.len(), 1);
    assert_eq!(r.end[0].2, "complete");
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert_eq!(s.world().buffs()["kalla"].origin.cast, 0);
    assert!(!s.world().has("kallaGuard"));
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn linked_floor_and_kalla_settle_separately_on_the_locked_bag() {
    for gap in GAPS {
        let mut s = session(pair(gap));
        assert!(!s.world().has("kalla"));
        s.play_to(gap - 100.);
        let source = s.world().buffs()["kalla"].origin;
        assert_ne!(source.cast, 0);
        assert_eq!(source.request.key, KALLA);
        assert!(s.world().active().is_none() && s.report().hits.is_empty());
        s.play_to(gap + 100.);
        let sword = s.world().active().unwrap();
        assert_eq!((sword.request().key, sword.variant()), (SWORD, 2));
        assert_eq!(sword.stage.motion, "391");
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        s.play_to(gap + TAIL);
        let r = s.report();
        let step = s.world().base_step();
        assert_eq!(r.begin.len(), 2);
        let start = r.begin[1].0;
        assert_eq!(r.begin, [(0., 82), (start, 262)]);
        assert!((start - gap).abs() <= step);
        assert_eq!(r.costs.len(), 2);
        assert_eq!(r.end.len(), 2);
        assert!(r.end.iter().all(|e| e.2 == "complete"));
        assert!((r.end[1].0 - start - 739.).abs() <= step);
        assert!(r.refused.is_empty() && r.missing.is_empty());
        let mut floor = Vec::new();
        let mut flame = Vec::new();
        for e in s.events() {
            if let EventKind::Write {
                key,
                target,
                before,
                after,
                net,
                ..
            } = &e.kind
            {
                assert_eq!(
                    (target.as_str(), *before, *after, *net),
                    ("1", BAG_HP, BAG_HP, 0)
                );
                match (e.skill, key.as_str()) {
                    (SWORD, "kalla_floor") => floor.push(e.time),
                    (KALLA, "flame") => flame.push(e.time),
                    other => panic!("unexpected settlement {other:?}"),
                }
            }
        }
        assert_eq!((floor.len(), flame.len()), (7, 24), "gap {gap}");
        assert_eq!(r.contacts.len(), 31);
        for (i, at) in floor.iter().enumerate() {
            assert!((at - gap - 350. - 800. * i as f64).abs() <= 3. * step);
        }
        assert!(floor[0] < r.end[1].0 && r.end[1].0 < floor[1]);
        assert_eq!(s.world().buffs()["kalla"].origin.cast, source.cast);
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
        assert_eq!(s.world().effects().len(), 1);
        let layer = &s.world().effects()[0].track;
        assert_eq!(layer.origin.cast, source.cast);
        assert!(
            layer
                .motion
                .clock
                .path
                .ends_with("/kallanewbuffloopa_back_00.ani")
        );
        assert_eq!(r.effects.len(), r.releases.len() + 1);
    }
}

#[derive(Default)]
struct Layer {
    entity: u64,
    born: f64,
    limit: f64,
    due: f64,
    ticks: Vec<u64>,
    ended: Option<f64>,
}

// Register has no parent field. On these clocks at most one attached flame
// changes its next deadline per update. Match that change to a child ID and
// require the same ID to settle once. Never infer ownership from hit order.
fn check_layers(s: &mut Session, gap: f64) {
    let step = s.world().base_step();
    let mut layers: Vec<Layer> = Vec::new();
    let mut renewed = Vec::new();
    let mut floor = Vec::new();
    let mut writes = Vec::new();
    while s.world().time() < gap + TAIL {
        let cursor = s.events().len();
        s.play_to(s.world().time() + step);
        let mut children = Vec::new();
        for e in &s.events()[cursor..] {
            match &e.kind {
                EventKind::Register {
                    object: 109137648, ..
                } => {
                    assert_eq!(e.skill, KALLA);
                    layers.push(Layer {
                        entity: e.entity,
                        born: e.time,
                        ..Layer::default()
                    });
                }
                EventKind::Register { object: 30582, .. } if e.skill == KALLA => {
                    children.push(e.entity);
                }
                EventKind::Write { key, .. } if key == "kalla_floor" => floor.push(e.time),
                EventKind::Write { key, .. } if key == "flame" => writes.push((e.entity, e.time)),
                EventKind::Remove { object: 109137648 } => {
                    let l = layers.iter_mut().find(|l| l.entity == e.entity).unwrap();
                    assert!(l.ended.replace(e.time).is_none());
                }
                _ => {}
            }
        }
        for obj in s
            .world()
            .objects()
            .iter()
            .filter(|o| o.track.object == Some(109137648))
        {
            assert_eq!(obj.anchor, Some(0));
            let t = &obj.track;
            let i = layers
                .iter()
                .position(|l| l.entity == t.origin.entity)
                .unwrap();
            let layer = &mut layers[i];
            if layer.limit > 0. && t.limit > layer.limit {
                renewed.push((i, s.world().now()));
            }
            layer.limit = t.limit;
            let due = t.value("due");
            if layer.due > 0. && due != layer.due {
                assert_eq!(children.len(), 1, "ambiguous pulse at {}", s.world().now());
                layer.ticks.push(children.pop().unwrap());
            }
            layer.due = due;
        }
        assert!(
            children.is_empty(),
            "unattributed flame at {}",
            s.world().now()
        );
    }
    assert_eq!(layers.len(), 3);
    assert_eq!(floor.len(), 7);
    assert_eq!(
        renewed,
        [(0, floor[3]), (1, floor[4]), (2, floor[5]), (0, floor[6])]
    );
    assert_eq!(writes.len(), 24);
    for (index, layer) in layers.iter().enumerate() {
        assert_eq!(layer.born, floor[index]);
        let mut times = Vec::new();
        for child in &layer.ticks {
            let pos = writes.iter().position(|w| w.0 == *child).unwrap();
            times.push(writes.swap_remove(pos).1);
        }
        assert_eq!(times.len(), [10, 7, 7][index]);
        // A renewal deals one immediate hit, then starts a new one-second clock.
        let mut expected = Vec::new();
        let mut next = layer.born + 1000.;
        let mut last = layer.born;
        for &(_, at) in renewed.iter().filter(|r| r.0 == index) {
            while next < at {
                expected.push(next);
                next += 1000.;
            }
            last = at;
            next = at;
        }
        while next < last + 4500. {
            expected.push(next);
            next += 1000.;
        }
        assert_eq!(expected.len(), times.len());
        for (actual, due) in times.iter().zip(expected) {
            assert!(
                (actual - due).abs() <= 3. * step,
                "layer {index} at {actual} vs {due}"
            );
        }
        // Both captures released each layer about 500 ms after its last tick.
        let end = layer.ended.unwrap();
        assert!((end - last - 4500.).abs() <= 3. * step);
        assert!((end - times.last().unwrap() - 500.).abs() <= 3. * step);
    }
    assert!(writes.is_empty());
    assert!(layers[1].ended < layers[2].ended && layers[2].ended < layers[0].ended);
}

#[test]
fn full_floor_renews_the_oldest_attachment_without_replacing_its_identity() {
    for gap in GAPS {
        let mut s = session(pair(gap));
        check_layers(&mut s, gap);
    }
}

#[test]
fn empty_floor_cannot_create_a_target_flame() {
    let mut sc = pair(GAPS[0]);
    sc.options["targets"] = json!([]);
    let mut s = session(sc);
    s.play_to(GAPS[0] + TAIL);
    let r = s.report();
    assert_eq!(r.begin.len(), 2);
    assert_eq!(r.begin[1].1, 262);
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert!(r.objects.is_empty() && r.contacts.is_empty() && r.hits.is_empty());
    assert!(s.world().active().is_none() && s.world().has("kalla"));
}

#[test]
fn manual_kalla_then_whip_keeps_its_five_rounds_per_layer() {
    let mut s = session(scene(KALLA, 0));
    s.play_to(1565.794);
    assert!(s.press_skill(WHIP, 0));
    assert!(s.input("A", false));
    s.advance(7000.);
    let r = s.report();
    assert_eq!(r.begin[1].1, 111);
    assert_eq!(r.objects.iter().filter(|o| o.1 == 109137648).count(), 3);
    assert_eq!(r.hits.iter().filter(|h| h.2 == "flame").count(), 15);
    assert_eq!(r.hits.len(), 17);
    assert!(s.world().objects().is_empty());
}

// In each preset capture the three distinct starts give an unambiguous
// pairing. Each object keeps one back draw through all its renewals. Its
// 12 frames advance at 80 ms and the terminal order is 2, 3, 1.
const BACK: &str = "/kallanewdebuffback_00.ani";

#[test]
fn sword_backs_loop_in_phase_on_the_same_entities_until_each_layer_ends() {
    for gap in GAPS {
        let mut s = session(pair(gap));
        let mut parents = Vec::new();
        let mut backs = Vec::new();
        let mut removed = Vec::new();
        let mut released = Vec::new();
        let mut wraps = [0; 3];
        let mut previous = [0; 3];
        let step = s.world().base_step();
        while s.world().time() < gap + TAIL {
            let cursor = s.events().len();
            s.play_to(s.world().time() + step);
            for e in &s.events()[cursor..] {
                match &e.kind {
                    EventKind::Register {
                        object: 109137648, ..
                    } => {
                        parents.push((e.entity, e.time));
                    }
                    EventKind::FxCreate { path } if path.ends_with(BACK) => {
                        assert_eq!(e.skill, KALLA);
                        backs.push((e.entity, e.time));
                    }
                    EventKind::Remove { object: 109137648 } => removed.push((e.entity, e.time)),
                    EventKind::FxRelease { path } if path.ends_with(BACK) => {
                        released.push((e.entity, e.time));
                    }
                    _ => {}
                }
            }
            let w = s.world();
            // An object is registered before it receives its first update.
            let live: Vec<_> = w
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(109137648) && o.track.frame >= 0)
                .collect();
            let draws: Vec<_> = w
                .effects()
                .iter()
                .filter(|d| d.track.motion.clock.path.ends_with(BACK))
                .collect();
            assert_eq!(draws.len(), live.len(), "back count at {}", w.now());
            for o in live {
                let i = parents
                    .iter()
                    .position(|p| p.0 == o.track.origin.entity)
                    .unwrap();
                let (id, start) = backs[i];
                assert!((0.0..=step).contains(&(start - parents[i].1)));
                let draw = draws
                    .iter()
                    .find(|d| d.track.origin.entity == id)
                    .unwrap_or_else(|| panic!("layer {i} lost its original back at {}", w.now()));
                let t = &draw.track;
                assert_eq!((t.origin.cast, t.pose), (o.track.origin.cast, o.track.pose));
                assert_eq!((draw.depth, t.rate, t.start), (-1, 1., start));
                assert!(t.motion.clock.looped);
                assert_eq!(t.motion.clock.duration_ms, 960.);
                let frame = (((w.now() - start) % 960.) / 80.) as i32;
                assert_eq!(t.frame, frame, "layer {i} phase at {}", w.now());
                if t.frame < previous[i] {
                    assert_eq!((previous[i], t.frame), (11, 0));
                    wraps[i] += 1;
                }
                previous[i] = t.frame;
            }
        }
        assert_eq!((parents.len(), backs.len()), (3, 3));
        assert_eq!(wraps, [9, 7, 7]);
        assert_eq!((removed.len(), released.len()), (3, 3));
        for (j, i) in [1, 2, 0].into_iter().enumerate() {
            assert_eq!(removed[j].0, parents[i].0);
            assert_eq!(released[j].0, backs[i].0);
            assert!((released[j].1 - removed[j].1).abs() <= step);
        }
        assert!(s.world().objects().is_empty());
        assert!(s.report().missing.is_empty());
    }
}

// Adjacent practice control. Preserve the existing finite draw schedule of
// the whip. The sword preset's native lifetime does not establish one for 111.
#[test]
fn whip_still_schedules_finite_kalla_backs() {
    let mut s = session(scene(KALLA, 0));
    s.play_to(1565.794);
    assert!(s.press_skill(WHIP, 0));
    assert!(s.input("A", false));
    s.advance(7000.);
    let r = s.report();
    let starts = r.effects.iter().filter(|e| e.1.ends_with(BACK)).count();
    let ends = r.releases.iter().filter(|e| e.1.ends_with(BACK)).count();
    assert_eq!((starts, ends), (3 * 6, 3 * 6));
    assert!(
        s.world()
            .effects()
            .iter()
            .all(|d| !d.track.motion.clock.path.ends_with(BACK))
    );
}
