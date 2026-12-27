//! Both 7142 traces showed two ordinary jumps, a lane change and no Leap
//! activation. Explicit casts below exercise the Rust practice path only.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const LEAP: SkillKey = SkillKey::new(0, 1, 175);

fn scene() -> Scenario {
    let mut sc = Scenario::new(LEAP, 0).unwrap();
    sc.options["targets"] = json!([]);
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

#[test]
fn recorded_movement_and_jump_inputs_do_not_activate_the_selected_skill() {
    // Session receives resolved actions. UP moved the actor, while SPACE
    // had binding 0 and produced no skill input in either recording.
    for (release, up, stop, jump, second_release) in [
        (50.150, 1501.807, 1552.801, 2401.991, 2452.089),
        (53.188, 1500.770, 1553.193, 2400.220, 2450.737),
    ] {
        let mut sc = scene();
        sc.options["targets"] = json!([{"mode":"lock", "x":713, "y":255, "dir":1}]);
        sc.inputs = vec![
            Input::new(0., "jump", true),
            Input::new(release, "jump", false),
            Input::new(up, "up", true),
            Input::new(stop, "up", false),
            Input::new(jump, "jump", true),
            Input::new(second_release, "jump", false),
        ];
        let mut s = start(sc);
        s.play_to(546.);
        let first = s.world().actor().pose;
        assert!(first.z > 140.);
        s.play_to(1800.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose.z, 0.);
        s.play_to(jump + 546.);
        let second = s.world().actor().pose;
        assert!(second.y < first.y);
        assert_eq!((second.x, second.z), (first.x, first.z));
        s.play_to(4300.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 0), (2398.5, 0)]);
        assert_eq!(r.end.len(), 2);
        assert_eq!(r.motions.len(), 2);
        assert!(
            r.motions
                .iter()
                .all(|(_, path, rate)| path.ends_with("jump.ani") && *rate == 1.)
        );
        let landings: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| matches!(e.kind, EventKind::Frame { frame: 15 }).then_some(e.time))
            .collect();
        assert_eq!(landings.len(), 2);
        for (i, landing) in landings.iter().enumerate() {
            assert!(r.begin[i].0 < *landing && *landing < r.end[i].0);
            assert_eq!(r.end[i].2, "complete");
        }
        assert_eq!(landings[0] - r.begin[0].0, landings[1] - r.begin[1].0);
        assert!(s.world().active().is_none() && !s.world().has("leap"));
        assert_eq!((r.actor[2], s.world().cooldown(175)), (0., 0.));
        assert!(r.buffs.is_empty() && r.costs.is_empty() && r.refused.is_empty());
        assert!(r.hits.is_empty() && r.objects.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn practice_cast_grants_leap_on_completion_and_an_interruption_grants_nothing() {
    let mut s = start(scene());
    s.play_to(195.);
    let cast = s.world().active().unwrap();
    assert_eq!((cast.request().key, cast.rate), (LEAP, 1.52));
    assert!(cast.motion.clock.path.ends_with("summon2.ani"));
    assert!(!s.world().has("leap"));
    assert!(!s.input("jump", true));
    s.input("jump", false);
    assert!(s.input("interrupt", true));
    s.play_to(585.);
    assert!(s.report().buffs.is_empty() && !s.world().has("leap"));
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(195.);
    let ordinary_rise = s.world().actor().pose.z;
    s.advance(351.);
    let ordinary_peak = s.world().actor().pose.z;

    s.reset();
    s.play_to(585.);
    let r = s.report();
    assert_eq!(r.end, [(385.125, 175, "complete".into())]);
    assert_eq!(r.buffs, [(r.end[0].0, "leap".into())]);
    assert_eq!(r.voices, [(0., "SM_LEAP_BUFF".into())]);
    let fx = "common/commoneffect/animation/selfbuff_start.ani";
    assert_eq!(r.effects, [(0., fx.into())]);
    assert_eq!(r.releases, [(263.25, fx.into())]);
    assert!(r.hits.is_empty() && r.objects.is_empty() && r.missing.is_empty());
    let buff = s.world().buffs()["leap"];
    assert_eq!(buff.origin.request.key, LEAP);
    assert_eq!(buff.until - buff.start, 20000.);
    assert_eq!(s.world().actor().pose.z, 0.);

    // A jump already in flight keeps its takeoff parameters at expiry.
    s.play_to(20124.);
    assert!(s.world().has("leap"));
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(195.);
    assert!(s.world().actor().pose.z > ordinary_rise);
    s.advance(351.);
    assert!(!s.world().has("leap"));
    assert!(s.world().actor().pose.z > ordinary_peak);
    s.advance(624.);
    assert!(s.world().active().is_none());
    assert_eq!(s.world().actor().pose.z, 0.);
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(546.);
    assert_eq!(s.world().actor().pose.z, ordinary_peak);
    s.advance(624.);
    assert!(s.press_skill(LEAP, 0));
    s.input("A", false);
    s.advance(585.);
    assert!(s.world().has("leap"));
    assert_eq!(s.report().costs.len(), 2);
}

#[test]
fn airborne_and_unaffordable_attempts_never_charge_or_apply_leap() {
    for reason in ["busy", "airborne", "mp", "level"] {
        let mut sc = scene();
        match reason {
            "airborne" => sc.options["z"] = 80.into(),
            "mp" => sc.options["mp"] = 12.into(),
            "level" => sc.options["level"] = 0.into(),
            _ => {}
        }
        let mut s = start(sc);
        if reason == "busy" {
            assert!(s.input("jump", true));
            s.input("jump", false);
            s.advance(195.);
            assert!(s.world().actor().pose.z > 0.);
        }
        let mp = s.world().actor().mp;
        assert!(!s.input("A", true));
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.refused[0].1, reason);
        assert!(r.costs.is_empty() && r.buffs.is_empty() && r.effects.is_empty());
        assert_eq!((s.world().actor().mp, s.world().cooldown(175)), (mp, 0.));
    }
}

