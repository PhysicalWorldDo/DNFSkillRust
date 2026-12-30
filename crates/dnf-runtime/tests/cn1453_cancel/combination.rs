//! Native K251/K256–259. The queue, the start of the final swing,
//! and the recovery marker on contact are three different windows.
use super::*;
use dnf_sim::world::EventKind;

fn writes(s: &Session) -> Vec<u32> {
    s.events()
        .iter()
        .filter_map(|e| {
            matches!(
                e.kind,
                EventKind::Write {
                    damage_input: Some(_),
                    ..
                }
            )
            .then_some(e.skill.id)
        })
        .collect()
}

#[test]
fn a_shortcut_after_the_straight_is_a_new_cast_even_before_hit_stop_ends() {
    // Compare independent keys on Skasa, once with and once without the
    // evolution. K256 and K258: all leave the final punch intact.
    for (vp, next, count) in [
        (0, 292, 3),
        (0, 294, 1),
        (0, 301, 3),
        (2, 292, 3),
        (2, 294, 1),
        (2, 298, 4),
        (2, 301, 3),
    ] {
        let mut s = start(304, vp, false, json!({}));
        s.advance(800.);
        let t = s.world().active().unwrap();
        assert!(t.freeze > 0. && t.index == 2 && t.frame >= 2);
        assert_eq!(writes(&s), [304; 3]);
        let cooldown = s.world().ready_at(304);
        assert!(press(&mut s, next, 0), "VP{vp} -> {next}");
        let t = s.world().active().unwrap();
        assert_eq!(t.skill(), next);
        assert!(!t.request().linked);
        assert_eq!(s.world().ready_at(304), cooldown);
        s.advance(2200.);
        let expected = [304; 3].into_iter().chain(std::iter::repeat_n(next, count));
        assert!(writes(&s).into_iter().eq(expected), "VP{vp} -> {next}");
        assert!(s.world().active().is_none());
    }
}

#[test]
fn a_late_queue_miss_is_not_replayed_at_the_cancel_marker() {
    for (vp, ms, next) in [
        (2, 695., 294),
        (2, 735., 294),
        (0, 735., 294),
        (0, 755., 294),
        (2, 180., 292),
        (0, 515., 301),
    ] {
        let mut s = start(304, vp, false, json!({}));
        s.advance(ms);
        let mp = s.world().actor().mp;
        assert!(!press(&mut s, next, 0), "VP{vp} -> {next} at {ms}");
        s.advance(1700.);
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(next), 0.);
        assert_eq!(writes(&s), [304; 3]);
        assert_eq!(s.report().begin.len(), 1);
    }
    for levels in [json!({"284":0}), json!({"294":0})] {
        let mut s = start(304, 2, false, levels);
        s.advance(800.);
        assert!(!press(&mut s, 294, 0));
        assert_eq!(s.world().active().unwrap().skill(), 304);
    }
}

#[test]
fn the_last_valid_buffered_key_owns_the_handoff_and_the_other_stays_free() {
    // K257 hFS uses Body Blow. In hSF the additional straight instead
    // settles on the final hit of Blow Shot. Both pay only on handoff.
    for (first, last, count) in [(301, 294, 1), (294, 301, 3)] {
        let mut s = start(304, 2, false, json!({}));
        let mp = s.world().actor().mp;
        s.advance(160.);
        assert!(press(&mut s, first, 0));
        s.advance(190.);
        assert!(press(&mut s, last, 0));
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(first), 0.);
        assert_eq!(s.world().cooldown(last), 0.);
        s.advance(400.);
        let t = s.world().active().unwrap();
        assert_eq!(t.skill(), last);
        assert!(t.request().linked);
        assert!(s.world().actor().mp < mp);
        assert_eq!(s.world().cooldown(first), 0.);
        assert!(s.world().cooldown(last) > 0.);
        s.advance(1800.);
        let expected = [304, 304]
            .into_iter()
            .chain(std::iter::repeat_n(last, count))
            .chain([304]);
        assert!(writes(&s).into_iter().eq(expected));
    }
}

#[test]
fn normal_straight_unlocks_a_separate_cast_between_the_two_keyboard_samples() {
    // K259 hS755 is rejected above. At hS780 the straight has written,
    // and hG800 can start Hurricane Roll even though it is not a VP link.
    for (ms, id) in [(780., 294), (800., 302)] {
        let mut s = start(304, 0, false, json!({}));
        s.advance(ms);
        assert_eq!(writes(&s), [304; 3]);
        let old = s.world().ready_at(304);
        assert!(press(&mut s, id, 0));
        let t = s.world().active().unwrap();
        assert_eq!(t.skill(), id);
        assert!(!t.request().linked);
        assert_eq!(s.world().ready_at(304), old);
        assert!(s.world().cooldown(id) > 0.);
    }
}

#[test]
fn only_the_evolved_entry_refreshes_body_blow_before_the_next_key() {
    // K257 sHS. Body Blow is dark after the first S. The H press at
    // +1260 restores it, and +1450 buffers a new S without paying yet.
    for vp in [0, 1, 2] {
        let mut s = start(294, 0, false, json!({}));
        s.advance(1260.);
        let old = s.world().ready_at(294);
        assert!(s.world().cooldown(294) > 0.);
        assert!(press(&mut s, 304, vp));
        assert_eq!(s.world().cooldown(294) == 0., vp == 2);
        s.advance(190.);
        assert_eq!(press(&mut s, 294, 0), vp == 2);
        if vp == 2 {
            assert_eq!(s.world().cooldown(294), 0.);
            s.advance(1800.);
            assert_eq!(writes(&s), [294, 304, 304, 294, 304]);
            assert!(s.world().ready_at(294) > old);
        } else {
            assert_eq!(s.world().ready_at(294), old);
        }
    }
}
