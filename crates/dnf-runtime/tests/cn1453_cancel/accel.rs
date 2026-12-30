//! K08a-YG1100. The shortcut landed after WillOfFistCancelTiming
//! but before the finish object. Its original clock runs through G.
use super::{MEDIA, Scenario, Session, json, key, press, start};
use dnf_sim::world::EventKind;
use std::sync::Arc;

const SHORTCUT: f64 = 1122.7113;
const FINISH: u32 = 109128449;

fn tail(next: Option<u32>, precharged: bool) -> Vec<(String, f64)> {
    let mut s = Session::new(Arc::clone(&MEDIA), Scenario::new(key(315), 0).unwrap()).unwrap();
    if precharged {
        s.advance(35020.);
        assert!(s.world().flag("infighterAggressive"));
    }
    let start = s.world().now();
    assert!(press(&mut s, 315, 0));
    let original = s.world().active().unwrap().origin.cast;
    s.advance(SHORTCUT);
    assert!(
        s.world()
            .objects()
            .iter()
            .all(|o| o.track.object != Some(FINISH))
    );
    let pose = s.world().actor().pose;
    if let Some(id) = next {
        if id == 288 {
            s.input("right", true);
        }
        assert!(press(&mut s, id, 0));
        assert_eq!(s.world().active().unwrap().skill(), id);
    }
    while s.world().now() - start < 1390. {
        if let Some(o) = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(FINISH))
        {
            assert_eq!(o.track.origin.cast, original);
            assert_eq!(o.track.pose.x, pose.x + 70. * f64::from(pose.dir));
            assert_eq!(o.track.pose.y, pose.y);
            assert_eq!(o.track.pose.z, pose.z + 70.);
            assert_eq!(o.track.pose.dir, pose.dir);
            if next == Some(288) {
                assert!(s.world().actor().pose.x > pose.x);
            }
            s.advance(20.);
            assert!(
                s.world()
                    .screen_flashes(false)
                    .any(|(color, _)| color == [0, 0, 0, 239])
            );
            break;
        }
        s.advance(4.);
    }
    s.advance(3400.);
    let mut entity = None;
    let mut events = Vec::new();
    let mut pulses = 0;
    for e in s
        .events()
        .iter()
        .filter(|e| e.cast == original && e.time > start + SHORTCUT)
    {
        let label = match &e.kind {
            EventKind::Register { object: FINISH, .. } => {
                assert!(entity.replace(e.entity).is_none());
                "register".to_owned()
            }
            EventKind::Write {
                damage_input: Some(_),
                ..
            } => {
                assert_eq!(Some(e.entity), entity);
                assert_eq!(e.skill, key(315));
                pulses += 1;
                "pulse".to_owned()
            }
            EventKind::FxCreate { path } => path.clone(),
            EventKind::Voice { key, .. } if key.contains("ACCEL_DRIVE") => key.clone(),
            _ => continue,
        };
        events.push((label, e.time - start));
    }
    assert_eq!(pulses, 3, "{next:?} {events:?}");
    assert!(events.iter().any(|(tag, _)| tag.contains("ACCEL_DRIVE_02")));
    assert!(s.world().active().is_none());
    events
}

#[test]
fn early_handoff_preserves_the_finish_cues_at_the_original_rate() {
    for precharged in [false, true] {
        let baseline = tail(None, precharged);
        for next in [302, 288] {
            let retained = tail(Some(next), precharged);
            assert_eq!(retained.len(), baseline.len());
            for ((label, at), (expected, time)) in retained.iter().zip(&baseline) {
                assert_eq!(label, expected);
                assert!((at - time).abs() <= 10., "{label} {at} {time}");
            }
        }
    }
}

