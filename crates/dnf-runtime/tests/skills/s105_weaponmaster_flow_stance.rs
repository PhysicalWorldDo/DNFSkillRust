use dnf_catalog::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

fn stance(variant: u32) -> Session {
    let mut scene = Scenario::new(SkillKey::new(0, 1, 105), variant).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock"}]);
    // Manual input below. In particular, the demo presses linked at 150 ms.
    scene.inputs.clear();
    Session::new(crate::media(), scene).unwrap()
}

fn enter(s: &mut Session) {
    assert!(s.press_skill(s.scene().key, s.scene().variant()));
    s.advance(39.);
    assert!(s.input("A", false));
}

#[test]
fn released_stance_keeps_the_single_cel_with_and_without_a_target() {
    let base = stance(0);
    for empty in [false, true] {
        let mut scene = base.scene().clone();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(base.media().clone(), scene).unwrap();
        enter(&mut s);
        // Four 7142 recordings still submit frame 0 in action 64 at
        // the end of the 6200 ms window. There is no observed exit time.
        for time in [150., 3990., 4050., 6200.] {
            s.play_to(time);
            let track = s.world().active().expect("stance ended without input");
            assert_eq!((track.skill(), track.frame, track.rate), (105, 0, 1.));
            assert_eq!(track.stage.motion, "106");
        }
        let r = s.report();
        assert_eq!(r.begin, [(0., 105)]);
        assert!(r.end.is_empty() && r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/flowmindstay.ani"));
        assert_eq!(r.actor[..3], [613., 255., 0.]);
        assert!(r.hits.is_empty() && r.contacts.is_empty() && r.objects.is_empty());
        assert!(r.effects.is_empty() && r.releases.is_empty());
        assert_eq!(
            r.voices,
            [(0., "FLOW_MIND_READY".into()), (0., "SM_GUARD".into())]
        );
    }
}

#[test]
fn all_four_manual_links_can_replace_the_held_stance_after_four_seconds() {
    for (variant, next) in [(0, 107), (1, 108), (2, 109), (3, 110)] {
        let mut s = stance(variant);
        enter(&mut s);
        s.play_to(5000.);
        assert!(s.input("linked", true));
        assert!(s.input("linked", false));
        let r = s.report();
        assert_eq!(s.world().active().unwrap().skill(), next);
        assert_eq!(r.begin.len(), 2);
        assert_eq!(r.end, [(r.begin[1].0, 105, "chain".into())]);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn force_before_entry_and_after_cancel_does_not_spend_or_apply_a_buff() {
    let mut s = stance(3);
    for entered in [false, true] {
        if entered {
            enter(&mut s);
            s.play_to(5100.);
            assert!(s.input("A", true));
            s.input("A", false);
            assert_eq!(s.report().end[0].2, "cancelled");
        }
        let mp = s.world().actor().mp;
        assert!(!s.input("linked", true));
        s.input("linked", false);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(110), 0.);
        assert!(!s.world().has("force"));
    }
    assert_eq!(s.report().begin, [(0., 105)]);
}

#[test]
fn basic_attack_cancels_and_reentry_and_reset_clear_the_stance() {
    let mut s = stance(0);
    enter(&mut s);
    s.play_to(5200.);
    assert!(!s.press_skill(SkillKey::new(0, 1, 46), 0));
    assert_eq!(s.world().active().unwrap().skill(), 105);
    assert!(s.input("X", true));
    s.input("X", false);
    assert_eq!(s.world().active().unwrap().stage.name, "basic");
    s.advance(1200.);
    assert!(s.world().active().is_none());
    s.input("left", true);
    s.advance(100.);
    s.input("left", false);
    assert!(s.world().actor().pose.x < 613.);
    enter(&mut s);
    assert_eq!(s.world().active().unwrap().skill(), 105);
    s.reset();
    assert!(s.world().active().is_none() && s.report().begin.is_empty());
    assert_eq!(s.world().cooldown(105), 0.);
    enter(&mut s);
}

#[test]
fn insufficient_mp_and_early_recast_leave_the_actor_idle() {
    let base = stance(0);
    let mut scene = base.scene().clone();
    scene.options["mp"] = json!(19);
    let mut s = Session::new(base.media().clone(), scene.clone()).unwrap();
    assert!(!s.input("A", true));
    assert_eq!(s.world().actor().mp, 19);
    assert_eq!(s.world().cooldown(105), 0.);
    assert!(s.world().active().is_none());

    scene.options["mp"] = json!(40);
    let mut s = Session::new(base.media().clone(), scene).unwrap();
    enter(&mut s);
    assert!(s.input("A", true));
    s.input("A", false);
    assert!(!s.input("A", true));
    s.input("A", false);
    assert_eq!(s.world().actor().mp, 20);
    assert!(s.world().active().is_none());
    assert_eq!(s.report().refused[0].1, "cooldown");
    s.advance(1000.);
    enter(&mut s);
    assert_eq!(s.world().actor().mp, 0);
}
