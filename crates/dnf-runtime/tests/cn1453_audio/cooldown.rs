//! K169/K170: two W uses, then inputs immediately after and immediately
//! before charge recovery. The XML group permits explicit silence.
use super::{Arc, EventKind, Library, Media, Scenario, Session, SkillKey};
use serde_json::json;

const W: SkillKey = SkillKey::new(14, 5, 309);

fn setup(media: &Arc<Media>, seed: u32, lead: f64) -> Session {
    let mut scene = Scenario::new(W, 2).unwrap();
    scene.inputs.clear();
    scene.options["seed"] = json!(seed);
    let mut session = Session::new(media.clone(), scene).unwrap();
    session.advance(lead);
    // K170. The few seconds of lead allow the two paid attacks plus
    // passive pulses to trigger natural release before the third W.
    for (down, up) in [(0., 59.5979), (1705.0648, 1751.7676)] {
        session.advance(lead + down - session.world().now());
        assert!(session.press_skill(W, 2));
        session.advance(up - down);
        session.input("A", false);
    }
    session
}

#[test]
fn cooldown_xml_keeps_both_lines_and_the_null_slot() {
    let media = Media::embedded().unwrap();
    for prefix in ["INFIGHTER_F_VO_COOLTIME", "INFIGHTER_F_VO_TENSION_COOLTIME"] {
        let group = format!("R_{prefix}");
        let mut counts = [0; 3];
        for roll in 0..100 {
            let chosen = media.sound(&group, roll).unwrap();
            match chosen.keys.as_slice() {
                [] => counts[2] += 1,
                [line] if *line == format!("{prefix}_01") => counts[0] += 1,
                [line] if *line == format!("{prefix}_02") => counts[1] += 1,
                other => panic!("{group} {other:?}"),
            }
        }
        assert_eq!(counts, [15, 15, 70]);
    }
}

#[test]
fn rejected_shortcut_uses_current_release_state_without_paying() {
    let media = Arc::new(Media::embedded().unwrap());
    for (lead, at, state) in [(0., 3382., ""), (8000., 24945.5414, "TENSION_")] {
        for (seed, expected) in [(0, Some("01")), (5555, Some("02")), (20261220, None)] {
            let mut session = setup(&media, seed, lead);
            session.advance(lead + at - session.world().now());
            let w = session.world();
            assert_eq!(w.flag("infighterAggressive"), lead > 0.);
            let before = (w.actor().mp, w.recharge(309), w.last_cast_start(309));
            assert_eq!(before.1.unwrap().pending, 2);
            session.drain_events();
            assert!(!session.press_skill(W, 2));
            let w = session.world();
            assert_eq!(
                before,
                (w.actor().mp, w.recharge(309), w.last_cast_start(309))
            );
            let mut heard = None;
            let mut rejected = 0;
            for e in session.events() {
                match &e.kind {
                    EventKind::Input { .. } => continue,
                    EventKind::RejectCast { reason: "cooldown" } => rejected += 1,
                    EventKind::Voice { key, actual, .. } => {
                        assert_eq!(key, &format!("R_INFIGHTER_F_VO_{state}COOLTIME"));
                        assert!(heard.replace(actual.as_str()).is_none());
                    }
                    _ => panic!("{e:?}"),
                }
                assert_eq!((e.skill, e.cast, e.entity), (W, 0, 0));
                assert_eq!(e.time, w.now());
            }
            assert_eq!(rejected, 1);
            assert_eq!(
                heard.map(str::to_owned),
                expected.map(|s| format!("INFIGHTER_F_VO_{state}COOLTIME_{s}"))
            );
        }
    }
}

#[test]
fn early_w_cannot_change_the_first_recovered_attack() {
    let media = Arc::new(Media::embedded().unwrap());
    let mut results = Vec::new();
    for denied in [false, true] {
        let mut s = setup(&media, 5555, 8000.);
        s.advance(8000. + 24945.5414 - s.world().now());
        if denied {
            assert!(!s.press_skill(W, 2));
            s.input("A", false);
        }
        s.advance(8000. + 25013.7187 - s.world().now());
        s.drain_events();
        assert!(s.press_skill(W, 2));
        s.advance(1500.);
        let mut cues = Vec::new();
        for e in s.events() {
            match &e.kind {
                EventKind::Voice { key, actual, .. } => {
                    assert!(!key.contains("COOLTIME"));
                    cues.push((e.cast, key.clone(), actual.clone()));
                }
                EventKind::RejectCast { .. } | EventKind::Missing { .. } => panic!("{e:?}"),
                _ => {}
            }
        }
        assert!(!cues.is_empty());
        results.push(cues);
    }
    assert_eq!(results[0], results[1]);
}
