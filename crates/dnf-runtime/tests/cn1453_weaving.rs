//! 7142 weaving has two independent immunity intervals. The last pose
//! stays on screen after the actor becomes vulnerable again.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));
const WEAVING: SkillKey = SkillKey::new(14, 5, 288);

fn fresh() -> Session {
    let mut scene = Scenario::new(WEAVING, 0).unwrap();
    scene.options["targets"] = json!([]);
    scene.options["stepMs"] = json!(1);
    scene.options["x"] = json!(800.);
    scene.options["y"] = json!(251.);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(s.select(WEAVING, 0));
    s
}

fn weaving(directions: &[&str]) -> Session {
    let mut s = fresh();
    for key in directions {
        s.input(key, true);
    }
    assert!(s.press_skill(WEAVING, 0));
    s.input("A", false);
    for key in directions {
        s.input(key, false);
    }
    s
}

#[test]
fn frame_tail_is_vulnerable_after_the_stationary_or_directional_window() {
    // Weaving.skl PvE static data [0,1], 7142 skill book (ke188-288p2).
    for dir in [None, Some("up"), Some("right"), Some("left"), Some("down")] {
        let window = if dir.is_some() { 250. } else { 300. };
        let mut s = weaving(dir.as_slice());
        let hp = s.world().actor().hp;
        s.advance(window - 1.);
        s.input("damage", true);
        s.input("damage", false);
        assert_eq!(s.world().actor().hp, hp, "{dir:?} early");
        s.advance(1.);
        assert_eq!(s.world().active().unwrap().skill(), 288);
        s.input("damage", true);
        assert_eq!(s.world().actor().hp, hp - 100, "{dir:?} late");
        assert!(s.report().hits.is_empty());
    }
}

#[test]
fn weave_uses_the_pve_distance_on_both_axes_without_a_diagonal_penalty() {
    for (xs, ys, dx, dy) in [
        ("", "", 0., 0.),
        ("right", "", 230., 0.),
        ("left", "", -230., 0.),
        ("", "up", 0., -75.),
        ("", "down", 0., 75.),
        ("right", "up", 230., -75.),
    ] {
        let directions: Vec<_> = [xs, ys].into_iter().filter(|k| !k.is_empty()).collect();
        let mut s = weaving(&directions);
        let start = s.world().actor().pose;
        s.advance(415.);
        assert!(s.world().active().is_none());
        let end = s.world().actor().pose;
        assert_eq!((end.x - start.x, end.y - start.y), (dx, dy), "{xs}{ys}");
        assert!(s.report().hits.is_empty());
    }
}

#[test]
fn a_weave_brakes_on_both_axes_before_the_recovery_pose() {
    // K193 wRightUp. At 120 ms after the motion starts the hero
    // has already covered about 147 horizontally and 48 vertically.
    let mut s = weaving(&["right", "up"]);
    let start = s.world().actor().pose;
    for (dt, x, y) in [(120., 147.2, -48.), (90., 209.3, -68.25), (90., 230., -75.)] {
        s.advance(dt);
        let p = s.world().actor().pose;
        assert!(
            (p.x - start.x - x).abs() < 0.51,
            "x at {} ms",
            s.world().now()
        );
        assert!(
            (p.y - start.y - y).abs() < 0.51,
            "y at {} ms",
            s.world().now()
        );
    }
    assert!(s.world().active().is_some());
    s.advance(80.);
    assert_eq!(s.world().actor().pose.x - start.x, 230.);
    assert_eq!(s.world().actor().pose.y - start.y, -75.);
}

fn tap(s: &mut Session) -> bool {
    let result = s.press_skill(WEAVING, 0);
    s.input("A", false);
    result
}

fn check_pose(s: &Session, pose: &str) {
    let clip = &s.world().active().unwrap().motion.clock.path;
    assert!(
        clip.ends_with(&format!("atweaving{pose}_body.ani")),
        "{clip}"
    );
}

#[test]
fn stationary_weaves_alternate_on_actual_entries_even_across_a_turn() {
    // K254 stillA1..3 and K254L stillA4..6. One continuous session.
    let mut s = fresh();
    for (i, pose) in ["b", "a", "b", "a", "b", "a"].into_iter().enumerate() {
        if i == 3 {
            s.input("left", true);
            s.advance(55.);
            s.input("left", false);
            s.advance(50.);
        }
        assert!(tap(&mut s));
        assert_eq!(s.world().actor().pose.dir, if i < 3 { 1 } else { -1 });
        check_pose(&s, pose);
        s.advance(86.);
        assert!(!tap(&mut s));
        s.advance(s.world().cooldown(288) + 1.);
    }
    let mut pair = weaving(&[]);
    check_pose(&pair, "b");
    pair.advance(187.);
    assert!(tap(&mut pair));
    pair.advance(220.);
    check_pose(&pair, "a");
    pair.advance(pair.world().cooldown(288) + 1.);
    assert!(tap(&mut pair));
    check_pose(&pair, "b");
}