#[test]
fn ordinary_interrupt_or_early_weaving_cannot_create_a_finish() {
    for manual in [false, true] {
        let mut s = start(315, 0, false, json!({}));
        s.advance(if manual { SHORTCUT } else { 120. });
        if manual {
            assert!(s.input("cancel", true));
        } else {
            assert!(press(&mut s, 288, 0));
        }
        s.advance(2500.);
        assert!(
            s.events()
                .iter()
                .all(|e| !matches!(e.kind, EventKind::Register { object: FINISH, .. }))
        );
    }
}

#[test]
fn precharged_accel_drive_keeps_its_finish_object_on_the_release_clock() {
    // C53/MISS51 time the red/blue crossing from state_enter.
    // K13/K39 onlyY include the queued-key delay before state_enter.
    for next in [None, Some(302), Some(288)] {
        let events = tail(next, true);
        let registered = events.iter().find(|(tag, _)| tag == "register").unwrap().1;
        for cue in ["ACCEL_DRIVE_02", "ACCEL_DRIVE_FINISH", "bgglow_01.ani"] {
            let mut times = events.iter().filter(|(name, _)| name.contains(cue));
            let at = times.next().unwrap().1;
            assert!((registered - at).abs() <= 10., "{cue} {registered} {at}");
            assert!(times.next().is_none());
        }
        for observed in [1297.2976, 1298.8284] {
            assert!(
                (registered - observed).abs() <= 10.,
                "{next:?} finish registration {registered}"
            );
        }
    }
}

#[test]
fn accel_drive_release_is_sampled_before_entry_for_both_contact_and_whiff() {
    // C43, MISS52, C53, MISS51. The visible red/blue line and state_exit
    // share the same state_enter origin for all four trials.
    for (released, hit, line, idle) in [
        (false, true, 1327.039, 2033.828),
        (false, false, 1331.352, 2032.512),
        (true, true, 1297.298, 1984.889),
        (true, false, 1298.828, 1981.160),
    ] {
        let mut scene = Scenario::new(key(315), 0).unwrap();
        if !hit {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        if released {
            s.advance(35020.);
        }
        let start = s.world().now();
        assert_eq!(s.world().flag("infighterAggressive"), released);
        assert!(press(&mut s, 315, 0));
        assert!(s.world().flag("infighterAggressive"));
        while s.world().active().is_some() && s.world().now() - start < 2200. {
            s.advance(2.);
        }
        let close = |actual: f64, expected: f64| {
            assert!(
                (actual - expected).abs() <= 10.,
                "{released} {hit} {actual} {expected}"
            );
        };
        close(s.world().now() - start, idle);
        let mut shots = Vec::new();
        let mut finish = Vec::new();
        let mut fx = Vec::new();
        for e in s.events() {
            let t = e.time - start;
            match &e.kind {
                EventKind::Voice { key, .. } if key == "R_INFIGHTER_F_ACCEL_DRIVE_SHOT" => {
                    shots.push(t)
                }
                EventKind::Register { object: FINISH, .. } => finish.push(t),
                EventKind::FxCreate { path } => fx.push((path, t)),
                _ => {}
            }
        }
        assert_eq!(finish.len(), 1);
        close(finish[0], line);
        assert_eq!(shots.len(), 3);
        assert_eq!(s.report().hits.len(), if hit { 3 } else { 0 });
        // The three spectra start at frames 8, 9 and 12. Only the
        // first starts together with its corresponding front effect.
        for (n, raw, spectrum, front) in [
            (0, 700., 700., "front1st_"),
            (1, 850., 750., "front2nd_"),
            (2, 1000., 900., "front3rd_"),
        ] {
            close(shots[n], idle * raw / 2450.);
            let mut count = 0;
            for (_, time) in fx.iter().filter(|(path, _)| path.contains(front)) {
                close(*time, shots[n]);
                count += 1;
            }
            assert_eq!(count, 2);
            let suffix = format!("spectrum{}_body.ani", n + 1);
            let mut layers = fx.iter().filter(|(path, _)| path.ends_with(&suffix));
            close(layers.next().unwrap().1, idle * spectrum / 2450.);
            assert!(layers.next().is_none());
        }
    }
}
