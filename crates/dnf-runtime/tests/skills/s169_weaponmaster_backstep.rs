//! In 7142 the six C/DOWN recordings entered ordinary jump action 6.
//! The earlier accepted 169 also used Jump.ani, but started on frame 14.
//! Explicit shortcut presses exercise the Rust practice rules separately.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use serde_json::json;

const STEP: SkillKey = SkillKey::new(0, 1, 169);

fn scene() -> Scenario {
    let mut sc = Scenario::new(STEP, 0).unwrap();
    sc.options["dir"] = (-1).into();
    sc.options["targets"] = json!([]);
    sc.options["mp"] = 2.into();
    sc.options["cubes"] = 0.into();
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn assert_no_attack_or_escape(s: &Session) {
    let r = s.report();
    assert!(r.missing.is_empty() && r.objects.is_empty());
    assert!(r.contacts.is_empty() && r.hits.is_empty());
    assert!(!s.world().has("escape"));
    assert_eq!(s.world().cooldown(170), 0.);
    assert_eq!(s.world().cooldown(49), 0.);
}

#[test]
fn recorded_jump_edges_do_not_spend_mp_or_trigger_the_selected_backstep() {
    // Replay the received buttons in Session, after the window command layer.
    // The first two cases release DOWN last. The third releases C last.
    for (jump, up, down) in [
        (20.737, 74.743, Some((0., 102.011))),
        (22.248, 72.845, Some((0., 102.712))),
        (23.050, 143.673, Some((0., 63.796))),
        (0., 50.688, Some((0.006, 102.172))),
        (0., 50.452, None),
        (0., 52.481, None),
    ] {
        let mut sc = scene();
        sc.inputs = vec![
            Input::new(jump, "jump", true),
            Input::new(up, "jump", false),
        ];
        if let Some((press, release)) = down {
            sc.inputs.push(Input::new(press, "down", true));
            sc.inputs.push(Input::new(release, "down", false));
            sc.inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        let mut s = start(sc);
        s.play_to(546.);
        let t = s.world().active().unwrap();
        assert_eq!((t.skill(), t.pose.x), (0, 613.));
        assert!(t.pose.z > 140.);
        s.play_to(1600.);
        let r = s.report();
        assert_eq!(r.begin.len(), 1);
        assert_eq!(r.voices, [(r.begin[0].0, "SM_JUMP".into())]);
        assert!(r.costs.is_empty() && r.refused.is_empty());
        assert_eq!((r.actor[0], r.actor[2], r.actor[4]), (613., 0., 2.));
        assert!(s.world().active().is_none());
        assert_no_attack_or_escape(&s);
    }
}

#[test]
fn the_low_arc_moves_backwards_even_when_crossing_the_fixed_bag() {
    for (dir, bag) in [(-1, false), (-1, true), (1, true)] {
        let mut sc = scene();
        sc.options["dir"] = dir.into();
        if bag {
            sc.options["targets"] = json!([{"id":"bag","mode":"lock","x":713,"y":255}]);
        }
        let mut s = start(sc);
        // Nearest positions in both left-facing, empty-field captures of
        // accepted 169. Mirroring and crossing the bag are practice controls.
        for (at, dx, z) in [
            (0., 0., 0.),
            (97.5, 36., 22.),
            (195., 73., 31.),
            (312., 116., 22.),
        ] {
            s.play_to(at);
            let t = s.world().active().unwrap();
            assert_eq!((t.request().key, t.frame, t.rate), (STEP, 14, 1.));
            assert_eq!((t.pose.dir, t.pose.y), (dir, 255.));
            assert!(((613. - t.pose.x) * f64::from(dir) - dx).abs() <= 2.);
            assert!((t.pose.z - z).abs() <= 1.);
        }
        s.play_to(409.5);
        assert_eq!(s.world().active().unwrap().frame, 15);
        let landing = s.world().actor().pose;
        assert_eq!(
            (landing.x, landing.y, landing.z),
            (613. - 153. * f64::from(dir), 255., 0.)
        );
        s.play_to(429.);
        assert!(s.world().active().is_none());
        let r = s.report();
        assert_eq!(r.begin, [(0., 169)]);
        assert_eq!(r.end, [(414.375, 169, "complete".into())]);
        assert_eq!(r.voices, [(0., "SM_BACKSTEP".into())]);
        assert_eq!(r.costs, [(0., 1, 0, Some(0.))]);
        assert!(r.refused.is_empty());
        assert_no_attack_or_escape(&s);
    }
}

#[test]
fn midflight_repeat_is_rejected_then_landing_allows_one_more_step_and_reset() {
    let mut s = start(scene());
    assert!(s.press_skill(STEP, 0));
    s.input("A", false);
    s.advance(195.);
    assert!(!s.press_skill(STEP, 0));
    assert_eq!(s.world().active().unwrap().request().key, STEP);
    assert_eq!(s.world().actor().mp, 1);
    s.advance(234.);
    assert!(s.press_skill(STEP, 0));
    s.input("A", false);
    s.advance(429.);
    assert!(s.world().active().is_none());
    assert!(!s.press_skill(STEP, 0));
    let r = s.report();
    assert_eq!(r.begin, [(0., 169), (429., 169)]);
    assert_eq!(r.refused, [(195., "busy".into()), (858., "mp".into())]);
    assert_eq!(r.costs.len(), 2);
    assert_eq!(r.actor, [919., 255., 0., 10000., 0., 0.]);
    assert_eq!(s.world().cooldown(169), 0.);
    assert_no_attack_or_escape(&s);
    s.reset();
    assert_eq!(s.report().actor, [613., 255., 0., 10000., 2., 0.]);
    assert!(s.report().begin.is_empty());
    assert!(s.press_skill(STEP, 0));
}

#[test]
fn a_backstep_cannot_replace_an_ordinary_jump_or_start_at_height() {
    for airborne in [false, true] {
        let mut sc = scene();
        if airborne {
            sc.options["z"] = 31.into();
        }
        let mut s = start(sc);
        if !airborne {
            assert!(s.input("jump", true));
            s.input("jump", false);
            s.advance(195.);
        }
        let z = s.world().actor().pose.z;
        assert!(z > 0.);
        assert!(!s.press_skill(STEP, 0));
        assert_eq!(s.world().actor().pose.z, z);
        let r = s.report();
        assert_eq!(r.refused[0].1, if airborne { "airborne" } else { "busy" });
        assert!(r.begin.iter().all(|&(_, id)| id == 0));
        assert!(r.costs.is_empty() && s.world().cooldown(169) == 0.);
        assert_no_attack_or_escape(&s);
    }
}
