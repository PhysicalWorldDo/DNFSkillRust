//! Trial 7142, build 56.8.12.0. Compare native state-enter clocks
//! independently of the default skill-book samples.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn start(id: u32, hit: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
    if !hit {
        scene.options["targets"] = json!([]);
        // AIR192 dispatched the body directly. Exercise that underlying
        // untracked attack without 314, separately from K197's refusal.
        if id == 294 {
            scene.options["passives"] = json!({"314":0});
        }
    }
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn check(mut s: Session, id: u32, contacts: &[f64], end: f64) {
    s.play_to(1400.);
    let r = s.report();
    assert!(r.missing.is_empty() && r.refused.is_empty(), "{id}");
    assert_eq!(r.contacts.len(), contacts.len(), "{id} {:?}", r.contacts);
    for ((at, _), expected) in r.contacts.iter().zip(contacts) {
        assert!((at - expected).abs() <= 10., "{id} {at} versus {expected}");
    }
    assert_eq!(r.end.len(), 1);
    assert!(
        (r.end[0].0 - end).abs() <= 10.,
        "{id} {:?} versus {end}",
        r.end
    );
}

#[test]
fn bag191_punches_reach_each_attack_box_on_the_body_clock() {
    for (id, contacts, end) in [
        (287, &[80.80][..], 366.70),
        (290, &[78.28], 319.34),
        (292, &[44.64, 195.84, 433.83], 720.27),
        (294, &[38.91], 443.44),
    ] {
        let mut s = start(id, true);
        s.play_to(contacts[0] + 12.);
        let t = s.world().active().unwrap();
        assert!(t.freeze > 0., "{id} missing ATK stop");
        assert_eq!(t.stage.armor, id == 287);
        let elapsed = t.elapsed;
        s.play_to(contacts[0] + 20.);
        assert_eq!(s.world().active().unwrap().elapsed, elapsed);
        check(s, id, contacts, end);
    }
}

#[test]
fn empty_attacks_use_each_ani_box_and_never_freeze() {
    for (id, frames) in [
        (287, vec![2, 3, 4, 5]),
        (290, vec![1, 2]),
        (292, vec![1, 2, 4, 5, 6, 9, 10, 11]),
        (294, vec![1, 2, 3]),
    ] {
        let mut s = start(id, false);
        let mut observed = vec![];
        for i in 1..=220 {
            s.play_to(f64::from(i) * 4.);
            let Some(t) = s.world().active() else { break };
            assert_eq!(t.freeze, 0.);
            assert_eq!(t.stage.armor, id == 287);
            if !dnf_sim::world::attack_bounds(t).is_empty() && observed.last() != Some(&t.frame) {
                observed.push(t.frame);
            }
        }
        assert_eq!(observed, frames, "{id}");
        assert!(s.report().contacts.is_empty());
    }
}

#[test]
fn air192_punches_recover_without_a_synthetic_contact() {
    for (id, end) in [(287, 284.40), (290, 293.32), (292, 620.89), (294, 242.94)] {
        check(start(id, false), id, &[], end);
    }
}

#[test]
fn uppercut_brakes_before_recovery_and_holds_its_ground_at_impact() {
    // AIR192 mirrored, BAG191 forward. The room banner was removed
    // from the nameplate track at 2.4 screen pixels per unit.
    for (dir, hit) in [(-1, false), (1, true)] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 287), 0).unwrap();
        scene.options["dir"] = dir.into();
        if !hit {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        let x0 = s.world().actor().pose.x;
        let mut dx = |ms| {
            s.play_to(ms);
            (s.world().actor().pose.x - x0) * f64::from(dir)
        };
        assert!((dx(44.) - 7.).abs() <= 1.);
        let contact = dx(84.);
        assert!((contact - 12.).abs() <= 1.);
        if hit {
            assert_eq!(dx(148.), contact);
        } else {
            assert!((dx(124.) - 16.).abs() <= 1.);
        }
        assert_eq!(dx(if hit { 244. } else { 168. }), 17.);
        assert_eq!(dx(408.), 17.);
    }
}

#[test]
fn awakened_body_blow_closes_to_sixty_and_respects_the_passive() {
    // BAG191: 96 screen px over 2.4. FAR195: relative room X
    // 1100 -> 1501, 227 units from the bag before the cast.
    let cast = |dx: i32, rank: u32| {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 294), 0).unwrap();
        scene.options["targets"] = json!([{"dx":dx, "mode":"lock"}]);
        scene.options["passives"] = json!({"314":rank});
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        let start = s.world().actor().pose.x;
        s.play_to(8.);
        let opened = s.world().actor().pose.x;
        s.play_to(600.);
        let result = s.world().actor().pose;
        assert!(s.report().missing.is_empty());
        assert_eq!(result.x, opened);
        (opened - start, result.dir, s.report().contacts.len())
    };
    assert_eq!(cast(100, 1), (40., 1, 1));
    assert_eq!(cast(227, 1), (167., 1, 1));
    assert_eq!(cast(-227, 1), (-167., -1, 1));
    assert_eq!(cast(227, 0), (0., 1, 0));
    assert_eq!(cast(400, 1), (340., 1, 1));
}

