use super::*;
use dnf_runtime::{Media, Scenario};
use serde_json::json;
use std::collections::BTreeMap;

const ACTOR: Pose = Pose {
    x: 613.,
    y: 255.,
    z: 0.,
    dir: 1,
};

#[test]
fn frame_and_position_advance_on_separate_passive_after_markers() {
    // Selected markers from device #2840..12256. The first Hologram
    // update still occupies the high point of Happy.
    let hs = json!({
        "slot": 1, "end": 1787.196, "body": [
            {"state": 8, "at": 5.287, "frames": [[0,0],[140.217,1]],
             "positions": [[0,-55,-10,81],[5.334,-54,-10,81],[147.736,160,-10,190]]},
            {"state": 2, "at": 291.347, "frames": [[0,0],[61.316,1],[1478.497,20]],
             "positions": [[0,160,-10,190],[3.546,158,-10,189],[1461.344,-55,-10,81]]}
        ]
    });
    let at = |time| observed(&hs, 50., time, ACTOR);
    assert!(at(55.286).is_none());
    assert_eq!(at(55.287).unwrap().0, 1);
    assert_eq!(at(60.620).unwrap().1.pose.x, 558.);
    let moved = at(60.621).unwrap().1;
    assert_eq!((moved.pose.x, moved.frame), (559., Some(0)));
    assert!((moved.elapsed - 5.334).abs() < 1e-9);
    let outbound = at(341.346).unwrap().1;
    let returning = at(341.347).unwrap().1;
    assert_eq!((outbound.path, outbound.frame), (HAPPY, Some(1)));
    assert_eq!((returning.path, returning.frame), (HOLOGRAM, Some(0)));
    assert_eq!(outbound.pose, returning.pose);
    assert_eq!(at(344.892).unwrap().1.pose.x, 773.);
    assert_eq!(at(344.893).unwrap().1.pose.x, 771.);
    assert_eq!(at(1837.195).unwrap().1.frame, Some(20));
    assert!(at(1837.196).is_none());
}

#[test]
fn either_slot_moves_without_a_third_body_or_a_reset_of_its_neighbour() {
    let media = Media::embedded().unwrap();
    let stay = dnf_script::actor_motion_path(2, "Animation/Stay.ani").unwrap();
    let actor = media.scripts.motion(&stay).unwrap();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    // Only the poses themselves are used here. The shorter casts window
    // does not prove a complete RX-60 lifetime or qualify an input.
    for (slot, ms, x, y, other) in [
        (1, 153.023, 773., 245., [658., 144.]), // device #3619
        (0, 150.722, 793., 265., [558., 164.]), // casts #120425
    ] {
        let mut view = StageView::new(&media.scripts, &room, None);
        let moving = Resident {
            pose: Pose {
                x,
                y,
                z: 190.,
                dir: 1,
            },
            path: HAPPY,
            frame: Some(1),
            elapsed: ms - if slot == 1 { 145.504 } else { 147.637 },
            separate: None,
        };
        draw(&mut view, actor, ACTOR, ms, Some((slot, moving)));
        assert!(view.warning.is_none(), "{:?}", view.warning);
        let roots: Vec<_> = view
            .sprites
            .iter()
            .filter(|s| [HOLOGRAM, HAPPY, stay.as_str()].contains(&s.motion.id.as_str()))
            .collect();
        assert_eq!(roots.len(), 3);
        assert_eq!(roots[0].motion.id, HOLOGRAM);
        assert_eq!((roots[0].anchor, roots[0].frame_index), (other, 2));
        let moving = roots[2 - slot];
        assert_eq!(roots[1 + slot].motion.id, stay);
        assert_eq!(moving.motion.id, HAPPY);
        assert_eq!(
            (moving.anchor, moving.frame_index),
            ([x as f32, y as f32 - 190.], 1)
        );
        let legs: Vec<_> = view
            .sprites
            .iter()
            .filter(|s| s.motion.id.ends_with("_happy_leg.ani"))
            .collect();
        assert_eq!(legs.len(), 1);
        assert_eq!((legs[0].anchor, legs[0].frame_index), (moving.anchor, 1));
    }
}

