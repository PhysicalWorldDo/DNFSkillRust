//! Trial 7142 K01, K02 and K03, anchored at the first visible stance.
use super::{Session, SkillKey, hits, json, practice, recover, tap};
use dnf_sim::world::EventKind;

fn starts(s: &Session) -> Vec<f64> {
    s.events()
        .iter()
        .filter_map(|e| {
            (e.skill.id == 174 && matches!(e.kind, EventKind::Begin { .. })).then_some(e.time)
        })
        .collect()
}

fn ends(s: &Session) -> Vec<f64> {
    s.events()
        .iter()
        .filter_map(|e| {
            (e.skill.id == 174 && matches!(e.kind, EventKind::End { reason: "complete" }))
                .then_some(e.time)
        })
        .collect()
}

#[test]
fn a_short_x_recovers_normally_but_a_queued_press_chains_once() {
    let mut single = practice(json!({}));
    tap(&mut single, "X");
    recover(&mut single);
    let ms = ends(&single)[0];
    // K02-single: first stance at 25.58 and idle at 283.90.
    assert!((ms - 258.32).abs() <= 10., "{ms}");
    let mut queued = practice(json!({}));
    tap(&mut queued, "X");
    queued.advance(80.);
    tap(&mut queued, "X");
    tap(&mut queued, "X");
    recover(&mut queued);
    assert_eq!(hits(&queued), [(174, "attack1"), (174, "attack2")]);
    assert!((starts(&queued)[1] - 170.8).abs() <= 10.);
}

#[test]
fn final_fist_recovers_fully_even_if_tapped_twice() {
    let mut s = practice(json!({}));
    let mut prev = 0.;
    // K01: the two presses within attack4 do not start the next cycle.
    for (at, up) in [
        (0., 66.46),
        (159.16, 236.64),
        (331.40, 408.88),
        (501., 577.65),
        (670.37, 746.25),
        (839.06, 916.07),
        (1008.09, 1086.16),
        (1180.59, 1257.93),
    ] {
        s.advance(at - prev);
        s.input("X", true);
        s.advance(up - at);
        s.input("X", false);
        prev = up;
    }
    recover(&mut s);
    let slots: Vec<_> = hits(&s).into_iter().map(|v| v.1).collect();
    assert_eq!(
        slots,
        [
            "attack1", "attack2", "attack3", "attack4", "attack1", "attack2"
        ]
    );
}

#[test]
fn sustained_x_matches_nine_visible_cycles_and_the_hud_thresholds() {
    let mut s = practice(json!({"310":0}));
    assert!(s.input("X", true));
    s.advance(8708.5);
    s.input("X", false);
    recover(&mut s);
    let begin = starts(&s);
    let end = ends(&s);
    assert_eq!(begin.len(), 36, "{begin:?}");
    assert_eq!(hits(&s).len(), 36);
    assert_eq!(s.world().var("infighterTension"), 360.);
    for (i, (&a, &b)) in begin.iter().zip(&end).enumerate() {
        // Medians for nine independent body cycles in K03-37404.
        let duration = [170.816, 170.805, 170.841, 433.318][i % 4];
        assert!((b - a - duration).abs() <= 10., "punch {i}: {a}->{b}");
        if let Some(&next) = begin.get(i + 1) {
            let gap = if i % 4 == 3 { 75.002 } else { 0. };
            assert!((next - b - gap).abs() <= 10., "punch {i}: {b}->{next}");
        }
    }
}

#[test]
fn releasing_or_casting_during_the_idle_gap_cancels_auto_repeat() {
    for cast in [false, true] {
        let mut s = practice(json!({}));
        assert!(s.input("X", true));
        while ends(&s).len() < 4 {
            s.advance(4.);
            assert!(s.world().now() < 2000.);
        }
        assert!(s.world().active().is_none());
        if cast {
            assert!(s.press_skill(SkillKey::new(14, 5, 304), 0));
        } else {
            s.input("X", false);
        }
        s.advance(250.);
        assert_eq!(starts(&s).len(), 4);
        assert_eq!(s.world().active().map(|t| t.skill()), cast.then_some(304));
    }
}

#[test]
fn sustained_x_in_an_empty_room_keeps_the_same_cadence_without_hitstop() {
    // K04: 8700.5 ms held, exactly nine cycles. Only the 310 clock gained.
    let mut scene = super::Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(super::Arc::clone(&super::MEDIA), scene).unwrap();
    assert!(s.input("X", true));
    s.advance(8700.5);
    s.input("X", false);
    recover(&mut s);
    let begin = starts(&s);
    let end = ends(&s);
    assert_eq!(begin.len(), 36, "{begin:?}");
    assert!(hits(&s).is_empty());
    assert_eq!(
        s.world().var("infighterTension"),
        3000. + (s.world().now() / 1000.).floor() * 200.
    );
    for (i, (&a, &b)) in begin.iter().zip(&end).enumerate() {
        let duration = [170.818, 170.829, 170.843, 383.32][i % 4];
        assert!((b - a - duration).abs() <= 10., "empty punch {i}: {a}->{b}");
        if let Some(&next) = begin.get(i + 1) {
            let gap = if i % 4 == 3 { 124.997 } else { 0. };
            assert!(
                (next - b - gap).abs() <= 10.,
                "empty punch {i}: {b}->{next}"
            );
        }
    }
}
