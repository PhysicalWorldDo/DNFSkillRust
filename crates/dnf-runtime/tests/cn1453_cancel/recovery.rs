//! VP1 uppercut and diving strike. The actor can still be posing after
//! a premature state_exit sample. Conversely the trails and dust can
//! still be drawing after a complete return to idle.
use super::{MEDIA, Scenario, Session, json, key, press};
use dnf_sim::world::EventKind;
use std::sync::Arc;

fn scene(id: u32, vp: u32, released: bool, hit: bool) -> Session {
    let mut scene = Scenario::new(key(id), vp).unwrap();
    if !hit {
        scene.options["targets"] = json!([]);
    }
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    if released {
        s.advance(35020.);
        assert!(s.world().flag("infighterAggressive"));
    }
    assert!(press(&mut s, id, vp));
    s
}

#[test]
fn vp1_finishing_fx_have_their_own_clock_and_never_write_damage() {
    // C03/C19/C29 Hurricane, C17/C01 Storm, and MISS56 released whiff.
    // "still" is a frame with the character visibly mid-pose. "end"
    // uses the independent complete receipt or the first visible idle.
    for (id, released, hit, still, end, strikes, count) in [
        (302, false, true, 1101.7, 1224.3, 4, 2),
        (302, true, false, 1011.2, 1044.54, 0, 2),
        (308, false, true, 1379., 1419.52, 11, 3),
    ] {
        let mut s = scene(id, 1, released, hit);
        let start = s.world().now();
        let cast = s.world().active().unwrap().origin.cast;
        s.advance(still);
        let body = s.world().active().expect("body cut short");
        assert_eq!(body.origin.cast, cast);
        assert!(body.motion.clock.path.ends_with("finish_body.ani"));
        s.advance(end - still + 12.);
        assert!(s.world().active().is_none());
        let tracks: Vec<_> = s
            .world()
            .effects()
            .iter()
            .map(|e| &e.track)
            .filter(|t| t.origin.cast == cast && t.motion.clock.path.contains("finisheffect"))
            .map(|t| (t.origin.entity, t.pose.x, t.elapsed))
            .collect();
        assert_eq!(tracks.len(), count);
        assert!(s.world().objects().is_empty());
        let x = s.world().actor().pose.x;
        s.input("right", true);
        s.advance(80.);
        assert!(s.world().actor().pose.x > x);
        for (entity, x, elapsed) in tracks {
            let t = s
                .world()
                .effects()
                .iter()
                .map(|fx| &fx.track)
                .find(|t| t.origin.entity == entity)
                .unwrap();
            assert_ne!(entity, 0);
            assert_eq!(t.pose.x, x);
            assert!(t.elapsed > elapsed);
        }
        s.input("right", false);
        s.advance(1500.);
        let mut writes = 0;
        let mut idle = None;
        for e in s.events().iter().filter(|e| e.cast == cast) {
            match &e.kind {
                EventKind::End { reason: "complete" } => idle = Some(e.time - start),
                EventKind::Write { .. } => {
                    assert!(idle.is_none());
                    assert_eq!(e.entity, 0);
                    writes += 1;
                }
                EventKind::Register { .. } => panic!("unexpected attack object for {id}"),
                _ => {}
            }
        }
        assert_eq!(writes, strikes);
        assert!((idle.unwrap() - end).abs() <= 10.);
        assert!(
            !s.world()
                .effects()
                .iter()
                .any(|e| e.track.origin.cast == cast)
        );
    }
}

#[test]
fn released_accel_drive_can_hand_off_before_it_can_walk() {
    // K78 and K80 are physical key-to-key intervals. Keep the two
    // unambiguous sides of the window separate from a walk input.
    for (delay, allowed) in [(850.011, false), (950.0097, true)] {
        let mut s = scene(315, 0, true, false);
        s.advance(delay);
        assert_eq!(press(&mut s, 302, 0), allowed);
        assert_eq!(
            s.world().active().unwrap().skill(),
            if allowed { 302 } else { 315 }
        );
    }

    // K81: right held at +400.012 ms. Frame 147 was the first body
    // motion. Camera-relative title minus pillar first moved on 468.
    let mut s = scene(315, 0, true, false);
    let start = s.world().now();
    let x = s.world().actor().pose.x;
    s.advance(400.012);
    s.input("right", true);
    s.advance(1530.);
    assert_eq!(s.world().active().unwrap().skill(), 315);
    assert_eq!(s.world().actor().pose.x, x);
    for _ in 0..40 {
        if s.world().actor().pose.x != x {
            break;
        }
        s.advance(4.);
    }
    let moved = s.world().now() - start;
    assert!(s.world().actor().pose.x > x);
    assert!((moved - (2019.9488 - 32.4681)).abs() <= 10., "walk {moved}");
    let idle = s
        .events()
        .iter()
        .find(|e| e.skill == key(315) && matches!(e.kind, EventKind::End { reason: "complete" }))
        .unwrap()
        .time
        - start;
    assert!(idle <= moved);
    assert!((idle - (2015.7736 - 32.4681)).abs() <= 10., "idle {idle}");
    assert!(
        s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(109128449))
    );
}