#[test]
fn practice_cooldown_tracks_lightsabre_mastery_and_reset_clears_the_buff() {
    for (level, cooldown) in [(10, 4500.), (0, 5000.)] {
        let mut sc = scene();
        sc.options["mp"] = 26.into();
        sc.options["passives"] = json!({"33":level});
        let mut s = start(sc);
        assert!(s.press_skill(LEAP, 0));
        s.input("A", false);
        assert_eq!(s.world().cooldown(175), cooldown);
        s.advance(cooldown - 1.);
        assert!(s.world().has("leap"));
        let before = s.world().buffs()["leap"].until;
        assert!(!s.press_skill(LEAP, 0));
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(s.report().costs, [(0., 13, 0, Some(cooldown))]);
        assert_eq!(s.world().actor().mp, 13);
        assert_eq!(s.world().buffs()["leap"].until, before);
        s.advance(19.5);
        assert_eq!(s.world().cooldown(175), 0.);
        s.reset();
        assert!(!s.world().has("leap"));
        assert_eq!(s.world().actor().mp, 26);
        assert!(s.press_skill(LEAP, 0));
        assert_eq!(s.world().cooldown(175), cooldown);
        s.reset();
        assert_eq!(s.world().cooldown(175), 0.);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn only_the_linked_airborne_fork_creates_a_wave() {
    let mut s = start(scene());
    s.play_to(585.);
    assert!(s.world().has("leap"));
    assert!(!s.input("linked", true));
    s.input("linked", false);
    assert_eq!(s.report().refused, [(585., "midairOnly".into())]);
    assert!(s.input("jump", true));
    s.input("jump", false);
    s.advance(546.);
    assert!(s.report().objects.is_empty());
    assert!(s.input("linked", true));
    s.input("linked", false);
    s.advance(1404.);
    let r = s.report();
    assert_eq!(r.begin, [(0., 175), (585., 0), (1131., 16)]);
    let [(_, 20016)] = r.objects[..] else {
        panic!("expected one wave")
    };
    let wave = s
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Register { object: 20016, .. }))
        .unwrap();
    assert_eq!(wave.skill, SkillKey::new(0, 1, 16));
    assert!(r.hits.is_empty() && r.contacts.is_empty() && r.missing.is_empty());
    assert!(s.world().active().is_none() && s.world().objects().is_empty());
    assert!(s.world().effects().is_empty() && s.world().has("leap"));
    assert_eq!(r.actor[2], 0.);
}
