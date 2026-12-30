//! Separate actor callbacks, registered attack objects and HP settlements.
//! These structural checks do not infer a damage timestamp from a HUD glyph.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::REGISTRY;
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

struct Source {
    id: u32,
    key: &'static str,
    atk: &'static str,
    life_ms: f64,
    count: usize,
    interval: f64,
}

fn source(id: u32) -> Source {
    // Object list -> [attack info damage] -> ACT -> attack ANI and lifetime.
    // Repetition is defined by the owner's SKL [multi hit] entries.
    let (key, atk, life_ms, count, interval) = match id {
        109137636 => ("attack3", "fatalimpactvp2.atk", 1110., 1, 0.),
        109137637 => ("attack3", "fatalimpactvp2_agg.atk", 1080., 1, 0.),
        109139853 => ("attack1", "arderevehemensmultihit.atk", 1865., 20, 90.),
        109139854 => (
            "AggressiveAttack2",
            "arderevehemensaggressivemultihit.atk",
            1685.,
            10,
            170.,
        ),
        // ACT replaces the source's initial blank 80ms with o:startTime.
        109128449 => ("attack", "acceldrive.atk", 1800., 3, 100.),
        109137540 => ("attack1", "pugnusvoluntatis_1.atk", 410., 5, 100.),
        109137634 => ("attack2", "pugnusvoluntatis_2.atk", 1000., 1, 0.),
        109137635 => ("attack3", "pugnusvoluntatis_3.atk", 350., 5, 80.),
        _ => panic!("unexpected attack object {id}"),
    };
    Source {
        id,
        key,
        atk,
        life_ms,
        count,
        interval,
    }
}

fn preset(id: u32) -> Scenario {
    Scenario::new(SkillKey::new(14, 5, id), if id == 312 { 2 } else { 0 }).unwrap()
}

fn start(scene: Scenario) -> Session {
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn close(object: u32, actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 10.,
        "object {object} at {actual} ms, expected {expected} ms"
    );
}

