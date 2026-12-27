//! 7142, skill 75 at level 42. The bag stays at x=713 when the actor turns.
//! Only the single casts have native pairs. The linked demo and lab controls
//! at the end guard existing Rust behavior separately.
use dnf_core::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::{EventKind, Track};
use serde_json::json;
use std::{collections::BTreeSet, sync::Arc};

const RASA: SkillKey = SkillKey::new(0, 2, 75);
const CASES: [(i32, bool); 3] = [(1, false), (-1, false), (1, true)];
const CIRCLE: &str = "newsummoncirclerasaloop_00.ani";
const BODY: &str = "newsummonghostrasabodyloop_00.ani";
const MINI: &str = "newsummonghostminirasabodyloop_00.ani";
const MINI_END: &str = "newsummonghostminirasabodyend_00.ani";

fn single(media: &Arc<Media>, variant: u32, dir: i32, empty: bool) -> Session {
    let mut sc = Scenario::new(RASA, variant).unwrap();
    sc.inputs.retain(|row| row.key == "A");
    sc.options["dir"] = dir.into();
    sc.options["intension"] = 2.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    Session::new(media.clone(), sc).unwrap()
}

fn layer<'a>(s: &'a Session, clip: &str) -> &'a Track {
    let mut matches = s
        .world()
        .effects()
        .iter()
        .map(|fx| &fx.track)
        .filter(|t| t.request().key == RASA && t.motion.clock.path.ends_with(clip));
    let t = matches
        .next()
        .unwrap_or_else(|| panic!("missing {clip} at {} ms", s.world().now()));
    assert!(matches.next().is_none(), "duplicate {clip}");
    t
}

fn visible_units(s: &Session, object: u32) -> Vec<&Track> {
    s.world()
        .objects()
        .iter()
        .filter(|o| o.ready <= s.world().now() && !o.hidden && !o.track.hidden)
        .map(|o| &o.track)
        .filter(|t| t.request().key == RASA && t.object == Some(object))
        .collect()
}

#[test]
fn single_cast_writes_come_only_from_one_shot_field_objects() {
    let media = crate::media();
    for variant in 0..=2 {
        for (dir, empty) in CASES {
            let mut s = single(&media, variant, dir, empty);
            s.play_to(7000.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 75)]);
            assert_eq!(r.costs, [(0., 830, 1, Some(17000.))]);
            assert_eq!(r.end[0].2, "complete");
            assert!((725.0..750.).contains(&r.end[0].0));
            assert!(r.motions[0].1.ends_with("epidemicrasacast_body.ani"));
            assert!((r.motions[0].2 - 0.888).abs() < 0.001);
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert!(r.objects.iter().all(|o| o.1 != 109128986));

            let count = if empty || variant == 2 { 0 } else { 10 };
            let mut sources = BTreeSet::new();
            for e in s.events() {
                match &e.kind {
                    EventKind::Register { object: 30582, .. } => {
                        assert_eq!(e.skill, RASA);
                        assert!(sources.insert((e.cast, e.entity)));
                    }
                    EventKind::Write {
                        target, key, net, ..
                    } => {
                        assert_eq!(e.skill, RASA);
                        assert!(sources.remove(&(e.cast, e.entity)));
                        assert_eq!((target.as_str(), key.as_str(), *net), ("1", "attack", 0));
                    }
                    _ => {}
                }
            }
            assert!(sources.is_empty());
            assert_eq!((r.contacts.len(), r.hits.len()), (count, count));
            for (i, hit) in r.hits.iter().enumerate() {
                // Native first writes span 847.5–856.8 ms, then about 500 ms apart.
                let due = 852. + 500. * i as f64;
                assert!((hit.0 - due).abs() <= 30., "pulse {i} at {}", hit.0);
            }
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
            assert_eq!(r.effects.len(), r.releases.len());
        }
    }
}