#[test]
fn a_second_press_uses_the_two_motion_markers_and_never_buys_a_third_dodge() {
    // K199-wPre*. Real key-down deltas in ms; 365 was past recovery.
    for (at, accepted) in [
        (86., false),
        (130., true),
        (187., true),
        (241., true),
        (328., true),
        (365., false),
    ] {
        let mut s = weaving(&[]);
        let cd = s.world().cooldown(288);
        let paid = s.world().actor().mp;
        s.advance(at);
        assert_eq!(tap(&mut s), accepted, "at {at}");
        if accepted && at <= 241. {
            s.advance(293. - at);
            assert_eq!(s.world().active().unwrap().index, 0);
        }
        s.advance(451. - s.world().now());
        if accepted {
            let t = s.world().active().expect("second weaving");
            assert_ne!(t.index, 0);
            assert!(t.stage.invincible);
            assert!(!tap(&mut s));
        } else {
            assert!(s.world().active().is_none());
        }
        assert_eq!(s.world().actor().mp, paid);
        assert!((cd - s.world().cooldown(288) - 451.).abs() < 0.01);
        s.advance(290.);
        assert!(s.world().active().is_none());
        assert_eq!(s.report().begin.len(), 1);
        assert!(s.report().hits.is_empty());
    }
}

#[test]
fn second_step_samples_direction_at_the_handoff_and_clears_the_first_slide() {
    // K199: wSoonBack released Left before the marker, wPushBack held it.
    for (direction, release, expected) in [
        ("left", true, 0.),
        ("left", false, -230.),
        ("right", false, 230.),
    ] {
        let mut s = weaving(&[]);
        let x = s.world().actor().pose.x;
        s.advance(156.);
        s.input(direction, true);
        s.advance(37.);
        assert!(tap(&mut s));
        s.advance(54.);
        if release {
            s.input(direction, false);
        }
        s.advance(114.);
        s.input(direction, false);
        s.advance(340.);
        assert!((s.world().actor().pose.x - x - expected).abs() < 0.01);
        assert!(s.world().active().is_none());
    }
    let mut s = weaving(&["right"]);
    let x = s.world().actor().pose.x;
    s.advance(188.);
    assert!(tap(&mut s));
    s.advance(132.);
    let first = s.world().actor().pose.x;
    assert!((first - x - 221.).abs() < 4.);
    s.advance(320.);
    assert_eq!(s.world().actor().pose.x, first);
}

#[test]
fn jump_cuts_a_slide_short_and_clears_its_queued_action() {
    let mut s = weaving(&["right"]);
    let x = s.world().actor().pose.x;
    s.advance(152.);
    assert!(tap(&mut s));
    let before = s.world().actor().pose;
    assert!((x + 155. ..x + 194.).contains(&before.x));
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(8.);
    assert!(s.world().active().is_none());
    assert_eq!(s.world().actor().pose.x, before.x);
    assert_eq!(s.world().actor().pose.z, 0.);
    s.advance(450.);
    assert_eq!(s.world().actor().pose.x, before.x);
    assert!(s.world().cooldown(288) > 0.);
    assert!(s.report().hits.is_empty());
}

#[test]
fn a_buffered_pair_preserves_the_native_first_pose_and_idle_intervals() {
    // K199 wPre126/174/245, first non-idle cel as origin. Direct 288
    // BAG191/AIR192 (335.995 / 339.007) have no second button.
    for (press_at, transition, idle) in [
        (130., 300., 637.5),
        (187., 300., 633.3),
        (241., 300., 637.5),
    ] {
        let mut s = weaving(&[]);
        s.advance(press_at);
        assert!(tap(&mut s));
        s.advance(405. - press_at);
        let start = s.world().active().unwrap().start;
        assert!((start - transition).abs() <= 10., "second pose at {start}");
        s.advance(320.);
        let end = s.report().end[0].0;
        assert!((end - idle).abs() <= 10., "idle at {end}, expected {idle}");
    }
    let mut s = weaving(&[]);
    s.advance(410.);
    for idle in [335.995, 339.007] {
        assert!((s.report().end[0].0 - idle).abs() <= 10.);
    }
}