#[test]
fn body_blow_is_not_limited_by_the_front_guide() {
    // 7142, one King Nugol. K296 faces away. K297 is on another lane.
    // K298/299 keep the same monster while walking back into range.
    let key = SkillKey::new(14, 5, 294);
    for (dx, dy, accepted) in [
        (-121.25, 0., true),
        (100., -85.833, true),
        (424.583, 0., false),
        (383.333, 0., true),
    ] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = json!([{"body":"kingNugol","dx":dx,"dy":dy}]);
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        let actor = s.world().actor();
        let before = actor.pose;
        let mp = actor.mp;
        assert_eq!(s.press_skill(key, 0), accepted);
        s.play_to(32.);
        let at = s.world().actor().pose;
        if accepted {
            let target = &s.world().targets()[0];
            assert_eq!(at.dir, if dx < 0. { -1 } else { 1 });
            assert!((target.pose.x - at.x - f64::from(at.dir) * 60.).abs() < 0.01);
            assert_eq!(at.y, target.pose.y);
        } else {
            assert_eq!(at, before);
            assert_eq!(mp, s.world().actor().mp);
            assert_eq!(s.world().cooldown(294), 0.);
        }
    }
}

#[test]
fn body_blow_selects_the_nearer_of_equal_strength_targets_in_either_order() {
    // K300 / 301 and K302 / 303 swap the nearer body, then the summon
    // order. Both training targets have unlimited health. A 100-unit
    // start moves forward 40; the farther target stays in its idle pose.
    for (front, far) in [("kingNugol", "balrog"), ("balrog", "kingNugol")] {
        for near_first in [false, true] {
            let mut pair = [
                json!({"id":"near","body":front,"dx":100}),
                json!({"id":"far","body":far,"dx":245}),
            ];
            if !near_first {
                pair.reverse();
            }
            let mut scene = Scenario::new(SkillKey::new(14, 5, 294), 0).unwrap();
            scene.options["targets"] = json!(pair);
            let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
            let start = s.world().actor().pose.x;
            s.play_to(32.);
            assert_eq!(
                s.world().actor().pose.x - start,
                40.,
                "{front} {near_first}"
            );
            s.play_to(700.);
            assert!(s.report().refused.is_empty());
            assert!(s.report().missing.is_empty());
            assert_eq!(s.report().contacts.len(), 1);
        }
    }
}

