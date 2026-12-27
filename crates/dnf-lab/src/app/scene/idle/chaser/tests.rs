use super::*;
use dnf_runtime::{Media, Scenario};

#[test]
fn the_old_orb_retires_without_starting_a_refill_timer() {
    // chaserb, relative to input_queued. A missing contact leaves Born at -1.
    let live = |time, born| {
        sample(
            time,
            Pose {
                x: 613.,
                y: 255.,
                z: 0.,
                dir: 1,
            },
            |field| match field {
                "liveChaserStart" => 0.,
                "liveChaserEnd" => 157.285,
                "liveChaserBorn" => born,
                "liveChaserLoop" => 302.508,
                "liveChaserFx" => 123.501,
                "liveChaserFxEnd" => 687.897,
                "liveChaserX" => 613.,
                "liveChaserY" => 255.,
                "liveChaserZ" | "liveChaserBallY" => 0.,
                "liveChaserDir" => 1.,
                "liveChaserBallX" => -60.,
                "liveChaserBallZ" => 70.,
                "liveChaserFrame" => 2.,
                _ => panic!("unexpected field {field}"),
            },
        )
    };
    let (old, fx) = live(157.284, -1.).unwrap();
    assert_eq!(
        (old.path, old.ms, old.pose.x, old.pose.z),
        (LOOP, 120., 553., 70.)
    );
    assert!(fx.is_none());
    for ms in [157.285, 450., 780., 3150.] {
        assert!(live(ms, -1.).is_none());
    }
    let born = 455.740;
    assert!(live(born - 0.001, born).is_none());
    let (new, fx) = live(born, born).unwrap();
    assert_eq!((new.path, new.ms), (START, 0.));
    assert_eq!((new.pose.x, new.pose.y, new.pose.z), (583., 260., 60.));
    assert!(fx.is_none());
    let (new, fx) = live(born + 123.501, born).unwrap();
    let fx = fx.unwrap();
    assert_eq!((fx.path, fx.ms), (FOLLOW, 0.));
    assert_eq!(
        fx.pose,
        Pose {
            y: new.pose.y + 1.,
            ..new.pose
        }
    );
    assert_eq!(live(born + 302.507, born).unwrap().0.path, START);
    let (new, fx) = live(born + 302.508, born).unwrap();
    assert_eq!((new.path, new.ms), (LOOP, 0.));
    assert!(fx.is_some());
    assert!(live(born + 687.897, born).unwrap().1.is_none());
}

fn layers(session: &Session) -> Vec<(String, u32, [f32; 2])> {
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut view = StageView::new(&session.media().scripts, &room, None);
    view.draw_actor(session);
    assert!(view.warning.is_none(), "{:?}", view.warning);
    view.sprites
        .iter()
        .filter(|s| matches!(s.motion.id.as_str(), START | LOOP | FOLLOW))
        .map(|s| (s.motion.id.clone(), s.frame_index, s.anchor))
        .collect()
}

#[test]
fn real_input_replaces_exactly_one_orb_and_keeps_the_child_across_the_switch() {
    let key = SkillKey::new(3, 3, 123);
    if six_profession_catalog()
        .find(key)
        .is_none_or(|r| r.manifest["live"].is_null())
    {
        return;
    }
    let media = Arc::new(Media::embedded().unwrap());
    if !media.scripts.skills.contains_key(&key) {
        return;
    }
    let scene = Scenario::new(key, 0).unwrap();
    let mut session = Session::new(media.clone(), scene.clone()).unwrap();
    let before = layers(&session);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].0, LOOP);
    session.play_to(0.);
    assert!(session.world().flag("liveChaser"));
    let old = layers(&session);
    assert_eq!(old.len(), 1);
    // The pre-existing orb is already hovering when the input is queued.
    // Use its sampled position instead of assuming a fixed idle phase.
    let w = session.world();
    let expected = [
        (613. + w.var("liveChaserBallX")) as f32,
        (255. + w.var("liveChaserBallY") - w.var("liveChaserBallZ")) as f32,
    ];
    assert_eq!(old[0].2, expected);
    assert!([[583., 199.], [584., 197.], [583., 198.]].contains(&expected));
    assert_eq!(old[0].1, session.world().var("liveChaserFrame") as u32);
    session.play_to(140.);
    assert!(layers(&session)[0].2[0] < old[0].2[0] - 15.);
    session.play_to(180.);
    session.drain_events();
    assert!(layers(&session).is_empty());
    session.play_to(410.);
    assert!(layers(&session).is_empty());
    session.play_to(480.);
    let born = session.world().var("liveChaserBorn");
    assert!((430.0..480.).contains(&born));
    let switch = born + session.world().var("liveChaserLoop");
    assert_eq!(layers(&session)[0].0, START);
    session.play_to(switch - 0.5);
    session.drain_events();
    let list = layers(&session);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].0, START);
    assert_eq!(list[0].1, 4);
    assert_eq!(list[1].0, FOLLOW);
    assert_eq!(list[1].2, [list[0].2[0], list[0].2[1] + 1.]);
    session.play_to(switch + 0.5);
    let list = layers(&session);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].0, LOOP);
    assert_eq!(list[0].1, 0);
    assert_eq!(list[1].0, FOLLOW);
    session.play_to(2000.);
    assert_eq!(layers(&session).len(), 1);
    assert_eq!(layers(&session)[0].0, LOOP);
    session.reset();
    assert_eq!(layers(&session), before);
    let mut empty = scene;
    empty.options["targets"] = serde_json::json!([]);
    let mut rejected = Session::new(media, empty).unwrap();
    rejected.play_to(800.);
    assert!(!rejected.world().flag("liveChaser"));
    assert_eq!(layers(&rejected).len(), 1);
    assert_eq!(layers(&rejected)[0].0, LOOP);
}
