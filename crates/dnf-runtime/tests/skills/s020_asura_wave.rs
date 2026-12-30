use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use serde_json::json;

const WAVE: SkillKey = SkillKey::new(0, 4, 20);

#[test]
fn thunder_arc_follows_the_sword_but_the_wave_keeps_its_own_clock() {
    for (dir, empty, hit) in [(1, false, true), (-1, false, false), (1, true, false)] {
        let mut scene = Scenario::new(WAVE, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            json!([])
        } else {
            json!([{"x":713,"y":255,"mode":"lock"}])
        };
        let mut s = Session::new(crate::media(), scene).unwrap();
        s.play_to(97.5);
        let arc = &s.world().effects()[0].track;
        assert!(
            arc.motion
                .clock
                .path
                .ends_with("/light_normalwaveslash.ani")
        );
        assert_eq!(arc.rate, s.world().active().unwrap().rate);
        assert_eq!(arc.pose.dir, dir);
        let wave = &s.world().objects()[0].track;
        assert_eq!((wave.object, wave.rate), (Some(38008), 1.));
        s.play_to(195.);
        assert!(s.world().effects().is_empty());
        assert!(s.world().active().is_some());
        s.play_to(750.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.releases.len(), 1);
        // 7142 layer_absent at 183.03–187.84 ms, return to idle at ~254 ms.
        assert!((r.releases[0].0 - 185.).abs() < 19.5);
        assert_eq!(r.end, [(253.5, 20, "complete".into())]);
        assert_eq!(
            r.hits.iter().filter(|h| h.2 == "attack").count(),
            usize::from(hit)
        );
        assert_eq!(
            r.hits.iter().filter(|h| h.2 == "lightning").count(),
            usize::from(hit)
        );
    }
}

#[test]
fn wave_request_during_the_first_swing_preserves_the_launched_brand() {
    // Two requests entered action 170 directly from action 8. These are
    // skill requests at the observed times, not a test of command recognition.
    for at in [122.92, 124.19] {
        let mut scene = Scenario::new(WAVE, 0).unwrap();
        scene.inputs.clear();
        let mut s = Session::new(crate::media(), scene).unwrap();
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(at);
        assert_eq!(s.world().active().unwrap().stage.motion, "attack1");
        assert!(s.press_skill(WAVE, 0));
        s.input("A", false);
        assert_eq!(s.world().active().unwrap().stage.motion, "10");
        s.advance(750.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.end[0].2, "chain");
        assert_eq!(r.end[1].1, 20);
        assert_eq!(
            r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
            [38016, 38008]
        );
        assert_eq!(r.costs.len(), 1);
        assert!(s.world().active().is_none());
    }
}

#[test]
fn failed_wave_does_not_interrupt_the_current_action() {
    for (button, mp, reason) in [("X", 0, "mp"), ("A", 10000, "busy")] {
        let mut scene = Scenario::new(WAVE, 0).unwrap();
        scene.inputs.clear();
        scene.options["mp"] = mp.into();
        let mut s = Session::new(crate::media(), scene).unwrap();
        if button == "X" {
            assert!(s.input("X", true));
        } else {
            assert!(s.press_skill(SkillKey::new(0, 4, 1), 0));
        }
        s.input(button, false);
        s.advance(124.);
        let cast = s.world().active().unwrap().origin.cast;
        assert!(!s.press_skill(WAVE, 0));
        assert_eq!(s.world().active().unwrap().origin.cast, cast);
        assert_eq!(s.report().refused[0].1, reason);
        assert_eq!(s.world().cooldown(20), 0.);
    }
}