fn check(session: &Session, expected: Option<(usize, &str, u32, [f64; 3])>) {
    let w = session.world();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut view = StageView::new(&session.media().scripts, &room, None);
    view.draw_actor(session);
    assert!(view.warning.is_none(), "{:?}", view.warning);
    let roots: Vec<_> = view
        .sprites
        .iter()
        .filter(|s| [HAPPY, HOLOGRAM].contains(&s.motion.id.as_str()))
        .collect();
    assert_eq!(roots.len(), 2, "{} ms", w.time());
    let Some((slot, motion, frame, [x, y, z])) = expected else {
        assert!(sample(w).is_none());
        assert_eq!([roots[0].anchor[0], roots[1].anchor[0]], [658., 558.]);
        assert!(roots.iter().all(|s| s.motion.id == HOLOGRAM));
        return;
    };
    let (actual, layer) = sample(w).unwrap();
    assert_eq!(actual, slot);
    assert_eq!(
        layer.pose,
        Pose {
            x: 613. + x,
            y: 255. + y,
            z,
            dir: 1
        }
    );
    let anchor = [(613. + x) as f32, (255. + y - z) as f32];
    assert!(
        roots
            .iter()
            .any(|s| s.motion.id == motion && s.frame_index == frame && s.anchor == anchor)
    );
}

#[test]
fn high_assistant_matches_the_rx60_ground_position_in_both_directions() {
    let media = Arc::new(Media::embedded().unwrap());
    for (dir, seed, x) in [(-1, 20261220, 433.), (1, 20261221, 793.)] {
        let mut scene = Scenario::new(KEY, 0).unwrap();
        scene.options["dir"] = json!(dir);
        scene.options["seed"] = json!(seed);
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(215.);
        let (slot, unit) = sample(s.world()).unwrap();
        assert_eq!(slot, 0);
        assert_eq!(unit.path, HAPPY);
        assert_eq!(
            unit.pose,
            Pose {
                x,
                y: 265.,
                z: 190.,
                dir
            }
        );
        s.play_to(1900.);
        assert!(sample(s.world()).is_none());
    }
}

#[test]
fn real_input_replays_each_marker_then_restores_the_idle_pair() {
    let Some(skill) = six_profession_catalog().find(KEY) else {
        return;
    };
    let live = &skill.manifest["live"];
    if live["delegated"]["hs1"].is_null() {
        return;
    }
    let media = Arc::new(Media::embedded().unwrap());
    for empty in [false, true] {
        let route = if empty { &live["empty"] } else { live };
        let hs = &route["delegated"]["hs1"];
        if hs.is_null() {
            continue;
        }
        let mut scene = Scenario::new(KEY, 0).unwrap();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(0.);
        let w = session.world();
        let start = w.var("liveHS1Start");
        let end = w.var("liveHS1End");
        assert_eq!(w.flag("liveHS1Empty"), empty);
        assert_eq!(end, start + hs["end"].as_f64().unwrap());
        let slot = hs["slot"].as_u64().unwrap() as usize;
        let mut expected = None;
        for (phase, path) in hs["body"].as_array().unwrap().iter().zip([HAPPY, HOLOGRAM]) {
            let mut markers = BTreeMap::<i64, (Option<u32>, Option<[f64; 3]>)>::new();
            let us = |r: &Value| {
                ((phase["at"].as_f64().unwrap() + r[0].as_f64().unwrap()) * 1000.).round() as i64
            };
            for f in phase["frames"].as_array().unwrap() {
                markers.entry(us(f)).or_default().0 = Some(f[1].as_u64().unwrap() as u32);
            }
            for p in phase["positions"].as_array().unwrap() {
                markers.entry(us(p)).or_default().1 =
                    Some(std::array::from_fn(|i| p[i + 1].as_f64().unwrap()));
            }
            let (mut frame, mut pos) = (0, [0.; 3]);
            for (us, (next_frame, next_pos)) in markers {
                let time = start + us as f64 / 1000.;
                session.play_to(time - 0.001);
                check(&session, expected);
                session.play_to(time + 0.001);
                session.drain_events();
                frame = next_frame.unwrap_or(frame);
                pos = next_pos.unwrap_or(pos);
                expected = Some((slot, path, frame, pos));
                check(&session, expected);
            }
        }
        session.play_to(end - 0.001);
        check(&session, expected);
        session.play_to(end + 0.001);
        check(&session, None);
        session.reset();
        assert!(sample(session.world()).is_none());
        session.advance(250.);
        assert!(session.press_skill(KEY, 0));
        let restore = session.world().var("liveHS1Start") + hs["restore"].as_f64().unwrap();
        session.advance(restore + 0.001 - session.world().time());
        let p = &hs["body"][1]["positions"][0];
        check(
            &session,
            Some((
                slot,
                HOLOGRAM,
                0,
                std::array::from_fn(|i| p[i + 1].as_f64().unwrap()),
            )),
        );
    }
}