#[test]
fn rage_opens_on_the_closer_body_in_both_summon_orders() {
    // DUAL304-307. The worm stays put, while the Balrog recoils
    // after the first punch. Check the opening before either crossover.
    for (a, b, dx, end) in [
        ("kingNugol", "balrog", 60., 220.),
        ("balrog", "kingNugol", 98., 258.),
        ("kingNugol", "balrog", 100., 245.),
        ("balrog", "kingNugol", 100., 245.),
    ] {
        for reverse in [true, false] {
            let mut targets = [
                json!({"id":"near","body":a,"dx":dx}),
                json!({"id":"far","body":b,"dx":end}),
            ];
            if reverse {
                targets.reverse();
            }
            let mut scene = Scenario::new(SkillKey::new(14, 5, 307), 0).unwrap();
            scene.options["targets"] = json!(targets);
            let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
            let x = s.world().actor().pose.x;
            s.play_to(152.);
            let p = s.world().actor().pose;
            assert_eq!((p.x - x, p.dir), (dx - 50., 1), "{a} {dx} {reverse}");
            s.play_to(3060.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            for id in ["near", "far"] {
                let n = r.contacts.iter().filter(|(_, name)| name == id).count();
                assert_eq!(n, 7, "{a} {dx} {reverse} {id}: {:?}", r.contacts);
            }
        }
    }
}

#[test]
fn body_blow_shortcut_tracks_the_same_awakening_gate_as_the_cast() {
    let key = SkillKey::new(14, 5, 294);
    for (targets, rank, blocked) in [
        (json!([]), 0, false),
        (json!([]), 1, true),
        (json!([{"dx":399}]), 1, false),
        (json!([{"dx":-400}]), 1, false),
        (json!([{"dx":401}]), 1, true),
        (json!([{"dx":400,"dy":1}]), 1, true),
        (json!([{"dx":100,"mode":"immune"}]), 1, true),
        (json!([{"dx":100,"mode":"immune"},{"dx":160}]), 1, false),
    ] {
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = targets.clone();
        scene.options["passives"] = json!({"314":rank});
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        for other in [SkillKey::new(14, 4, 294), SkillKey::new(14, 5, 292)] {
            assert!(!dnf_skills::infighter_missing_target(s.world(), other));
        }
        assert_eq!(
            dnf_skills::infighter_missing_target(s.world(), key),
            blocked,
            "{targets}"
        );
        assert_eq!(s.press_skill(key, 0), !blocked, "{targets}");
    }
}

#[test]
fn grab_probe_and_backward_trail_start_together_then_recover_if_not_caught() {
    // BAG191/Sandbag, AIR192 and the old 1453 trace: one direct probe
    // against the training prop, no extra uppercut or throw on failure.
    for hit in [false, true] {
        let mut s = start(291, hit);
        s.play_to(32.);
        assert!(s.report().contacts.is_empty());
        let trail = |s: &Session| {
            s.world().effects().iter().any(|fx| {
                fx.track
                    .motion
                    .clock
                    .path
                    .ends_with("atgrabblowstarteffect_00.ani")
            })
        };
        assert!(!trail(&s));
        s.play_to(48.);
        assert!(trail(&s));
        assert_eq!(s.world().active().unwrap().frame, 1);
        if hit {
            check(s, 291, &[42.31], 189.99);
        } else {
            check(s, 291, &[], 188.09);
        }
    }
}

#[test]
fn screw_straight_moves_only_from_the_forward_input_and_holds_on_contact() {
    // K198: 24 -> 729 screen pixels including a 30ms stop. K200:
    // 32 -> 749 on a miss. Both travel from the first to the third
    // marker; sample +/- one movement update around each endpoint.
    for (direction, hit, forward) in [
        (1, true, true),
        (-1, false, true),
        (1, true, false),
        (-1, false, false),
    ] {
        let key = SkillKey::new(14, 5, 290);
        let mut sc = Scenario::new(key, 0).unwrap();
        sc.inputs.clear();
        sc.options["dir"] = direction.into();
        if !hit {
            sc.options["targets"] = json!([]);
        }
        let mut s = Session::new(Arc::clone(&MEDIA), sc).unwrap();
        if forward {
            s.input(if direction > 0 { "right" } else { "left" }, true);
        }
        let x = s.world().actor().pose.x;
        assert!(s.press_skill(key, 0));
        let mut dx = |dt| {
            s.advance(dt);
            (s.world().actor().pose.x - x) * f64::from(direction)
        };
        assert_eq!(dx(64.), 0.);
        let first = dx(8.);
        if forward {
            assert!((first - 10.).abs() <= 1.);
        }
        if hit {
            assert_eq!(dx(24.), first);
        } else {
            dx(24.);
        }
        let mid = dx(68.);
        let end = dx(96.);
        assert_eq!(dx(16.), end);
        if forward {
            assert!(mid > first && mid < end);
            let observed = if hit { 293.75 } else { 298.75 };
            assert!((end - observed).abs() <= 3., "{hit} {end}");
        } else {
            assert_eq!(end, 0.);
        }
        assert_eq!(s.report().contacts.len(), usize::from(hit));
    }
}

#[test]
fn uppercut_scales_the_atk_lift_before_the_victims_reaction() {
    // GOB201x03 and GOB202x01: at Lv10, fitting free flight with the
    // measured 1500 u/s² gravity gives 628 and 657 u/s. The skill panel
    // shows 109%. The two runs also have different horizontal velocities.
    for (rank, lift) in [(1, 460.), (5, 478.), (10, 501.), (20, 667.)] {
        let mut sc = Scenario::new(SkillKey::new(14, 5, 287), 0).unwrap();
        sc.options["level"] = json!(rank);
        sc.options["targets"] = json!([{"id":"goblin","body":"mechanicalGoblin","dx":100}]);
        let mut s = Session::new(Arc::clone(&MEDIA), sc).unwrap();
        s.play_to(120.);
        let t = &s.world().targets()[0];
        assert_eq!(t.state, "air");
        assert!(t.freeze > 0.);
        assert_eq!(t.pose.z, 0.);
        assert!(
            (t.velocity[2] - 480. * 1.2 * lift / 460.).abs() < 1e-6,
            "Lv{rank} {t:?}"
        );
        assert_eq!(t.velocity[0], 65.);
        if rank == 10 {
            s.play_to(580.);
            let t = &s.world().targets()[0];
            assert!((128.0..=143.5).contains(&t.pose.z), "{t:?}");
            s.play_to(1500.);
            let report = s.report();
            assert_eq!(report.contacts.len(), 1);
            for (hit, idle) in [(74.42, 366.91), (73.45, 369.75)] {
                assert!(
                    (report.contacts[0].0 - hit).abs() <= 10.,
                    "{:?}",
                    report.contacts
                );
                assert!((report.end[0].0 - idle).abs() <= 10., "{:?}", report.end);
            }
        }
    }
}

#[path = "cn1453_foundation/combo.rs"]
mod combo;
#[path = "cn1453_foundation/impact.rs"]
mod impact;
#[path = "cn1453_foundation/third.rs"]
mod third;
