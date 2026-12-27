//! The 7142 key traces only exercised ordinary jumps. The hurt, knockdown
//! and attack-cancel cases below check the separate Rust practice rules.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use serde_json::json;

const ESCAPE: SkillKey = SkillKey::new(0, 1, 170);

fn scene(variant: u32) -> Scenario {
    let mut scene = Scenario::new(ESCAPE, variant).unwrap();
    scene.options["targets"] = json!([]);
    scene.options["mp"] = 10.into();
    scene
}

#[test]
fn jump_inputs_without_a_reaction_never_spend_the_passive() {
    let media = crate::media();
    // C press/release and optional DOWN press/release, relative to the
    // first key_button in each left-facing empty-room recording. Gate
    // refreshes for listener 170 also occurred in both C-only controls.
    for (press, release, direction) in [
        (20.737, 74.743, Some((0., 102.011))),
        (22.248, 72.845, Some((0., 102.712))),
        (0., 50.688, Some((0.006, 102.172))),
        (23.050, 143.673, Some((0., 63.796))),
        (0., 50.452, None),
        (0., 52.481, None),
    ] {
        for variant in [0, 1] {
            let mut scene = scene(variant);
            scene.options["dir"] = (-1).into();
            scene.inputs = vec![
                Input::new(press, "jump", true),
                Input::new(release, "jump", false),
            ];
            if let Some((down, up)) = direction {
                scene.inputs.extend([
                    Input::new(down, "down", true),
                    Input::new(up, "down", false),
                ]);
                scene.inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.play_to(540.);
            assert_eq!(s.world().active().unwrap().skill(), 0);
            assert!(s.world().actor().pose.z > 100.);
            s.play_to(1600.);
            let r = s.report();
            assert_eq!(r.begin.len(), 1);
            assert_eq!(r.begin[0].1, 0);
            assert_eq!(
                (r.actor[0], r.actor[2], r.actor[3], r.actor[4]),
                (613., 0., 10000., 10.)
            );
            assert!(r.buffs.is_empty() && r.costs.is_empty() && r.refused.is_empty());
            assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
            assert!(r.missing.is_empty() && s.world().active().is_none());
            assert_eq!(s.world().ready_at(170), None);
        }
    }
}

#[test]
fn practice_reactions_cancel_into_escape_with_their_own_clock() {
    let media = crate::media();
    for (variant, reaction) in [(0, "hurt"), (1, "knocked")] {
        for dir in [-1, 1] {
            let mut scene = scene(variant);
            scene.options["dir"] = dir.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(!s.press_skill(ESCAPE, variant));
            s.play_to(39.);
            assert_eq!(s.world().active().unwrap().stage.name, reaction);
            s.play_to(78.);
            let w = s.world();
            assert_eq!(w.active().unwrap().request().key, ESCAPE);
            assert_eq!(w.ready_at(170), Some(30078.));
            assert_eq!(w.ready_at(169), None);
            let buff = &w.buffs()["escape"];
            assert_eq!(buff.origin.request.key, ESCAPE);
            // This checks the timer, not the handling of incoming damage.
            assert_eq!((buff.start, buff.until), (78., 878.));
            s.play_to(877.5);
            assert!(s.world().has("escape") && s.world().active().is_none());
            let r = s.report();
            assert_eq!(r.begin, [(78., 170)]);
            assert_eq!(r.end[0], (78., 0, "escape".into()));
            assert_eq!(r.end[1].2, "complete");
            assert_eq!(
                &r.actor[..5],
                &[613. - 200. * f64::from(dir), 255., 0., 9900., 9.]
            );
            assert_eq!(r.voices.last().unwrap().1, "SM_BACKSTEP");
            assert!(r.objects.is_empty() && r.hits.is_empty() && r.contacts.is_empty());
            assert!(r.missing.is_empty() && r.refused.is_empty());
            s.play_to(897.);
            assert!(!s.world().has("escape"));
            assert!(s.input("A", true));
            assert_eq!(s.world().active().unwrap().skill(), 169);
            assert_eq!(s.world().ready_at(170), Some(30078.));
            s.reset();
            assert!(s.world().active().is_none() && !s.world().has("escape"));
            assert_eq!(s.world().ready_at(170), None);
            assert_eq!(s.world().actor().mp, 10);
        }
    }
}

#[test]
fn recovered_reactions_route_the_same_button_to_ordinary_backstep() {
    let media = crate::media();
    for (variant, recovered) in [(0, 507.), (1, 1501.5)] {
        for (time, id) in [(recovered - 19.5, 170), (recovered, 169)] {
            let mut s = Session::new(media.clone(), scene(variant)).unwrap();
            assert!(s.input("linked", true));
            s.input("linked", false);
            s.advance(time);
            assert!(s.input("A", true));
            assert_eq!(s.world().active().unwrap().skill(), id);
            assert_eq!(s.world().has("escape"), id == 170);
            assert_eq!(s.world().cooldown(170), if id == 170 { 30000. } else { 0. });
        }
    }
}

#[test]
fn disabled_escape_or_insufficient_mp_preserves_the_reaction() {
    let media = crate::media();
    for variant in [0, 1] {
        for (key, value, reason) in [
            ("level", json!(0), "state"),
            ("passives", json!({"169": 0}), "state"),
            ("mp", json!(0), "mp"),
        ] {
            let mut scene = scene(variant);
            scene.options[key] = value;
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.play_to(39.);
            let original = s.world().active().unwrap().origin.cast;
            let mp = s.world().actor().mp;
            s.play_to(117.);
            assert_eq!(s.report().refused, [(78., reason.into())]);
            assert_eq!(s.world().active().unwrap().origin.cast, original);
            assert_eq!(s.world().actor().mp, mp);
            assert!(!s.world().has("escape"));
            assert_eq!(s.world().ready_at(170), None);
        }
    }
}

#[test]
fn ground_cancel_and_reaction_share_one_cooldown_with_distinct_durations() {
    let media = crate::media();
    for (first, duration) in [("X", 40000.), ("linked", 30000.)] {
        let mut s = Session::new(media.clone(), scene(0)).unwrap();
        assert!(s.input(first, true));
        s.input(first, false);
        s.advance(78.);
        assert!(s.input("down", true));
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.input("down", false);
        assert_eq!(s.world().cooldown(170), duration);
        assert_eq!(s.report().end[0].2, "escape");
        s.advance(897.);
        let other = if first == "X" { "linked" } else { "X" };
        assert!(s.input(other, true));
        s.input(other, false);
        s.advance(78.);
        let active = s.world().active().unwrap().origin.cast;
        assert!(s.input("down", true));
        assert!(!s.input("jump", true));
        assert_eq!(s.report().refused, [(1053., "cooldown".into())]);
        assert_eq!(s.world().active().unwrap().origin.cast, active);
        assert_eq!(s.world().ready_at(170), Some(78. + duration));
        assert_eq!(s.world().actor().mp, 9);
        assert!(!s.world().has("escape"));
    }
}
