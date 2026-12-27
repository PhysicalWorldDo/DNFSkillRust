//! The 7142 captures exercise direct, unassisted leaps. Slash inputs, passive
//! toggles and follow-ups below also cover the Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const SWIFT: SkillKey = SkillKey::new(0, 1, 108);
const STANCE: SkillKey = SkillKey::new(0, 1, 105);

fn scene(variant: u32, dir: i32, empty: bool) -> Scenario {
    let mut sc = Scenario::new(SWIFT, variant).unwrap();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    };
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn tap(dir: i32, empty: bool) -> Session {
    let mut sc = scene(0, dir, empty);
    // The manual demo adds X at 130 ms. A single direct request does not.
    sc.inputs.clear();
    let mut s = start(sc);
    assert!(s.press_skill(SWIFT, 0));
    s.advance(39.);
    s.input("A", false);
    s
}

#[test]
fn direct_leap_lands_and_stays_in_flow_without_a_second_charge() {
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut s = tap(dir, empty);
        let x = |dx: f64| 613. + dx * dir as f64;
        s.play_to(253.5);
        let landing = s.world().active().unwrap();
        assert_eq!(landing.stage.motion, "112");
        assert_eq!((landing.from.x, landing.from.z), (x(200.), 50.));
        for ms in [507., 1850., 6200.] {
            s.play_to(ms);
            let stance = s.world().active().expect("left Flow without input");
            assert_eq!(stance.stage.motion, "106");
            assert_eq!((stance.frame, stance.rate), (0, 1.188));
            assert_eq!(s.report().actor[..3], [x(300.), 255., 0.]);
        }
        let r = s.report();
        assert_eq!(r.begin, [(0., 108)]);
        assert_eq!(r.costs, [(0., 238, 0, Some(7200.))]);
        assert_eq!(s.world().cooldown(105), 0.);
        assert!(r.end.is_empty() && r.missing.is_empty() && r.refused.is_empty());
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.states.is_empty());
        assert!(r.objects.is_empty() && s.world().effects().is_empty());
        assert_eq!(r.motions.len(), 3);
        assert_eq!(
            r.voices.iter().filter(|v| v.1 == "FLOW_MIND_READY").count(),
            1
        );
    }
}

#[test]
fn light_sword_ready_effect_tracks_the_leap_and_outlives_the_jump_cel() {
    for dir in [-1, 1] {
        let mut s = tap(dir, false);
        for ms in [175.5, 273.] {
            s.play_to(ms);
            let w = s.world();
            assert_eq!(w.effects().len(), 1);
            let fx = &w.effects()[0].track;
            assert!(
                fx.motion
                    .clock
                    .path
                    .ends_with("flowmindlv95beamswordtwoready_weapon.ani")
            );
            assert_eq!(fx.rate, 1.);
            // Effects update before actor travel within the same simulation slice.
            let p = w.actor().previous;
            assert_eq!((fx.pose.x, fx.pose.y, fx.pose.z), (p.x, p.y + 1., p.z));
            assert_eq!(fx.pose.dir, dir);
        }
        s.play_to(350.);
        assert!(s.world().effects().is_empty());
        let r = s.report();
        assert_eq!(r.effects.len(), 1);
        assert_eq!(r.releases, [(302.25, r.effects[0].1.clone())]);
    }
}

#[test]
fn derivatives_are_available_only_after_returning_to_flow() {
    for id in [107, 109, 110] {
        let mut s = tap(1, false);
        let next = SkillKey::new(0, 1, id);
        for ms in [117., 351.] {
            s.play_to(ms);
            assert!(!s.press_skill(next, 0));
            assert_eq!(s.world().active().unwrap().skill(), 108);
            assert_eq!(s.world().cooldown(id), 0.);
            assert_eq!(s.report().costs.len(), 1);
        }
        s.play_to(546.);
        assert!(s.press_skill(next, 0));
        assert_eq!(s.world().active().unwrap().skill(), id);
        assert_eq!(s.report().end, [(546., 108, "chain".into())]);
    }
}

