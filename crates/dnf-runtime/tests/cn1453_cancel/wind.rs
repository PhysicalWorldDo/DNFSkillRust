//! Captured WindFront, WindBack and WindBottom have identical 60 ms
//! clocks and anchors. The starting wave and smoke do not loop.
use super::{MEDIA, Scenario, Session, json, key, press, seek};
use std::sync::Arc;

fn run(vp: u32, dir: i32, release: bool, hit: bool) -> Session {
    let mut cfg = Scenario::new(key(302), vp).unwrap();
    cfg.options["dir"] = json!(dir);
    if !hit {
        cfg.options["targets"] = json!([]);
    }
    let mut s = Session::new(Arc::clone(&MEDIA), cfg).unwrap();
    if release {
        s.advance(35020.);
    }
    assert!(press(&mut s, 302, vp));
    s
}

fn area(s: &Session) -> impl Iterator<Item = &dnf_sim::world::Track> {
    s.world()
        .effects()
        .iter()
        .map(|e| &e.track)
        .filter(|t| t.motion.clock.path.contains("athurricanerollarea"))
}

fn wind(s: &Session) -> impl Iterator<Item = &dnf_sim::world::Track> {
    area(s).filter(|t| t.motion.clock.looped)
}

#[test]
fn start_uses_the_marker_and_only_three_wind_layers_follow_steering() {
    // K95, K96, K97: even after several hundred pixels of travel the
    // active vortex is still 60 screen pixels ahead of the actor.
    for (vp, dir, axis, charged) in [
        (0, 1, "right", true),
        (0, 1, "left", false),
        (0, 1, "up", false),
        (1, -1, "left", false),
    ] {
        let mut s = run(vp, dir, charged, false);
        seek(&mut s, 0, 3);
        assert_eq!(area(&s).count(), 0);
        seek(&mut s, 0, 4);
        let body = s.world().active().unwrap();
        assert_eq!(
            body.marker(4, "create area effect").unwrap(),
            &[25., 0., 0.]
        );
        let origin = body.pose;
        let x = origin.x + f64::from(dir) * 25.;
        assert_eq!(area(&s).count(), 5);
        for t in area(&s) {
            assert_eq!(t.pose.x, x);
            assert_eq!(t.pose.dir, dir);
            assert_eq!(t.scale, if vp == 1 { 1.5 } else { 1. });
            assert_eq!(t.rate, 1.);
        }
        s.advance(168.);
        assert!(s.input(axis, true));
        s.advance(176.);
        let point = s.world().actor().pose;
        assert_ne!((point.x, point.y), (origin.x, origin.y));
        assert_eq!(wind(&s).count(), 3);
        for t in wind(&s) {
            assert_eq!(t.pose.x, point.x + f64::from(dir) * 25.);
            assert_eq!(t.pose.y, point.y);
        }
        assert!(
            area(&s)
                .filter(|t| !t.motion.clock.looped)
                .all(|t| t.pose.x == x && t.pose.y == origin.y)
        );
    }
}

#[test]
fn loop_survives_the_first_pass_and_fades_from_the_actual_finisher() {
    // C13 at 1056/1173, MISS35 at 1388, C03/C19 after 760, MISS37
    // after 694. K94 shortens the barrage with C at 625.908 ms.
    for (vp, hit, charged, jump, repeated) in [
        (0, true, false, false, false),
        (0, false, false, false, false),
        (1, true, false, false, false),
        (1, false, false, false, false),
        (0, false, true, true, false),
        (0, false, false, false, true),
    ] {
        let mut s = run(vp, 1, charged, hit);
        if jump {
            s.advance(625.908);
            assert!(s.input("jump", true));
            s.input("jump", false);
        } else if repeated {
            s.advance(304.);
            assert!(s.input("A", true));
            s.input("A", false);
        } else if vp == 0 {
            s.advance(1056.);
            assert_eq!(wind(&s).count(), 3);
            assert!(wind(&s).all(|t| t.frame == 15));
            s.advance(117.);
            assert!(wind(&s).all(|t| t.frame == 0));
        }
        seek(&mut s, 2, 2);
        assert_eq!(wind(&s).count(), 3);
        assert!(wind(&s).all(|t| t.draw_alpha == 255));
        for _ in 0..20 {
            if s.world().active().unwrap().frame >= 3 {
                break;
            }
            s.advance(4.);
        }
        let body = s.world().active().unwrap();
        assert_eq!(body.frame, 3);
        assert!(body.marker(3, "end area effect").is_some());
        s.advance(148.);
        assert_eq!(wind(&s).count(), 3);
        assert!(wind(&s).all(|t| (124..=134).contains(&t.draw_alpha)));
        s.advance(144.);
        assert_eq!(wind(&s).count(), 3);
        s.advance(12.);
        assert_eq!(wind(&s).count(), 0);
    }
}

#[test]
fn interrupted_wind_stays_in_place_and_does_not_erase_the_next_charge() {
    let mut s = run(1, 1, false, false);
    s.advance(340.);
    let old = s.world().active().unwrap().origin.cast;
    let x = wind(&s).next().unwrap().pose.x;
    s.input("right", true);
    assert!(press(&mut s, 288, 0));
    s.advance(80.);
    assert!(s.world().actor().pose.x > x - 25.);
    assert!(wind(&s).all(|t| t.pose.x == x && t.draw_alpha < 255));
    s.input("right", false);
    assert!(press(&mut s, 302, 1));
    s.advance(164.);
    assert_eq!(wind(&s).filter(|t| t.origin.cast == old).count(), 3);
    assert_eq!(
        wind(&s)
            .filter(|t| t.origin.cast != old && t.draw_alpha == 255)
            .count(),
        3
    );
    s.advance(80.);
    assert_eq!(wind(&s).count(), 3);
    assert!(wind(&s).all(|t| t.origin.cast != old && t.draw_alpha == 255));
    s.advance(1800.);
    assert_eq!(area(&s).count(), 0);
}