#[test]
fn layer_operation_is_taken_from_each_ani_header() {
    // In B01 and C08 the mirrored end wind uses scale then rotation.
    // Adjacent layers may share an IMG but have a different operation.
    for (clip, operation) in [
        ("atacceldrive/atacceldrive_14", false),
        ("atacceldrive/atacceldrive_15", true),
        (
            "atpugnusvoluntatis/attackb/atpugnusvoluntatisattackbnew_05",
            false,
        ),
        (
            "atpugnusvoluntatis/attackb/atpugnusvoluntatisattackbnew_67",
            true,
        ),
    ] {
        let path = format!("character/priest/effect/animation/{clip}.ani");
        let motion = MEDIA.scripts.motion(&path).unwrap();
        let flags = motion.frames[0]
            .events
            .iter()
            .filter(|event| event.tag == "operation")
            .map(|event| event.args[0].as_f64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(flags, if operation { vec![1.] } else { vec![] }, "{clip}");
    }
}

#[test]
fn pugnus_fades_only_the_room_before_hiding_the_map() {
    // C08, C16, B01 and MISS51 all darken an uncovered background patch
    // (1960..2100, 671..1030) to <= 3% before the 90 ms hideMapObject cue.
    let mut s = start(preset(316));
    for (ms, alpha) in [(24., 102), (48., 204), (60., 255), (84., 255)] {
        s.play_to(ms);
        let w = s.world();
        assert!(w.screen_flashes(true).next().is_none());
        let room: Vec<_> = w.screen_flashes(false).collect();
        assert_eq!(
            room,
            vec![([0, 0, 0, alpha], dnf_script::BlendMode::Normal)],
            "{ms}"
        );
    }
    // Release may add a separate dimming layer during the 1150 ms hold.
    for (ms, held) in [(1200., true), (1216., false)] {
        s.play_to(ms);
        assert_eq!(
            s.world()
                .screen_flashes(false)
                .any(|f| f == ([0, 0, 0, 255], dnf_script::BlendMode::Normal)),
            held
        );
    }
    s.reset();
    assert!(s.world().screen_flashes(false).next().is_none());
}

#[test]
fn every_settlement_is_owned_by_the_exact_attack_object_and_target() {
    for (id, released, ids) in [
        (312, false, vec![109137636]),
        (312, true, vec![109137637]),
        (315, false, vec![109128449]),
        (316, false, vec![109137540, 109137634, 109137635]),
    ] {
        let mut scene = preset(id);
        scene.inputs.clear();
        scene.options["targets"] = json!([
            {"id":"a","dx":100,"mode":"lock"},
            {"id":"b","dx":100,"mode":"lock"},
            {"id":"immune","dx":100,"mode":"immune"}
        ]);
        let mut s = start(scene);
        if released {
            assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
            s.input("A", false);
            s.advance(4100.);
            assert!(s.world().flag("infighterAggressive"));
            s.drain_events();
        }
        let key = s.scene().key;
        assert!(s.press_skill(key, s.scene().variant()));
        s.input("A", false);
        s.advance(280.);
        // Changing the bar selection must not change deferred ownership.
        assert!(s.select(SkillKey::new(14, 5, 304), 1));
        s.advance(9000.);
        assert!(s.world().objects().is_empty());
        assert!(s.report().missing.is_empty(), "{:?}", s.report().missing);
        assert_eq!(
            s.report().objects.iter().map(|r| r.1).collect::<Vec<_>>(),
            ids
        );
        let mut count = 0;
        let mut entities = Vec::new();
        for object in ids {
            let src = source(object);
            let birth = s
                .events()
                .iter()
                .find(|e| matches!(e.kind,EventKind::Register{object,..} if object==src.id))
                .unwrap();
            assert_eq!(birth.skill, key);
            assert_ne!(birth.entity, 0);
            assert!(!entities.contains(&birth.entity));
            entities.push(birth.entity);
            let own: Vec<_> = s
                .events()
                .iter()
                .filter(|e| e.entity == birth.entity)
                .collect();
            assert!(own.iter().all(|e| e.cast == birth.cast && e.skill == key));
            let death = own
                .iter()
                .find(|e| matches!(e.kind,EventKind::Remove{object} if object==src.id))
                .unwrap();
            close(object, death.time - birth.time, src.life_ms);
            let path = format!("passiveobject/character/priest/attackinfo/{}", src.atk);
            assert!(own.iter().any(|e|matches!(&e.kind,EventKind::Install{path:actual,key,..} if *actual==path && key==src.key)));
            for target in ["a", "b"] {
                let contacts: Vec<_> = own
                    .iter()
                    .filter_map(|e| match &e.kind {
                        EventKind::Accept { target: t } if t == target => Some(e.time),
                        _ => None,
                    })
                    .collect();
                let writes: Vec<_> = own
                    .iter()
                    .filter_map(|e| match &e.kind {
                        EventKind::Write {
                            target: t,
                            key,
                            before,
                            after,
                            net,
                            amount,
                            damage_input,
                            ..
                        } if t == target => {
                            assert_eq!(key, src.key);
                            assert_eq!((*before, *net), (*after, 0));
                            assert!(*amount > 0 && damage_input.is_some());
                            Some(e.time)
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(contacts.len(), src.count);
                assert_eq!(writes, contacts);
                count += writes.len();
                close(object, writes[0] - birth.time, 0.);
                for (n, time) in writes.iter().enumerate() {
                    assert!(*time >= birth.time && *time < death.time);
                    close(object, *time - writes[0], n as f64 * src.interval);
                }
            }
        }
        let all = s
            .events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Accept { .. } | EventKind::Write { .. }))
            .count();
        assert_eq!(
            all,
            2 * count,
            "actor or immune target unexpectedly hit by {id}"
        );
    }
}

#[test]
fn ardere_actor_and_object_use_one_shared_hit_stop_per_impact() {
    // ICE222x05: the ordinary punch series first appears white at 410.74
    // and last at 2264.9. This is a span, not the HP settlement clock.
    // REDBAG224x02 gives the released actor's five separate receipts.
    for released in [false, true] {
        let (id, spawn_ms, actor_hits, end_ms): (_, _, &[(&str, f64)], _) = if released {
            (
                109139854,
                700.,
                &[
                    ("AggressiveAttack1", 429.56),
                    ("AggressiveAttack3", 2467.28),
                    ("AggressiveAttack4", 2984.92),
                    ("AggressiveAttack5", 3602.67),
                    ("AggressiveAttack6", 3971.01),
                ],
                4494.58,
            )
        } else {
            (
                109139853,
                390.,
                &[
                    ("attack2", 2408.869),
                    ("attack3", 2781.334),
                    ("attack4", 3151.33),
                    ("attack5", 3822.092),
                ],
                4568.703,
            )
        };
        let src = source(id);
        for n in 0..=2 {
            let mut scene = preset(313);
            scene.inputs.clear();
            scene.options["stepMs"] = 4.into();
            let mut targets = vec![json!({"id":"immune","dx":100,"mode":"immune"})];
            for who in 0..n {
                targets.push(json!({"id":who.to_string(),"dx":100+who*35,"mode":"lock"}));
            }
            scene.options["targets"] = targets.into();
            let mut s = start(scene);
            if released {
                assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
                s.input("A", false);
                s.advance(4100.);
                assert!(s.world().flag("infighterAggressive"));
                s.drain_events();
            }
            let key = s.scene().key;
            assert!(s.press_skill(key, 0));
            s.input("A", false);
            s.advance(5600.);
            let events = s.events();
            let start_ms = events
                .iter()
                .find(|e| matches!(e.kind, EventKind::Begin { .. }))
                .unwrap()
                .time;
            let done_ms = events
                .iter()
                .find(|e| matches!(e.kind, EventKind::End { .. }))
                .unwrap()
                .time;
            let birth = events
                .iter()
                .find(|e| matches!(e.kind,EventKind::Register{object,..} if object==id))
                .unwrap();
            let death = events
                .iter()
                .find(|e| {
                    e.entity == birth.entity
                        && matches!(e.kind,EventKind::Remove{object} if object==id)
                })
                .unwrap();
            assert_ne!(birth.entity, 0);
            // [no blood] 5 occupies two 4ms steps. [stuntime apply to
            // parent] also holds the owner, once even for two targets.
            let stop = if n > 0 { 8. } else { 0. };
            close(
                id,
                birth.time - start_ms,
                spawn_ms + if released { stop } else { 0. },
            );
            close(
                id,
                death.time - birth.time,
                src.life_ms + stop * src.count as f64,
            );
            if n > 0 {
                close(id, done_ms - start_ms, end_ms);
                if released {
                    close(id, done_ms - start_ms, 4500.5265); // REDICE235x01
                }
            } else if !released {
                close(id, done_ms - start_ms, 4316.024); // AIR221x02, clear of scenery
            }
            let mut objects = [0; 2];
            let mut actors = [0; 2];
            for e in events {
                let EventKind::Write {
                    target,
                    key: part,
                    damage_input,
                    net,
                    amount,
                    ..
                } = &e.kind
                else {
                    continue;
                };
                assert_ne!(target, "immune");
                let i: usize = target.parse().unwrap();
                assert!(i < n);
                assert_eq!((e.cast, e.skill), (birth.cast, key));
                assert!(damage_input.is_some() && *amount > 0);
                assert_eq!(*net, 0);
                if e.entity == birth.entity {
                    assert!((birth.time..death.time).contains(&e.time));
                    assert_eq!(part, src.key);
                    close(
                        id,
                        e.time - birth.time,
                        objects[i] as f64 * (src.interval + stop),
                    );
                    objects[i] += 1;
                } else {
                    assert_eq!(e.entity, 0);
                    let (key, ms) = actor_hits[actors[i]];
                    assert_eq!(part, key);
                    close(id, e.time - start_ms, ms);
                    if released {
                        // Independent REDICE235x01, one label per
                        // strike even though each receipt counted three.
                        let ice = [430.8434, 2473.4008, 2980.6078, 3600.1509, 3973.1602];
                        close(id, e.time - start_ms, ice[actors[i]]);
                    }
                    actors[i] += 1;
                }
            }
            assert_eq!(objects[..n], vec![src.count; n]);
            assert_eq!(actors[..n], vec![actor_hits.len(); n]);
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn objects_cannot_exchange_attack_names_or_request_their_damage_as_the_actor() {
    let ids = [
        109137636, 109137637, 109128449, 109137540, 109137634, 109137635, 109139853, 109139854,
    ];
    for skill in [312, 313, 315, 316] {
        let s = start(preset(skill));
        let w = s.world();
        let r = w.selection();
        for name in [
            "attack",
            "attack1",
            "attack2",
            "attack3",
            "AggressiveAttack2",
        ] {
            for id in ids.into_iter().map(Some).chain([None, Some(109128437)]) {
                let expected = match (skill, id) {
                    (312, Some(109137636 | 109137637)) => name == "attack3",
                    (313, Some(id @ (109139853 | 109139854))) => source(id).key == name,
                    (313, None) => matches!(name, "attack2" | "attack3"),
                    (315, Some(109128449)) => name == "attack",
                    (316, Some(id @ (109137540 | 109137634 | 109137635))) => source(id).key == name,
                    _ => false,
                };
                assert_eq!(
                    REGISTRY.damage_input_from(w, r, name, 0., id).is_some(),
                    expected,
                    "{skill} {name} {id:?}"
                );
            }
        }
    }
}

#[test]
fn depleted_target_does_not_consume_the_remaining_hits_of_a_live_target() {
    for (id, total) in [(312, 1), (313, 24), (315, 3), (316, 11)] {
        let mut scene = preset(id);
        scene.options["targets"] = json!([
            {"id":"one","dx":100,"hp":1},
            {"id":"remaining","dx":100,"mode":"lock"}
        ]);
        let mut s = start(scene);
        s.play_to(9300.);
        let events = s.events();
        let writes = |who: &str| {
            events
                .iter()
                .filter(|e| matches!(&e.kind,EventKind::Write{target,..} if target==who))
                .count()
        };
        assert_eq!((writes("one"), writes("remaining")), (1, total));
        let targets = s.world().targets();
        assert_eq!((targets[0].hp, targets[0].state), (0, "dead"));
        assert_eq!(targets[1].hp, targets[1].start_hp);
    }
}

#[test]
fn fatal_impact_vp2_loses_contact_when_the_last_authored_attack_frame_expires() {
    use dnf_runtime::Input;
    // Both passive animations show a long trail. Only frames 0 through 4
    // carry an ATK. The two motions have different source frame lengths.
    for (released, id, spawn, window) in [
        (false, 109137636, 375., 270.),
        (true, 109137637, 391.2804, 300.),
    ] {
        let mut scene = preset(312);
        scene.options["targets"] = json!([
            {"id":"last","dx":610,"mode":"lock"},
            {"id":"late","dx":610,"mode":"lock"},
            {"id":"trail","dx":610,"mode":"lock"}
        ]);
        let cast = if released { 4100. } else { 0. };
        let cutoff = cast + spawn + window;
        if released {
            scene.inputs = vec![
                Input::new(0., "lead", true),
                Input::new(39., "lead", false),
                Input::new(cast, "follow", true),
                Input::new(cast + 39., "follow", false),
            ];
        }
        for (id, delta) in [("last", -16.), ("late", 16.), ("trail", 350.)] {
            let mut row = Input::new(cutoff + delta, "target", true);
            row.params = json!({"id":id,"x":713,"y":255});
            scene.inputs.push(row);
        }
        let mut s = start(scene);
        s.play_to(cutoff - 20.);
        let wave = &s.world().objects()[0].track;
        assert_eq!(wave.object, Some(id));
        close(id, wave.start - cast, spawn);
        let entity = wave.origin.entity;
        assert_eq!(wave.frame, 4);
        assert!(!dnf_sim::world::attack_bounds(wave).is_empty());
        s.play_to(cutoff + 24.);
        let wave = &s.world().objects()[0].track;
        assert_eq!(wave.frame, 5);
        assert!(dnf_sim::world::attack_bounds(wave).is_empty());
        s.play_to(cutoff + 450.);
        assert_eq!(s.world().objects()[0].track.origin.entity, entity);
        assert!(s.world().targets().iter().all(|t| t.pose.x == 713.));
        s.play_to(cast + 2000.);
        assert!(s.world().objects().is_empty());
        let contacts: Vec<_> = s
            .events()
            .iter()
            .filter(|e| e.entity == entity)
            .filter_map(|e| match &e.kind {
                EventKind::Accept { target, .. } => Some((target.as_str(), "touch")),
                EventKind::Write { target, .. } => Some((target.as_str(), "write")),
                _ => None,
            })
            .collect();
        assert_eq!(contacts, [("last", "touch"), ("last", "write")]);
    }
}

#[test]
fn pugnus_voluntatis_uses_the_ani_attack_offsets_for_all_three_objects() {
    // attack1 shares frame 6 with createStartEffect and the first voice.
    // attack2 is frame 0 of Attack A. attack3 and FINISH are frame 12 of B.
    for hit in [true, false] {
        let mut scene = preset(316);
        if !hit {
            scene.options["targets"] = json!([]);
        }
        let mut s = start(scene);
        s.play_to(8000.);
        let events = s.events();
        let begin = events
            .iter()
            .find(|e| matches!(e.kind, EventKind::Begin { .. }))
            .unwrap();
        for (id, frame, ms, voice) in [
            (
                109137540,
                6,
                540.,
                "RG_INFIGHTER_F_VO_TENSION_PUGNUS_VOLUNTATIS_01",
            ),
            (109137634, 0, 4380., ""),
            (109137635, 12, 6120., "INFIGHTER_F_PUGNUS_VOLUNTATIS_FINISH"),
        ] {
            let registered: Vec<_> = events
                .iter()
                .filter(|e| matches!(e.kind,EventKind::Register{object,..} if object==id))
                .collect();
            assert_eq!(registered.len(), 1);
            let birth = registered[0];
            close(id, birth.time - begin.time, ms);
            assert_eq!(birth.parent, begin.entity);
            assert!(events.iter().any(|e| e.entity == begin.entity
                && (e.time - birth.time).abs() <= 10.
                && matches!(e.kind,EventKind::Frame{frame:f} if f==frame)));
            if !voice.is_empty() {
                let cue = events
                    .iter()
                    .find(|e| matches!(&e.kind,EventKind::Voice{key,..} if key==voice))
                    .unwrap();
                close(id, cue.time, birth.time);
            }
            let src = source(id);
            let writes: Vec<_> = events
                .iter()
                .filter(|e| e.entity == birth.entity && matches!(e.kind, EventKind::Write { .. }))
                .collect();
            assert_eq!(writes.len(), if hit { src.count } else { 0 });
            for (i, w) in writes.iter().enumerate() {
                close(id, w.time - begin.time, ms + i as f64 * src.interval);
            }
        }
        let mut start_fx = 0;
        for e in events.iter().filter(|e|matches!(&e.kind,EventKind::FxCreate{path} if path.contains("/atpugnusvoluntatis/start/"))){
            close(109137540,e.time-begin.time,540.);
            start_fx+=1;
        }
        assert_eq!(start_fx, 4);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn accel_drive_applies_the_object_clock_to_effects_and_closes_before_the_trail() {
    use dnf_runtime::Input;
    const ID: u32 = 109128449;
    // Frame 19 is 1600 ms into the 2450 ms source ANI. K39's clock
    // starts at the queued key instead of state_enter.
    const START: f64 = 1600. * 2032. / 2450.;
    // ANI "create finish attack" = (70,0,70). On the same WGC frame
    // the floor pivot in C01 and K39 is (482,364), the front (482,308)
    // and the actor (426,364), sampled at 0.8 px per world unit.
    for dir in [1, -1] {
        let mut scene = preset(315);
        scene.options["dir"] = dir.into();
        scene.options["targets"] = json!([
            {"id":"first","dx":100,"mode":"lock"},
            {"id":"edge","dx":-350,"mode":"lock"},
            {"id":"trail","dx":-350,"mode":"lock"}
        ]);
        // Frame 14 is the last attack frame. It ends 684 ms after spawn
        // once the shared 80 ms hold has been replaced by ACT.
        for (who, offset) in [("edge", 664.), ("trail", 704.)] {
            let mut row = Input::new(START + offset, "target", true);
            row.params = json!({"id":who,"x":613+100*dir,"y":255});
            scene.inputs.push(row);
        }
        let mut s = start(scene);
        s.play_to(1400.);
        let w = s.world();
        let o = &w.objects()[0].track;
        assert_eq!(o.object, Some(ID));
        let origin = o.origin;
        let x = 613. + f64::from(dir) * 70.;
        assert_eq!((o.pose.x, o.pose.y, o.pose.z), (x, 255., 70.));
        let t0 = o.start;
        close(ID, t0, START);
        let mut fx = vec![];
        for (suffix, t, z, depth) in [
            ("bgglow_01.ani", 0., 70., -1),
            ("back_03.ani", 60., 70., -1),
            ("floor_00.ani", 60., 0., -2),
        ] {
            let draws: Vec<_> = w
                .effects()
                .iter()
                .filter(|d| d.track.motion.clock.path.ends_with(suffix))
                .collect();
            assert_eq!(draws.len(), 1, "{suffix}");
            let d = draws[0];
            assert_eq!(d.depth, depth);
            assert_eq!(d.track.origin.cast, origin.cast);
            assert_eq!(
                (d.track.pose.x, d.track.pose.y, d.track.pose.z),
                (x, 255., z)
            );
            close(ID, d.track.start - t0, t);
            fx.push(d.track.origin.entity);
        }
        s.play_to(t0 + 660.);
        assert_eq!(s.world().objects()[0].track.frame, 14);
        s.play_to(t0 + 720.);
        let t = &s.world().objects()[0].track;
        assert_eq!(t.frame, 15);
        assert!(dnf_sim::world::attack_bounds(t).is_empty());
        s.play_to(3300.);
        let mut writes = vec![];
        let mut finish = vec![];
        for e in s.events().iter().filter(|e| e.entity == origin.entity) {
            match &e.kind {
                EventKind::Write { target, .. } => writes.push(target.as_str()),
                EventKind::Voice { key, .. } if key == "INFIGHTER_F_ACCEL_DRIVE_FINISH" => {
                    finish.push(e.time)
                }
                _ => {}
            }
        }
        assert_eq!(writes, ["first", "first", "first", "edge"]);
        assert_eq!(finish.len(), 1);
        close(ID, finish[0], t0);
        assert!(s.world().objects().is_empty());
        assert!(
            s.world()
                .effects()
                .iter()
                .all(|d| !fx.contains(&d.track.origin.entity))
        );
    }
}
