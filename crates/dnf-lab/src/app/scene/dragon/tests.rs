use super::*;
use dnf_runtime::{Media, Scenario};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[test]
fn position_samples_are_held_until_the_next_measured_microsecond() {
    // warda. The first four positions all use Stay frame 1.
    let positions = json!([
        [0., -55, 1, 71],
        [4.902, -51, 1, 68],
        [9.631, -46, 1, 63],
        [12.642, -43, 1, 61]
    ]);
    let point = |time| {
        latest(positions.as_array().unwrap(), 50., 8.192, time)
            .map(|(p, _)| (p[1].as_i64().unwrap(), p[3].as_i64().unwrap()))
    };
    assert_eq!(point(58.191), None);
    assert_eq!(point(58.192), Some((-55, 71)));
    assert_eq!(point(63.093), Some((-55, 71)));
    assert_eq!(point(63.094), Some((-51, 68)));
    assert_eq!(point(67.822), Some((-51, 68)));
    assert_eq!(point(67.823), Some((-46, 63)));
}

fn check_layers(view: &StageView<'_>, motion: &str, frame: u32, anchor: [f32; 2]) {
    assert!(view.warning.is_none(), "{:?}", view.warning);
    let mut draws = view
        .sprites
        .iter()
        .filter(|s| s.motion.id.starts_with("passiveobject/"));
    let main = draws.next().unwrap();
    assert_eq!(
        (main.motion.id.as_str(), main.frame_index, main.anchor),
        (motion, frame, anchor)
    );
    if motion == BREATH && frame < 8 {
        for child in ["dragonbreath_eff01.ani", "dragonbreath_eff02.ani"] {
            if frame == 0 && child.ends_with("01.ani") {
                // eff01 starts at alpha zero.
                continue;
            }
            let layer = draws.next().unwrap();
            assert!(layer.motion.id.ends_with(child));
            assert_eq!((layer.frame_index, layer.anchor), (frame, anchor));
        }
    }
    assert!(draws.next().is_none());
}

#[test]
fn frame_five_has_only_the_two_script_children_and_no_detached_breath() {
    let media = Media::embedded().unwrap();
    if !media.scripts.skills.contains_key(&KEY) {
        return;
    }
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    for frame in 0..10 {
        let mut view = StageView::new(&media.scripts, &room, None);
        view.resident_layer(Resident {
            separate: None,
            pose: Pose {
                x: 628.,
                y: 256.,
                z: 50.,
                dir: 1,
            },
            path: BREATH,
            frame: Some(frame),
            elapsed: 0.,
        });
        check_layers(&view, BREATH, frame, [628., 206.]);
    }
}

fn check(session: &Session, path: &str, frame: u32, [x, y, z]: [f64; 3]) {
    let w = session.world();
    assert!(w.active().is_none() && w.effects().is_empty() && w.objects().is_empty());
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut view = StageView::new(&session.media().scripts, &room, None);
    view.draw_actor(session);
    check_layers(
        &view,
        path,
        frame,
        [(613. + x) as f32, (255. + y - z) as f32],
    );
    let layer = sample(w).unwrap();
    assert_eq!(
        layer.pose,
        Pose {
            x: 613. + x,
            y: 255. + y,
            z,
            dir: 1
        }
    );
}

#[test]
fn both_routes_match_independent_frame_and_position_boundaries_and_the_return_flight() {
    let Some(skill) = six_profession_catalog().find(KEY) else {
        return;
    };
    let live = &skill.manifest["live"];
    if live["dragon"].is_null() {
        return;
    }
    let media = Arc::new(Media::embedded().unwrap());
    if !media.scripts.skills.contains_key(&KEY) {
        return;
    }
    for empty in [false, true] {
        let mut scene = Scenario::new(KEY, 0).unwrap();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut session = Session::new(media.clone(), scene).unwrap();
        let route = if empty { &live["empty"] } else { live };
        let dragon = &route["dragon"];
        let body = dragon["body"].as_array().unwrap();
        session.play_to(0.);
        let w = session.world();
        assert_eq!(w.flag("liveDragonEmpty"), empty);
        let start = w.var("liveDragonStart");
        assert_eq!(
            w.var("liveDragonEnd"),
            start + dragon["end"].as_f64().unwrap()
        );
        let mut frame = 1;
        let mut pos = [-55., 1., 71.];
        let mut motion = STAY;
        check(&session, motion, frame, pos);
        for (phase, path) in body.iter().zip([STAY, BREATH, STAY]) {
            let mut rows = BTreeMap::<i64, (Option<u32>, Option<[f64; 3]>)>::new();
            let offset = |row: &Value| {
                ((phase["at"].as_f64().unwrap() + row[0].as_f64().unwrap()) * 1000.).round() as i64
            };
            for f in phase["frames"].as_array().unwrap() {
                rows.entry(offset(f)).or_default().0 = Some(f[1].as_u64().unwrap() as u32);
            }
            for p in phase["positions"].as_array().unwrap() {
                rows.entry(offset(p)).or_default().1 =
                    Some(std::array::from_fn(|i| p[i + 1].as_f64().unwrap()));
            }
            for (us, (new_frame, new_pos)) in rows {
                let time = start + us as f64 / 1000.;
                session.play_to(time - 0.001);
                check(&session, motion, frame, pos);
                session.play_to(time + 0.001);
                session.drain_events();
                motion = path;
                frame = new_frame.unwrap_or(frame);
                pos = new_pos.unwrap_or(pos);
                check(&session, motion, frame, pos);
            }
        }
        let end = session.world().var("liveDragonEnd");
        session.play_to(end - 0.001);
        check(&session, STAY, 7, pos);
        session.play_to(end + 0.001);
        check(&session, STAY, 0, pos);
        session.reset();
        assert!(sample(session.world()).is_none());
        session.advance(250.);
        assert!(session.press_skill(KEY, 0));
        let t = session.world().var("liveDragonRestore");
        session.advance(t + 0.001 - session.world().time());
        let source = &body[1]["positions"][0];
        check(
            &session,
            STAY,
            0,
            std::array::from_fn(|i| source[i + 1].as_f64().unwrap()),
        );
    }
}