#[test]
fn hurricane_hand_lines_start_with_a_and_stay_at_each_punch_origin() {
    // K95/96/97, MISS35, C13 and both VP1 captures: NewHandLine.img
    // cels 0-5 (A) and 6-11 (B) stay at the previous world position.
    // VP1 enlarges the field and uppercut, leaving the fists unscaled.
    for (vp, dir, axis, pressed, charged, hit) in [
        (0, 1, "right", 319.0848, true, false),
        (0, 1, "left", 312.2415, false, false),
        (0, 1, "up", 313.874, false, false),
        (0, -1, "", 0., false, false),
        (0, 1, "", 0., false, true),
        (1, 1, "", 0., false, true),
        (1, 1, "", 0., false, false),
    ] {
        let mut s = run(vp, dir, charged, hit);
        let start = s.world().now();
        let mut moving = false;
        let mut spawned = std::collections::BTreeMap::new();
        let mut weapon_lines = std::collections::BTreeMap::new();
        for _ in 0..510 {
            let w = s.world();
            let now = w.now() - start;
            let p = w.actor().pose;
            for t in w.effects().iter().map(|fx| &fx.track) {
                let path = &t.motion.clock.path;
                if !path.contains("athurricanerollattack") {
                    continue;
                }
                let letter = if path.contains("attacka_") {
                    'A'
                } else {
                    assert!(path.contains("attackb_"));
                    'B'
                };
                // NewWeaponLine01 is a parallel, independently scaled
                // layer. The hand/dust ALS never imports the _02 clip.
                let (instances, scale) = if path.ends_with("_02.ani") {
                    (&mut weapon_lines, if vp == 1 { 1.5 } else { 1. })
                } else {
                    assert!(path.ends_with("_01.ani"));
                    (&mut spawned, 1.)
                };
                let (_, x, y, role) = *instances
                    .entry(t.origin.entity)
                    .or_insert((now, p.x, p.y, letter));
                assert_eq!((t.pose.x, t.pose.y, t.pose.z, t.pose.dir), (x, y, 0., dir));
                assert_eq!((role, t.rate, t.scale), (letter, 1., scale));
                assert_eq!(t.motion.clock.duration_ms, 360.);
            }
            if now + 4. >= pressed && !moving && !axis.is_empty() {
                s.advance(pressed - now);
                assert!(s.input(axis, true));
                moving = true;
                s.advance(now + 4. - pressed);
            } else {
                s.advance(4.);
            }
        }
        let punches: String = spawned.values().map(|v| v.3).collect();
        assert_eq!(punches, if vp == 1 { "ABA" } else { "ABABABA" });
        assert!(spawned.values().eq(weapon_lines.values()));
        if !hit && !axis.is_empty() {
            let (body, native) = match axis {
                "right" => (16.8191, [154.3252, 291.81, 491.81]),
                "left" => (23.8739, [165.5337, 311.36, 528.04]),
                _ => (13.9732, [163.981, 305.63, 513.97]),
            };
            for (event, reference) in spawned.values().zip(native) {
                assert!(
                    (event.0 - (reference - body)).abs() <= 10.,
                    "{axis}: {} vs {}",
                    event.0,
                    reference - body
                );
            }
        }
    }
}

#[test]
fn vp2_projects_three_shots_from_a_stationary_actor() {
    // C01/C25, UI2 and UI5C with a bag, MISS30 and EMPTY159 without
    // one: the title relative to a fixed room landmark stays in place.
    for (dir, hit, input) in [
        (1, true, None),
        (1, false, None),
        (-1, false, None),
        (1, true, Some("right")),
        (1, true, Some("left")),
    ] {
        let mut s = run(2, dir, false, hit);
        let start = s.world().actor().pose;
        let mut shots = 0;
        for _ in 0..220 {
            // K165/K166 hold a direction after entering this cast.
            // Neither moves until normal walking resumes.
            if let Some(axis) = input
                && s.world().now() == 56.
            {
                assert!(s.input(axis, true));
            }
            let Some(t) = s.world().active() else { break };
            let p = s.world().actor().pose;
            assert_eq!((p.x, p.y, p.dir), (start.x, start.y, dir));
            let markers = ["1stShot", "2ndShot", "3rdShot"];
            if let Some(name) = markers.get(shots)
                && let Some(pos) = t.marker(t.frame, name)
            {
                assert_eq!(pos, &[50., 0., 0.]);
                shots += 1;
            }
            s.advance(4.);
        }
        assert!(s.world().active().is_none());
        assert_eq!(shots, 3);
        let end = s.world().actor().pose;
        assert_eq!(end.y, start.y);
        assert_eq!(s.report().contacts.len(), if hit { 3 } else { 0 });
        if let Some(axis) = input {
            // A hit can finish on a collision substep. Only the idle
            // remainder of the last world step may resume walking.
            let sign = if axis == "right" { 1. } else { -1. };
            let idle_ms = s.world().now() - s.report().end[0].0;
            let walked = (end.x - start.x) * sign;
            assert!((walked - 0.19 * idle_ms).abs() < 0.001);
            s.advance(20.);
            assert!((s.world().actor().pose.x - end.x) * sign > 0.);
        } else {
            assert_eq!(end.x, start.x);
        }
    }
}