#[test]
fn storm_finish_layers_share_the_authored_world_anchor_in_both_directions() {
    // C02 and C27 face opposite ways. Frame-to-frame changes of the
    // crack texture are 216 screen pixels ahead at 2.4 px/world unit.
    // VP1 enlarges the layer, not the origin (C01, C17, MISS31, MISS74).
    for (vp, dir, released) in [(0, 1, false), (0, -1, false), (1, 1, false), (1, -1, true)] {
        let mut cfg = Scenario::new(key(308), vp).unwrap();
        cfg.options["dir"] = json!(dir);
        cfg.options["targets"] = json!([]);
        let mut s = Session::new(Arc::clone(&MEDIA), cfg).unwrap();
        if released {
            s.advance(35020.);
        }
        assert_eq!(s.world().flag("infighterAggressive"), released);
        assert!(press(&mut s, 308, vp));
        super::seek(&mut s, 1, 2);
        // The measured layer cue uses the unrounded two-cel duration.
        // Its quantized body frame can lead that edge by one update.
        s.advance(4.);
        let t = s.world().active().unwrap();
        assert_eq!(t.frame, 2);
        assert_eq!(t.pose.dir, dir);
        let marker = t
            .motion
            .markers
            .iter()
            .find(|m| m.frame == 2 && m.tag == "create finish effect")
            .unwrap();
        assert_eq!(marker.values, [90., 0., 0.]);
        let mut layers = 0;
        for fx in s
            .world()
            .effects()
            .iter()
            .map(|d| &d.track)
            .filter(|f| f.motion.clock.path.contains("atstormfistfinisheffect"))
        {
            assert_eq!(fx.pose.x, t.pose.x + f64::from(dir) * marker.values[0]);
            assert_eq!(fx.pose.y, t.pose.y);
            assert_eq!(fx.pose.z, t.pose.z);
            assert_eq!(fx.pose.dir, dir);
            assert_eq!(fx.scale, if vp == 1 { 1.4 } else { 1. });
            assert_eq!(fx.rate, 1.);
            layers += 1;
        }
        assert_eq!(layers, 3);
    }
}

#[test]
fn hurricane_steers_on_the_barrage_without_displacing_the_uppercut() {
    // K95–97. Each timestamp is the first captured change to this
    // title-minus-pillar displacement, relative to the first body pose.
    // A title may then hold the same pixel for several video samples.
    for (released, input, down, up, speed, samples) in [
        (
            true,
            "right",
            319.0848,
            1323.6545,
            194.45,
            [
                (420.832, 46.),
                (620.829, 139.),
                (999.991, 317.),
                (1199.992, 410.),
            ],
        ),
        (
            false,
            "left",
            312.2415,
            1317.774,
            185.43,
            [
                (408.334, -43.),
                (612.487, -132.),
                (987.5, -300.),
                (1270.817, -424.),
            ],
        ),
        (
            false,
            "up",
            313.874,
            928.1909,
            84.15,
            [
                (416.667, -19.),
                (616.662, -60.),
                (854.154, -108.),
                (929.154, -122.),
            ],
        ),
    ] {
        let mut s = scene(302, 0, released, false);
        let before = s.world().actor().pose;
        let mut cursor = down;
        let mut held = true;
        s.advance(down);
        assert!(s.input(input, true));
        for (at, pixels) in samples {
            if held && up < at {
                s.advance(up - cursor);
                cursor = up;
                s.input(input, false);
                held = false;
            }
            s.advance(at - cursor);
            cursor = at;
            let pose = s.world().actor().pose;
            let delta = if input == "up" {
                assert_eq!(pose.x, before.x);
                pose.y - before.y
            } else {
                assert_eq!(pose.y, before.y);
                pose.x - before.x
            };
            // Title and column are measured at integer screen positions.
            // The displacement reached during 10 ms bounds the time error.
            let error = (delta * 2.4 - pixels).abs() / (speed * 2.4) * 1000.;
            assert!(
                error <= 10.,
                "{input} at {at}: {delta} vs {pixels} px, {error} ms"
            );
        }
        if held {
            s.advance(up - cursor);
            s.input(input, false);
        }
        let finish = s.world().actor().pose;
        let distance = if input == "up" {
            finish.y - before.y
        } else {
            finish.x - before.x
        };
        assert!((distance * 2.4 - samples[3].1).abs() <= speed * 2.4 * 0.010);
        s.advance(900.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose.x, finish.x);
        assert_eq!(s.world().actor().pose.y, finish.y);
    }
}