#[test]
fn circle_and_body_loop_and_exit_at_the_field_center_even_in_an_empty_room() {
    let media = crate::media();
    for variant in [0, 1] {
        for (dir, empty) in CASES {
            let mut s = single(&media, variant, dir, empty);
            let center = (613. + 122. * f64::from(dir), 255., dir);
            let scale = if variant == 1 { 1.4 } else { 1. };
            s.play_to(500.);
            let start = layer(&s, "newsummoncirclerasastart_00.ani");
            let cast = start.origin.cast;
            assert_eq!((start.pose.x, start.pose.y, start.pose.dir), center);
            assert_eq!(start.scale, scale);
            s.play_to(815.);
            let body_start = layer(&s, "newsummonghostrasabodystart_00.ani").start;
            for at in [1200., 3700., 5250., 5500., 5970.] {
                s.play_to(at);
                assert!(s.world().active().is_none());
                let circle = layer(&s, CIRCLE);
                let body = if at < 5340. {
                    layer(&s, BODY)
                } else {
                    layer(&s, "newsummonghostrasabodyend_00.ani")
                };
                assert_eq!((circle.scale, body.scale), (scale, 1.));
                for t in [circle, body] {
                    assert_eq!(t.origin.cast, cast);
                    assert_eq!((t.pose.x, t.pose.y, t.pose.dir), center);
                }
            }
            s.play_to(6100.);
            assert!(
                (body_start - 710.).abs() <= 25.,
                "body began at {body_start}"
            );
            for fx in s.world().effects() {
                assert!(!empty && fx.track.motion.clock.path.ends_with(MINI_END));
            }
        }
    }
}

#[test]
fn attached_mini_faces_with_the_cast_and_finishes_after_the_main_body() {
    let media = crate::media();
    for variant in [0, 1] {
        for (dir, empty) in CASES {
            let mut s = single(&media, variant, dir, empty);
            if empty {
                s.play_to(7000.);
                assert!(
                    s.report()
                        .effects
                        .iter()
                        .all(|e| !e.1.contains("ghostminirasa"))
                );
                continue;
            }
            let anchor = (713. - 30. * f64::from(dir), 256., 70., dir);
            let mut loop_id = None;
            for (at, clip) in [
                (450., "newsummonghostminirasabodystart_00.ani"),
                (950., MINI),
                (5800., MINI),
                (5920., MINI_END),
                (6460., MINI_END),
            ] {
                s.play_to(at);
                let t = layer(&s, clip);
                let p = t.pose;
                assert_eq!((p.x, p.y, p.z, p.dir), anchor);
                if clip == MINI {
                    loop_id = Some(t.origin.entity);
                } else if clip == MINI_END {
                    assert_ne!(Some(t.origin.entity), loop_id);
                }
            }
            s.play_to(6560.);
            assert!(s.world().effects().is_empty());
        }
    }
}

