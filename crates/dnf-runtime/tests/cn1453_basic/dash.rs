use super::{Arc, MEDIA, Scenario, Session, SkillKey, hits, json, recover, tap};

fn trial(follow: bool, target: bool) -> Session {
    let mut sc = Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    sc.options["targets"] = if target {
        json!([{"dx":155., "mode":"lock", "fixed":true}])
    } else {
        json!([])
    };
    let mut s = Session::new(Arc::clone(&MEDIA), sc).unwrap();
    let (up, run, x) = if follow {
        (53.37, 115.06, 208.02) // K01-41332-dash
    } else {
        (51.96, 113.85, 190.65) // K02-40088-dashone
    };
    s.input("right", true);
    s.advance(up);
    s.input("right", false);
    s.advance(run - up);
    s.input("right", true);
    s.advance(x - run);
    tap(&mut s, "X");
    assert_eq!(s.world().active().unwrap().stage.motion, "dashAttack");
    s.advance(76.);
    s.input("right", false);
    if follow {
        s.advance(409.81 - x - 76.);
        tap(&mut s, "X");
        s.advance(8.);
        assert_eq!(s.world().active().unwrap().skill(), 289);
    }
    s
}

#[test]
fn dash_keeps_running_until_attack_move_then_brakes_at_stop_attack_move() {
    let mut s = trial(false, true);
    let start = s.initial_pose().x;
    let moved = s.world().actor().pose.x - start;
    assert!((moved - 70.).abs() < 4., "{moved}");
    s.advance(46.);
    let touch = s.world().actor().pose.x - start;
    // K02 reaches +95.83 at 328.97 ms. The last visible position
    // before the pause is +102.92 at 341.47 ms. Constrain the approach
    // and the stop separately from the final displacement.
    assert!((95.8..=103.).contains(&touch), "{touch}");
    let t = s.world().active().unwrap();
    assert!((t.elapsed - t.frame_start(3)).abs() <= 4.);
    assert!(t.freeze > 0.);
    s.advance(10.);
    assert_eq!(s.world().actor().pose.x - start, touch);
    recover(&mut s);
    let dx = s.world().actor().pose.x - start;
    assert!((dx - 152.92).abs() < 3., "{dx}");
    assert_eq!(hits(&s), [(174, "dash_attack")]);
}

#[test]
fn second_upper_brakes_from_the_handoff_and_stops_only_on_real_contact() {
    for target in [true, false] {
        let mut s = trial(true, target);
        let t = s.world().active().unwrap();
        let origin = t.from.x;
        let start = t.start;
        s.advance(86.);
        let before = s.world().actor().pose.x;
        s.advance(36.);
        let after = s.world().actor().pose.x;
        if target {
            assert_eq!(before, after);
        } else {
            assert!(after > before);
        }
        recover(&mut s);
        let dx = s.world().actor().pose.x - origin;
        let duration = s.world().now() - start;
        assert!((dx - 32.08).abs() < 1., "{dx}");
        if target {
            let total = s.world().actor().pose.x - s.initial_pose().x;
            assert!((total - 172.92).abs() < 4., "{total}");
            assert!((duration - 369.58).abs() <= 10., "{duration}");
            assert_eq!(hits(&s), [(174, "dash_attack"), (289, "attack")]);
        } else {
            assert!((duration - 290.91).abs() <= 10., "{duration}");
            assert!(hits(&s).is_empty());
        }
    }
}
