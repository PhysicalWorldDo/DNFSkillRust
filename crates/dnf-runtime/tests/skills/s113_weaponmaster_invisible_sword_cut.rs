//! Ethereal Slash, 0:1:113. The 7142 bag stays at x=713 in both directions.
//! Target moves, multiple enemies and resource limits are practice scenarios.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};

const SLASH: SkillKey = SkillKey::new(0, 1, 113);
const FLURRY: u32 = 109054733;
const FINISH: u32 = 109054734;
const TRACKING: &str = "/trackingslash_00.ani";

fn bag(id: &str, x: i32) -> Value {
    json!({"id":id, "x":x, "y":255, "dir":1, "mode":"lock", "hp":4_675_375_616_i64})
}

fn scene(targets: Value) -> Scenario {
    let mut sc = Scenario::new(SLASH, 0).unwrap();
    sc.options["targets"] = targets;
    sc
}

fn start(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn move_bag(time: f64, id: &str, x: i32) -> Input {
    Input {
        params: json!({"id":id, "x":x, "y":255}),
        ..Input::new(time, "target", true)
    }
}

#[test]
fn the_three_attack_records_belong_to_the_body_and_two_distinct_objects() {
    // 7142 right B/C and left A/B. Extra left-facing scenery contacts
    // have no bag hit_summary or HP write.
    for dir in [1, -1] {
        let mut sc = scene(json!([bag("fixed", 713)]));
        sc.options["dir"] = dir.into();
        let mut s = start(sc);
        s.play_to(1900.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        let objects = s.world().objects();
        assert_eq!(objects.len(), 2);
        for (obj, id, y, path) in [
            (&objects[0], FLURRY, 256., "/slasheffecta_67.ani"),
            (&objects[1], FINISH, 257., "/slasheffectb_00.ani"),
        ] {
            let t = &obj.track;
            assert_eq!(t.object, Some(id));
            assert_eq!(
                (t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
                (613., y, 0., dir)
            );
            assert!(t.motion.clock.path.ends_with(path));
        }
        let a = objects[0].track.origin.entity;
        let b = objects[1].track.origin.entity;
        assert_ne!(a, b);
        s.play_to(3200.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.contacts.len(), 15);
        assert_eq!(r.hits.len(), 15);
        // pulse_begin supplies offset 80, interval 100 and count 13. Pauses
        // slow the animation, but must not add 20 ms to each pulse interval.
        for (i, hit) in r.hits[1..14].iter().enumerate() {
            let due = r.objects[0].0 + 80. + i as f64 * 100.;
            assert!((hit.0 - due).abs() <= s.world().base_step(), "{hit:?}");
        }
        assert_eq!(
            r.removals.iter().map(|o| o.1).collect::<Vec<_>>(),
            [FLURRY, FINISH]
        );
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        let mut writes = s.events().iter().filter_map(|e| {
            let EventKind::Write {
                target,
                key,
                net,
                damage_input,
                ..
            } = &e.kind
            else {
                return None;
            };
            assert_eq!((e.skill, target.as_str(), *net), (SLASH, "fixed", 0));
            Some((e.entity, key.as_str(), damage_input.unwrap().attack))
        });
        // Truncated raw_6 values on the same resolutions as the HP readbacks.
        assert_eq!(writes.next(), Some((0, "attack1", 351_517)));
        for _ in 0..13 {
            assert_eq!(writes.next(), Some((a, "attack2", 50_131)));
        }
        assert_eq!(writes.next(), Some((b, "attack3", 669_646)));
        assert_eq!(writes.next(), None);
    }
}

#[test]
fn finish_reaches_past_the_draw_and_an_unmarked_late_hit_cannot_start_tracking() {
    // The two forward edges are at 613+495 and 613+615. A bag extends 53
    // units to its left. Sample either side of each edge.
    for (x, hits) in [(1160, 15), (1162, 1), (1280, 1), (1282, 0)] {
        let mut s = start(scene(json!([bag("edge", x)])));
        s.play_to(3200.);
        let r = s.report();
        assert_eq!(r.contacts.len(), hits, "x={x}");
        assert_eq!(r.hits.len(), hits);
        assert_eq!(r.objects.len(), 2);
        assert_eq!(r.removals.len(), 2);
        if hits == 1 {
            assert_eq!(r.hits[0].2, "attack3");
        }
        assert!(!r.effects.iter().any(|e| e.1.ends_with(TRACKING)));
    }
    let mut sc = scene(json!([bag("late", 1370)]));
    sc.inputs
        .extend([move_bag(450., "late", 713), move_bag(820., "late", 1370)]);
    let mut s = start(sc);
    s.play_to(3200.);
    let r = s.report();
    assert_eq!(r.hits.len(), 5);
    assert!(
        r.hits
            .iter()
            .all(|h| h.2 == "attack2" && (450.0..820.).contains(&h.0))
    );
    assert!(!r.effects.iter().any(|e| e.1.ends_with(TRACKING)));
}

#[test]
fn only_the_marked_target_can_move_the_flurry_and_its_finish() {
    // Practice-only competition. Both enemies are hit at first. Move one
    // beyond both attack volumes, then move it again before CreateFinish.
    for (moving, tracks) in [("first", true), ("second", false)] {
        let mut sc = scene(json!([bag("first", 713), bag("second", 683)]));
        sc.inputs
            .extend([move_bag(650., moving, 1370), move_bag(970., moving, 1290)]);
        let mut s = start(sc);
        s.play_to(1900.);
        let objects = s.world().objects();
        assert_eq!(objects.len(), 2);
        let x = if tracks { 1290. } else { 613. };
        assert!(objects.iter().all(|o| o.track.pose.x == x));
        s.play_to(3200.);
        let r = s.report();
        let count =
            |events: &[(f64, String)]| events.iter().filter(|e| e.1.ends_with(TRACKING)).count();
        assert_eq!(count(&r.effects), usize::from(tracks));
        assert_eq!(count(&r.releases), usize::from(tracks));
        assert_eq!(r.hits.iter().filter(|h| h.1 == "first").count(), 15);
        assert_eq!(r.hits.iter().filter(|h| h.1 == "second").count(), 4);
        assert!(r.hits.iter().filter(|h| h.0 > 650.).all(|h| h.1 == "first"));
        assert_eq!(r.hits.last().unwrap().2, "attack3");
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn moving_after_recovery_leaves_the_sword_in_place_and_repressing_costs_nothing() {
    let mut s = start(scene(json!([bag("fixed", 713)])));
    assert!(s.press_skill(SLASH, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(461.);
    assert!(s.world().active().is_none());
    assert!(s.input("left", true));
    s.advance(410.);
    s.input("left", false);
    assert!(s.world().actor().pose.x < 613.);
    s.advance(990.);
    assert_eq!(s.world().objects().len(), 2);
    for o in s.world().objects() {
        assert_eq!((o.track.pose.x, o.track.pose.dir), (613., 1));
    }
    // The second request was rejected at both ~3459 and ~3512 ms in
    // 7142. Only the practice model supplies a specific cooldown reason.
    s.advance(1600.);
    let first = s.report();
    assert_eq!(first.costs, [(0., 2233, 7, Some(54000.))]);
    assert_eq!(first.hits.len(), 15);
    assert_eq!(first.removals.len(), 2);
    assert!(!s.press_skill(SLASH, 0));
    s.advance(100.);
    let rejected = s.report();
    assert_eq!(rejected.refused[0].1, "cooldown");
    assert_eq!(rejected.costs, first.costs);
    assert_eq!(rejected.objects, first.objects);
    assert_eq!(rejected.hits, first.hits);
    assert_eq!(rejected.effects, first.effects);

    // The native observation window is shorter than the natural cooldown.
    s.advance(51000.);
    assert!(s.press_skill(SLASH, 0));
    s.input("A", false);
    s.advance(3200.);
    let r = s.report();
    assert_eq!((r.costs.len(), r.hits.len(), r.removals.len()), (2, 30, 4));
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn refusing_a_resource_shortage_does_not_arm_a_delayed_cut() {
    for (resource, below_cost) in [("mp", 2232), ("cubes", 6)] {
        let mut sc = scene(json!([bag("fixed", 713)]));
        sc.options[resource] = below_cost.into();
        let mut s = start(sc);
        let before = s.report().actor;
        assert!(!s.press_skill(SLASH, 0));
        s.advance(3200.);
        let r = s.report();
        assert_eq!(r.refused, [(0., resource.to_owned())]);
        assert_eq!(r.actor, before);
        assert_eq!(s.world().cooldown(113), 0.);
        assert!(r.costs.is_empty() && r.begin.is_empty() && r.contacts.is_empty());
        assert!(r.hits.is_empty() && r.objects.is_empty() && r.effects.is_empty());
    }
}

#[test]
fn resetting_during_the_overlap_clears_both_objects_before_the_last_hit() {
    let mut s = start(scene(json!([bag("fixed", 713)])));
    s.play_to(1900.);
    assert_eq!(s.report().hits.len(), 14);
    assert_eq!(s.world().objects().len(), 2);
    s.reset();
    s.advance(3200.);
    assert!(s.report().hits.is_empty() && s.report().voices.is_empty());
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.world().cooldown(113), 0.);
    assert!(s.press_skill(SLASH, 0));
    s.input("A", false);
    s.advance(3200.);
    let r = s.report();
    assert_eq!((r.costs.len(), r.hits.len(), r.removals.len()), (1, 15, 2));
}