#[test]
fn vp1_twelve_units_spread_in_world_directions_and_survive_into_their_exit() {
    let media = crate::media();
    // Approximate displacements at 600 ms, before any of the rays is blocked.
    // These are relative to the field. Turning left moves the whole pattern.
    let rays = [
        (49., 0.),
        (44., 22.),
        (31., 38.),
        (0., 49.),
        (-32., 38.),
        (-45., 21.),
        (-50., 0.),
        (-45., -23.),
        (-31., -39.),
        (0., -50.),
        (30., -39.),
        (44., -23.),
    ];
    for (dir, empty) in CASES {
        let mut s = single(&media, 1, dir, empty);
        let x = 613. + 122. * f64::from(dir);
        s.play_to(600.);
        let ghosts = visible_units(&s, 109128981);
        assert_eq!(ghosts.len(), 12);
        let mut ids = BTreeSet::new();
        for (t, (dx, dy)) in ghosts.iter().zip(rays) {
            assert!(ids.insert(t.origin.entity));
            assert_eq!((t.from.x, t.from.y), (x, 255.));
            assert!((t.pose.x - x - dx).hypot(t.pose.y - 255. - dy) <= 8.);
        }

        // No extrapolation of the dojo's left wall from the seventh endpoint.
        for at in [3500., 5250., 5450., 5950.] {
            s.play_to(at);
            let ghosts = visible_units(&s, 109128981);
            assert_eq!(ghosts.len(), 12);
            let clip = if at < 5300. {
                "vpminirasabodyloop_00.ani"
            } else {
                MINI_END
            };
            for t in &ghosts {
                assert!(ids.contains(&t.origin.entity));
                assert!(t.motion.clock.path.ends_with(clip));
            }
            assert!((ghosts[0].pose.x - x - 550.).abs() <= 6.);
            assert!(ghosts[6].pose.x < x - 260.);
        }
        s.play_to(6060.);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn vp2_single_has_one_forward_unit_through_start_loop_and_exit() {
    let media = crate::media();
    for (dir, empty) in CASES {
        let mut s = single(&media, 2, dir, empty);
        let mut id = None;
        for (at, clip) in [
            (450., "epidemicrasavpstart_00.ani"),
            (700., "epidemicrasavploop_10.ani"),
            (3280., "epidemicrasavploop_10.ani"),
            (3420., "epidemicrasavpend_00.ani"),
            (3900., "epidemicrasavpend_00.ani"),
        ] {
            s.play_to(at);
            let pets = visible_units(&s, 109128985);
            assert_eq!(pets.len(), 1);
            let t = pets[0];
            assert_eq!(*id.get_or_insert(t.origin.entity), t.origin.entity);
            let p = t.pose;
            assert_eq!(
                (p.x, p.y, p.z, p.dir),
                (613. + 100. * f64::from(dir), 255., 0., dir)
            );
            assert!(t.motion.clock.path.ends_with(clip), "at {at} ms");
        }
        s.play_to(4050.);
        let r = s.report();
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.removals.len(), 1);
        assert!((r.removals[0].0 - 3980.).abs() <= 30.);
        assert!(s.world().objects().is_empty() && r.hits.is_empty());
    }
}

// Rust-only controls. The imported VP2 demo adds Ghost Slash after Rhasa.
#[test]
fn linked_demo_keeps_the_two_chase_writes_separate_from_ghost_slash() {
    let media = crate::media();
    let mut s = Session::new(media, Scenario::new(RASA, 2).unwrap()).unwrap();
    s.replay();
    let mut chase = None;
    let mut writes = Vec::new();
    let mut slash_writes = 0;
    for e in s.events() {
        match &e.kind {
            EventKind::Register {
                object: 109128986, ..
            } => {
                assert_eq!(e.skill, RASA);
                assert!(chase.replace((e.cast, e.entity)).is_none());
            }
            EventKind::Write { .. } if e.skill == RASA => {
                assert_eq!(Some((e.cast, e.entity)), chase);
                writes.push(e.time);
            }
            EventKind::Write { .. } if e.skill == SkillKey::new(0, 2, 5) => slash_writes += 1,
            _ => {}
        }
    }
    assert!(slash_writes > 0);
    assert_eq!(writes.len(), 2);
    assert!((writes[1] - writes[0] - 500.).abs() <= s.world().base_step());
}

#[test]
fn cooldown_rejects_a_second_cast_and_reset_clears_even_the_exit() {
    let media = crate::media();
    for variant in 0..=2 {
        let mut s = single(&media, variant, 1, false);
        s.play_to(1200.);
        assert!(!s.press_skill(RASA, variant));
        s.input("A", false);
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.report().costs.len(), 1);
        s.play_to(if variant == 2 { 3550. } else { 5600. });
        s.reset();
        assert_eq!(s.world().cooldown(75), 0.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        s.advance(7000.);
        let r = s.report();
        assert!(r.begin.is_empty() && r.objects.is_empty() && r.effects.is_empty());
        assert!(r.hits.is_empty() && r.contacts.is_empty());
    }
}

// 80 native 30582 writes were followed by destructor_begin 5.231–10.723 ms
// later. Only these one-shot locks should retire on successful contact.
#[test]
fn each_accepted_field_pulse_retires_with_its_write_without_shortening_other_units() {
    let media = crate::media();
    for variant in [0, 1] {
        // Rust controls. Neither refusing the cast nor filtering an immune
        // target may manufacture a successful hit just to retire a unit.
        let mut refused = single(&media, variant, 1, false).scene().clone();
        let mut immune = refused.clone();
        refused.options["mp"] = 829.into();
        immune.options["targets"][0]["mode"] = "immune".into();
        for (sc, rejected) in [(refused, true), (immune, false)] {
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.replay();
            let r = s.report();
            assert_eq!(!r.refused.is_empty(), rejected);
            assert!(r.hits.is_empty() && r.contacts.is_empty());
            assert!(!r.objects.iter().any(|o| o.1 == 30582));
            assert!(!r.states.iter().any(|e| e.1 == "plague"));
        }

        for (dir, empty) in CASES {
            let mut s = single(&media, variant, dir, empty);
            s.play_to(7000.);
            let r = s.report();
            let count = if empty { 0 } else { 10 };
            assert_eq!((r.contacts.len(), r.hits.len()), (count, count));
            let mut checked = 0;
            for src in s.events().iter().filter(|e| {
                e.skill == RASA && matches!(e.kind, EventKind::Register { object: 30582, .. })
            }) {
                let mut events = s
                    .events()
                    .iter()
                    .filter(|e| e.skill == RASA && e.cast == src.cast && e.entity == src.entity);
                let accept = events
                    .find(|e| matches!(&e.kind, EventKind::Accept { target } if target == "1"))
                    .unwrap();
                let write = events.find(|e| matches!(&e.kind, EventKind::Write { target, key, .. } if target == "1" && key == "attack")).unwrap();
                let remove = events
                    .find(|e| matches!(e.kind, EventKind::Remove { object: 30582 }))
                    .unwrap();
                assert_eq!(accept.time, write.time);
                let lag = remove.time - write.time;
                assert!(
                    (0.0..=s.world().base_step()).contains(&lag),
                    "VP{variant} dir={dir} entity={} wrote at {} ms, removed {lag} ms later",
                    src.entity,
                    write.time
                );
                checked += 1;
            }
            assert_eq!(checked, count);
            assert_eq!(r.removals.iter().filter(|o| o.1 == 30582).count(), count);
            if variant == 1 {
                let ghosts: Vec<_> = r.removals.iter().filter(|o| o.1 == 109128981).collect();
                assert_eq!(ghosts.len(), 12);
                assert!(ghosts.iter().all(|o| (5980.0..6060.).contains(&o.0)));
            }
        }
    }

    // The linked Rust demo still needs the full two-pulse attack animation.
    let mut linked = Session::new(media, Scenario::new(RASA, 2).unwrap()).unwrap();
    linked.replay();
    let r = linked.report();
    assert!(!r.objects.iter().any(|o| o.1 == 30582));
    let start = r.objects.iter().find(|o| o.1 == 109128986).unwrap().0;
    let end = r.removals.iter().find(|o| o.1 == 109128986).unwrap().0;
    assert!((1380.0..=1380. + 2. * linked.world().base_step()).contains(&(end - start)));
}

// In both empty-room pairs the floor loses contrast across the final pulse
// and body exit, even at like phases of the 1200 ms ANI. Contrast is not a
// direct alpha reading. Check the extra fade separately from the clip's pulse.
#[test]
fn only_the_field_circle_dims_during_rasas_exit() {
    let media = crate::media();
    for (dir, empty) in CASES {
        let mut vp2 = single(&media, 2, dir, empty);
        for at in [3200., 3800.] {
            vp2.play_to(at);
            let units = visible_units(&vp2, 109128985);
            assert_eq!(units.len(), 1);
            assert_eq!(units[0].draw_alpha, 255);
            assert!(
                vp2.world()
                    .effects()
                    .iter()
                    .all(|fx| { !fx.track.motion.clock.path.ends_with(CIRCLE) })
            );
        }

        for variant in [0, 1] {
            let mut s = single(&media, variant, dir, empty);
            for at in [4250., 4620., 5250.] {
                s.play_to(at);
                assert_eq!(layer(&s, CIRCLE).draw_alpha, 255);
                assert_eq!(layer(&s, BODY).draw_alpha, 255);
            }
            let start = layer(&s, CIRCLE).start;
            let mut previous = 255;
            for (at, range) in [
                (5500., 120..=225),
                (5700., 60..=160),
                (5900., 15..=95),
                (6010., 0..=40),
            ] {
                s.play_to(at);
                let circle = layer(&s, CIRCLE);
                assert_eq!(circle.start, start);
                let alpha = circle.draw_alpha;
                assert!(
                    alpha < previous && range.contains(&alpha),
                    "VP{variant} dir={dir} empty={empty} at {} ms: circle alpha {alpha} after {previous}",
                    s.world().now()
                );
                previous = alpha;
                let body = layer(&s, "newsummonghostrasabodyend_00.ani");
                assert_eq!(body.draw_alpha, 255);
                if !empty {
                    let mini = layer(&s, if at < 5850. { MINI } else { MINI_END });
                    assert_eq!(mini.draw_alpha, 255);
                }
                if variant == 1 && at < 6000. {
                    let units = visible_units(&s, 109128981);
                    assert_eq!(units.len(), 12);
                    assert!(units.iter().all(|t| t.draw_alpha == 255));
                }
            }
        }
    }
}