#[test]
fn hurricane_keeps_facing_and_finishes_the_last_full_step_before_the_uppercut() {
    // K149 starts facing left, K150 facing right. Both press Left.
    // The last title-minus-pillar change is timed from the first
    // visible actor pose, before the uppercut starts shaking the room.
    for (dir, down, up, first, last, pixels) in [
        (-1, 313.311, 1320.875, 320.833, 1274.969, -423.),
        (1, 320.6805, 1324.271, 325.021, 1275., -422.),
    ] {
        let mut sc = Scenario::new(key(302), 0).unwrap();
        sc.options["dir"] = dir.into();
        sc.options["targets"] = json!([]);
        let mut s = Session::new(Arc::clone(&MEDIA), sc).unwrap();
        assert!(press(&mut s, 302, 0));
        s.advance(down);
        let start = s.world().actor().pose;
        let mut x = start.x;
        let mut moves = vec![];
        s.input("left", true);
        let mut cursor = down;
        while cursor + 4. < up {
            s.advance(4.);
            cursor += 4.;
            let p = s.world().actor().pose;
            assert_eq!((p.dir, p.y), (dir, start.y));
            if p.x != x {
                assert!(p.x < x);
                moves.push(s.world().now());
                x = p.x;
            }
        }
        assert!((moves[0] - first).abs() <= 10.);
        let end = *moves.last().unwrap();
        assert!((end - last).abs() <= 10., "{dir}: {end} vs {last}");
        assert!(((x - start.x) * 2.4 - pixels).abs() <= 185.47 * 2.4 * 0.010);
        s.advance(up - cursor);
        s.input("left", false);
        s.advance(700.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose.x, x);
    }
}

#[test]
fn second_brutal_punch_syncs_to_the_body_and_steps_back_even_on_a_miss() {
    // The #3 syncBodyX shifts the title 144 px at 2.4 px/unit. C02x06
    // faces right, UI0x06 left. C01x02 and C16x02 skip the first
    // swing, and MISS38 removes the target and the contact stop.
    // All three landmarks come from the same screen capture clock.
    for (vp, dir, hit, first_pose, sync, back) in [
        (0, 1, true, 7.1867, 598.813, 840.5316),
        (0, -1, true, 6.9502, 598.6037, 844.4392),
        (1, 1, true, 5.2747, 176.1579, 426.109),
        (1, 1, false, 8.0932, 116.4134, 362.2431),
    ] {
        let sync = sync - first_pose;
        let back = back - first_pose;
        let mut sc = Scenario::new(key(311), vp).unwrap();
        sc.options["dir"] = dir.into();
        sc.options["targets"] = if hit {
            json!([{"dx":100, "mode":"lock"}])
        } else {
            json!([])
        };
        let mut s = Session::new(Arc::clone(&MEDIA), sc).unwrap();
        let start = s.world().actor().pose;
        assert!(press(&mut s, 311, vp));
        let mut shifts = Vec::new();
        let mut previous = 0.;
        while let Some(t) = s.world().active() {
            let p = s.world().actor().pose;
            assert_eq!(p.dir, dir);
            let advance = (p.x - start.x) * f64::from(dir);
            if advance != previous {
                assert!(
                    t.motion
                        .clock
                        .path
                        .ends_with("atbrutalcombination2_body.ani")
                );
                assert!(advance >= 0.);
                if shifts.is_empty() {
                    assert_eq!(advance, 60.);
                } else {
                    assert!(advance < previous);
                }
                shifts.push((s.world().now(), advance));
                previous = advance;
            }
            s.advance(4.);
            assert!(s.world().now() < 1900.);
        }
        let first = shifts.first().unwrap().0;
        let last = shifts.last().unwrap().0;
        assert!(
            (first - sync).abs() <= 10.,
            "VP{vp} {dir} {first} vs {sync}"
        );
        assert!((last - back).abs() <= 10., "VP{vp} {dir} {last} vs {back}");
        assert_eq!(s.world().actor().pose.x, start.x);
    }
}