#[test]
fn returned_stance_accepts_cancel_and_recast_obeys_the_original_cooldown() {
    let mut s = tap(1, false);
    s.play_to(2200.);
    assert!(!s.press_skill(SWIFT, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(
        s.world()
            .active()
            .expect("cooldown rejection lost the stance")
            .stage
            .motion,
        "106"
    );
    assert!(s.press_skill(STANCE, 0));
    s.input("A", false);
    assert!(s.world().active().is_none());
    assert_eq!(s.report().end[0].2, "cancelled");
    assert_eq!(s.report().costs.len(), 1);
    s.input("left", true);
    s.advance(100.);
    s.input("left", false);
    assert!(s.world().actor().pose.x < 913.);
    s.play_to(7300.);
    assert!(s.press_skill(SWIFT, 0));
    s.reset();
    assert!(s.world().active().is_none() && s.world().effects().is_empty());
    assert_eq!(s.world().cooldown(108), 0.);
    assert_eq!(s.report().actor[..3], [613., 255., 0.]);
}

#[test]
fn a_late_attack_must_not_turn_a_landing_into_an_air_slash() {
    let mut s = tap(1, false);
    s.play_to(351.);
    assert!(!s.input("X", true));
    s.input("X", false);
    s.play_to(6200.);
    assert_eq!(s.world().active().unwrap().stage.motion, "106");
    assert!(s.report().hits.is_empty());
    assert!(s.input("X", true));
    s.input("X", false);
    assert_eq!(s.world().active().unwrap().stage.name, "basic");
    assert_eq!(s.report().begin[1].1, 174);
    s.advance(1000.);
    assert!(s.world().active().is_none());
}

#[test]
fn insufficient_mp_does_not_create_the_leap_or_ready_effect() {
    let mut sc = scene(0, 1, false);
    sc.options["mp"] = json!(237);
    let mut s = start(sc);
    assert!(!s.press_skill(SWIFT, 0));
    let r = s.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.begin.is_empty() && r.costs.is_empty() && r.effects.is_empty());
    assert_eq!(s.world().cooldown(108), 0.);
    assert_eq!(s.world().actor().mp, 237);
}

#[test]
fn manual_and_assisted_slashes_finish_without_entering_the_held_stance() {
    for variant in [0, 1] {
        for (dir, empty) in [(1, false), (-1, false), (1, true)] {
            let mut s = start(scene(variant, dir, empty));
            s.play_to(1200.);
            let r = s.report();
            let hit = dir == 1 && !empty;
            assert_eq!(r.contacts.len(), usize::from(hit));
            assert_eq!(r.hits.len(), usize::from(hit));
            assert_eq!(r.states.len(), usize::from(hit));
            if hit {
                assert_eq!(r.hits[0].2, "attack1");
                assert_eq!(r.states[0].1, "shock");
            }
            assert_eq!(r.motions.len(), 3);
            assert!(r.motions[1].1.ends_with("flowmindtwoattack2.ani"));
            assert!(r.motions[2].1.ends_with("flowmindtwosit.ani"));
            assert_eq!(r.actor[2], 0.);
            assert_eq!(r.end[0].2, "complete");
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn stance_to_swift_and_repeated_shortcut_keep_the_light_sword_bonus() {
    let mut attacks = Vec::new();
    for level in [0, 7] {
        let mut sc = scene(0, 1, false);
        sc.inputs.clear();
        sc.options["passives"] = json!({"112":level});
        let mut s = start(sc);
        assert!(s.press_skill(STANCE, 1));
        s.input("A", false);
        s.advance(156.);
        assert_eq!(s.world().active().unwrap().stage.motion, "106");
        assert!(s.press_skill(SWIFT, 0));
        s.input("A", false);
        s.advance(117.);
        assert!(s.press_skill(SWIFT, 0));
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 105), (156., 108)]);
        assert_eq!(r.end[0].2, "chain");
        assert_eq!(r.costs.len(), 2);
        assert_eq!(r.hits.len(), 1);
        assert_eq!(
            r.effects
                .iter()
                .any(|e| e.1.ends_with("beamswordtwoslashl.ani")),
            level > 0
        );
        for e in s.events() {
            if let EventKind::Write { damage_input, .. } = e.kind {
                assert_eq!(e.skill, SWIFT);
                attacks.push(damage_input.unwrap().attack + 100);
            }
        }
    }
    assert_eq!(attacks.len(), 2);
    assert!((attacks[1] as f64 / attacks[0] as f64 - 1.32).abs() < 0.0001);
}
