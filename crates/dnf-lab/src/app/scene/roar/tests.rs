use super::*;
use dnf_runtime::{Media, Scenario};
use serde_json::json;

#[test]
fn observed_boundaries_override_the_nominal_loop_period() {
    // warda. At 280 ms into the roof ANI the first loop has not yet ended.
    let body = json!([
        {"at":129.109,"frames":[[0.,0],[63.446,1],[123.878,2],[1070.525,18]]},
        {"at":1269.985,"frames":[[0.,0],[42.913,1]]},
        {"at":1359.398,"frames":[[0.,0],[81.931,1],[140.915,2],[240.561,3],[344.660,0]]},
        {"at":2858.181,"frames":[[0.,0],[63.781,1],[119.830,2],[180.236,3]]}
    ]);
    let start = 24.5;
    let select = |ms| marker(body.as_array().unwrap(), start, start + ms).map(|(p, f, _)| (p, f));
    assert_eq!(select(129.108), None);
    assert_eq!(select(129.109), Some((1, 0)));
    assert_eq!(select(252.986), Some((1, 1)));
    assert_eq!(select(252.987), Some((1, 2)));
    assert_eq!(select(1269.984), Some((1, 18)));
    assert_eq!(select(1269.985), Some((2, 0)));
    assert_eq!(select(1359.397), Some((2, 1)));
    assert_eq!(select(1359.398), Some((3, 0)));
    assert_eq!(select(1430.), Some((3, 0)));
    assert_eq!(select(1441.330), Some((3, 1)));
    assert_eq!(select(1639.398), Some((3, 3)));
    assert_eq!(select(1704.057), Some((3, 3)));
    assert_eq!(select(1704.059), Some((3, 0)));
    assert_eq!(select(2858.181), Some((4, 0)));
}

fn sprites(session: &Session) -> Vec<(String, u32, [f32; 2])> {
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut view = StageView::new(&session.media().scripts, &room, None);
    view.draw_actor(session);
    assert!(view.warning.is_none(), "{:?}", view.warning);
    view.sprites
        .iter()
        .map(|s| (s.motion.id.clone(), s.frame_index, s.anchor))
        .collect()
}

fn assert_mad(session: &Session, motion: &str, frame: u32) {
    let list = sprites(session);
    let bears: Vec<_> = list
        .iter()
        .filter(|(path, _, _)| path == IDLE || BODY.contains(&path.as_str()))
        .collect();
    assert_eq!(bears.len(), 1, "{list:?}");
    assert_eq!(*bears[0], (motion.to_string(), frame, [683., 256.]));
    let mut seen = std::collections::BTreeSet::new();
    for (path, _, _) in list.iter().filter(|(p, _, _)| p.contains("terribleroar")) {
        assert!(!path.contains("terribleroarwaveroof_hit01_"));
        assert!(seen.insert(path), "duplicate actor layer {path}");
    }
}

#[test]
fn wave_start_children_advance_inside_the_first_body_cel() {
    let media = Media::embedded().unwrap();
    if !media.scripts.skills.contains_key(&KEY) {
        return;
    }
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    for (elapsed, count) in [(19.999, 3), (20., 6), (39.999, 6)] {
        let mut view = StageView::new(&media.scripts, &room, None);
        view.resident_layer(Resident {
            separate: None,
            pose: Pose {
                x: 683.,
                y: 256.,
                z: 0.,
                dir: 1,
            },
            path: BODY[1],
            frame: Some(0),
            elapsed,
        });
        assert!(view.warning.is_none());
        assert_eq!(view.sprites.len(), count);
        let main = view
            .sprites
            .iter()
            .position(|s| s.motion.id == BODY[1])
            .unwrap();
        assert_eq!(view.sprites[main].frame_index, 0);
        assert_eq!(main, usize::from(elapsed >= 20.));
        if main == 1 {
            assert!(
                view.sprites[0]
                    .motion
                    .id
                    .ends_with("terribleroarwavestart_04.ani")
            );
            assert_eq!(view.sprites[0].frame_index, 1);
        }
    }
}

#[test]
fn one_resident_tracks_every_observed_transition_including_empty_room_and_restore() {
    let Some(skill) = six_profession_catalog().find(KEY) else {
        return;
    };
    let live = &skill.manifest["live"];
    if live["roar"].is_null() {
        return;
    }
    let media = Arc::new(Media::embedded().unwrap());
    if !media.scripts.skills.contains_key(&KEY) {
        return;
    }
    for empty in [false, true] {
        let route = if empty { &live["empty"] } else { live };
        let trace = &route["roar"];
        let mut scene = Scenario::new(KEY, 0).unwrap();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut session = Session::new(media.clone(), scene).unwrap();
        assert_mad(&session, IDLE, 0);
        session.play_to(0.);
        assert_eq!(session.world().flag("liveRoarEmpty"), empty);
        let start = session.world().var("liveRoarStart");
        let end = session.world().var("liveRoarEnd");
        assert_eq!(end, start + trace["restore"].as_f64().unwrap());
        let mut previous = None;
        let body = trace["body"].as_array().unwrap();
        assert_eq!(
            body[2]["frames"].as_array().unwrap().len(),
            if empty { 22 } else { 19 }
        );
        for (phase, path) in body.iter().zip(BODY) {
            let at = start + phase["at"].as_f64().unwrap();
            for pair in phase["frames"].as_array().unwrap() {
                let t = at + pair[0].as_f64().unwrap();
                session.play_to(t - 0.001);
                if let Some((old, cel)) = previous {
                    assert_mad(&session, old, cel);
                } else {
                    assert!(sprites(&session).iter().any(|(p, _, _)| p == IDLE));
                }
                session.play_to(t + 0.001);
                session.drain_events();
                let frame = pair[1].as_u64().unwrap() as u32;
                assert_mad(&session, path, frame);
                previous = Some((path, frame));
            }
        }
        session.play_to(end - 0.001);
        assert_mad(&session, BODY[3], 3);
        session.play_to(end + 0.001);
        assert_mad(&session, IDLE, 0);
        assert!(!session.world().effects().is_empty());
        session.play_to(end + 120.001);
        assert_mad(&session, IDLE, 1);
        session.reset();
        assert_mad(&session, IDLE, 0);
        // A manual input after an idle interval uses the same markers, now
        // offset by the cast time. Check a complete wave in both draw passes.
        session.advance(250.);
        assert!(session.press_skill(KEY, 0));
        let at = session.world().var("liveRoarStart") + body[2]["at"].as_f64().unwrap();
        session.advance(at + 30. - session.world().time());
        assert_mad(&session, BODY[2], 0);
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        let mut view = StageView::new(&session.media().scripts, &room, None);
        view.draw_actor(&session);
        for fx in session.world().effects() {
            view.track(&fx.track, fx.separate);
        }
        for suffix in [
            HIT,
            "terribleroarwaveroof_hit01_01.ani",
            "terribleroarwaveroof_hit01_02.ani",
        ] {
            let mut layers = view
                .sprites
                .iter()
                .filter(|s| s.motion.id.ends_with(suffix));
            assert_eq!(layers.next().unwrap().anchor, [683., 255.]);
            assert!(layers.next().is_none(), "duplicate direct layer {suffix}");
        }
        assert!(view.warning.is_none(), "{:?}", view.warning);
    }
}
