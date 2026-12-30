//! Recovery windows use the body animation's tagged frame, independent
//! of elapsed milliseconds, the highlighted shortcut and object tracks.
#[path = "cn1453_cancel/accel.rs"]
mod accel;
#[path = "cn1453_cancel/combination.rs"]
mod combination;
#[path = "cn1453_cancel/jump.rs"]
mod jump;
#[path = "cn1453_cancel/recovery.rs"]
mod recovery;
#[path = "cn1453_cancel/repeat.rs"]
mod repeat;
#[path = "cn1453_cancel/wind.rs"]
mod wind;

use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn key(id: u32) -> SkillKey {
    SkillKey::new(14, 5, id)
}

fn press(s: &mut Session, id: u32, v: u32) -> bool {
    let ok = s.press_skill(key(id), v);
    s.input("A", false);
    ok
}

fn start(id: u32, v: u32, released: bool, levels: Value) -> Session {
    let mut scene = Scenario::new(key(id), v).unwrap();
    scene.options["passives"] = levels;
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    if released {
        assert!(press(&mut s, 315, 0));
        s.advance(2400.);
        assert!(s.world().flag("infighterAggressive"));
    }
    assert!(press(&mut s, id, v), "{id} VP{v}");
    s
}

fn seek(s: &mut Session, stage: usize, frame: i32) {
    for _ in 0..800 {
        let t = s.world().active().expect("missed recovery marker");
        if t.index == stage && t.frame >= frame && t.freeze <= 0. {
            // 315 frame 15 has a zero delay. Its marker and the next
            // drawable pose must belong to the very same animation edge.
            assert_eq!(
                t.frame_start(t.frame as usize),
                t.frame_start(frame as usize)
            );
            return;
        }
        s.advance(4.);
    }
    panic!("no stage {stage}, frame {frame}");
}

#[test]
fn will_of_fist_windows_open_on_the_authored_cel_and_keep_paid_costs() {
    for (id, v, stage, frame) in [
        (302, 0, 2, 4),
        (302, 1, 2, 4),
        (302, 2, 0, 11),
        (303, 0, 2, 3),
        (303, 2, 2, 3),
        (304, 0, 2, 2),
        (304, 1, 2, 2),
        (304, 2, 2, 2),
        (308, 0, 1, 3),
        (308, 1, 1, 3),
        (308, 2, 0, 15),
        (315, 0, 0, 15),
    ] {
        let mut s = start(id, v, false, json!({}));
        let next = if id == 304 { 302 } else { 304 };
        seek(&mut s, stage, frame - 1);
        let mp = s.world().actor().mp;
        let paid = s.world().cooldown(id);
        assert!(!press(&mut s, next, 0), "early {id} VP{v}");
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(id), paid);
        assert_eq!(s.world().active().unwrap().skill(), id);
        seek(&mut s, stage, frame);
        let old = s.world().cooldown(id);
        assert!(press(&mut s, next, 0), "marker {id} VP{v}");
        assert_eq!(s.world().active().unwrap().skill(), next);
        assert_eq!(s.world().cooldown(id), old);
        assert!(s.world().actor().mp < mp);
        assert!(s.world().cooldown(next) > 0.);
    }
}

#[test]
fn aggressive_cancel_requires_the_release_branch_and_the_actual_offset() {
    for (id, v, stage, frame) in [
        (305, 0, 2, 4),
        (305, 1, 2, 4),
        (305, 2, 2, 4),
        (309, 0, 0, 4),
        (309, 1, 0, 4),
        (309, 2, 0, 2),
        (311, 0, 2, 1),
        (311, 1, 1, 2),
        (311, 2, 0, 7),
        (312, 0, 2, 3),
        (312, 1, 2, 3),
        (312, 2, 0, 4),
    ] {
        let mut s = start(id, v, true, json!({}));
        seek(&mut s, stage, frame - 1);
        assert!(!press(&mut s, 304, 0), "early {id} VP{v}");
        seek(&mut s, stage, frame);
        if (id, v) == (311, 2) {
            // The sixth frame's moveZ returns the body to ground before
            // the seventh frame opens the release-only shortcut.
            assert_eq!(s.world().actor().pose.z, 0.);
        }
        assert!(press(&mut s, 304, 0), "release {id} VP{v}");
        assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
    }
    for (id, v, stage, frame) in [
        (305, 0, 2, 4),
        (309, 0, 1, 2),
        (309, 2, 0, 2),
        (311, 1, 1, 1),
        (311, 2, 0, 7),
        (312, 0, 2, 3),
        (312, 2, 0, 4),
    ] {
        let mut s = start(id, v, false, json!({}));
        seek(&mut s, stage, frame);
        assert!(!press(&mut s, 304, 0), "ordinary {id} VP{v}");
        assert_eq!(s.world().active().unwrap().skill(), id);
    }
    let mut fixed = start(309, 1, false, json!({}));
    seek(&mut fixed, 0, 4);
    assert!(fixed.world().flag("infighterAggressive"));
    assert!(press(&mut fixed, 304, 0));
}

#[test]
fn no_cancel_from_a_shared_dash_tag_disabled_passive_or_failed_destination() {
    for vp in 0..=2 {
        let mut s = start(303, vp, false, json!({}));
        seek(&mut s, 1, 1);
        assert!(!press(&mut s, 304, 0));
    }
    for levels in [json!({"284":0}), json!({"302":0})] {
        let mut s = start(304, 0, false, levels);
        seek(&mut s, 2, 2);
        assert!(!press(&mut s, 302, 0));
        assert_eq!(s.world().active().unwrap().skill(), 304);
    }
    let mut s = start(304, 0, false, json!({}));
    seek(&mut s, 2, 2);
    assert!(!press(&mut s, 304, 1));
    assert_eq!(s.world().active().unwrap().variant(), 0);
}

#[test]
fn weaving_can_cut_an_ordinary_windup_but_not_an_aggressive_or_awakening_one() {
    for id in [302, 303, 304, 308, 315, 305, 309, 311, 312, 316] {
        let mut s = start(id, 0, false, json!({}));
        s.advance(20.);
        let ordinary = matches!(id, 302 | 303 | 304 | 308 | 315);
        assert_eq!(press(&mut s, 288, 0), ordinary, "{id}");
        if ordinary {
            assert_eq!(s.world().active().unwrap().skill(), 288);
            assert!(press(&mut s, if id == 304 { 302 } else { 304 }, 0));
        } else {
            assert_eq!(s.world().active().unwrap().skill(), id);
        }
    }
}

#[test]
fn a_completed_split_punch_keeps_the_next_part_through_a_recovery_cancel() {
    for (id, frame) in [(308, 15), (311, 6)] {
        let mut s = start(id, 2, id == 311, json!({}));
        if id == 311 {
            s.advance(600.);
            assert!(press(&mut s, 311, 2));
        }
        seek(&mut s, 0, frame);
        assert!(press(&mut s, 304, 0));
        s.advance(1100.);
        let paid = s.world().cooldown(id);
        let mp = s.world().actor().mp;
        assert!(press(&mut s, id, 2));
        let t = s.world().active().unwrap();
        assert!(
            t.stage.motion.contains(if id == 308 {
                "vpattack2"
            } else {
                "vp02_finish"
            }),
            "{}",
            t.stage.motion
        );
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(id), paid);
    }
}

#[test]
fn combination_handoff_accepts_hurricane_on_contact_and_in_late_recovery() {
    // K05/K06 cover ~400 and ~943 ms. K259 actually pressed G at
    // 800.1 ms, with both skills unevolved. It began during hit stop.
    let mut s = start(304, 0, false, json!({}));
    s.advance(400.);
    assert!(!press(&mut s, 302, 0));
    s.advance(400.);
    assert!(s.world().active().unwrap().freeze > 0.);
    assert!(press(&mut s, 302, 0));
    assert_eq!(s.world().active().unwrap().skill(), 302);
    assert_eq!(s.report().hits.len(), 3);

    let mut s = start(304, 0, false, json!({}));
    s.advance(943.);
    assert_eq!(s.world().active().unwrap().skill(), 304);
    assert!(press(&mut s, 302, 0));
    assert_eq!(s.world().active().unwrap().skill(), 302);
    assert_eq!(s.report().hits.len(), 3);
}

#[test]
fn accel_drive_object_completes_under_its_original_owner_after_the_next_shortcut() {
    use dnf_sim::world::EventKind;
    // K07-YG1300 was already in release before Y. Also exercise the
    // slower transition from an unfilled gauge without changing the input.
    for precharged in [true, false] {
        let mut s = Session::new(Arc::clone(&MEDIA), Scenario::new(key(315), 0).unwrap()).unwrap();
        if precharged {
            s.advance(35020.);
            assert!(s.world().flag("infighterAggressive"));
        }
        assert!(press(&mut s, 315, 0));
        let original = s.world().active().unwrap().origin.cast;
        s.advance(1320.36);
        // At the very same input, only the precharged branch has
        // reached frame 19. The normal cast must still spawn it later.
        let already_spawned = s
            .world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(109128449) && o.track.origin.cast == original);
        assert_eq!(already_spawned, precharged);
        let handoff = s.world().now();
        assert!(press(&mut s, 302, 0));
        let next = s.world().active().unwrap().origin.cast;
        assert_ne!(next, original);
        s.advance(3400.);
        let mut registrations = s.events().iter().filter(|e| {
            e.cast == original
                && matches!(
                    e.kind,
                    EventKind::Register {
                        object: 109128449,
                        ..
                    }
                )
        });
        let object = registrations.next().unwrap();
        assert!(registrations.next().is_none());
        assert_eq!(object.time <= handoff, precharged);
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    EventKind::Write {
                        damage_input: Some(_),
                        ..
                    }
                )
            })
            .collect();
        let pulses: Vec<_> = writes.iter().filter(|e| e.cast == original).collect();
        assert_eq!(pulses.len(), 3);
        assert!(
            pulses
                .iter()
                .all(|e| e.skill == key(315) && e.entity == object.entity)
        );
        assert!(pulses.last().unwrap().time > handoff);
        for pair in pulses.windows(2) {
            assert!((pair[1].time - pair[0].time - 100.).abs() <= 10.);
        }
        assert_eq!(
            writes
                .iter()
                .filter(|e| e.cast == next && e.skill == key(302))
                .count(),
            8
        );
        assert!(
            s.world()
                .objects()
                .iter()
                .all(|o| o.track.origin.cast != original)
        );
        assert!(s.world().active().is_none());
    }
}

#[test]
fn released_first_slam_lands_before_the_combination_handoff() {
    // K09-YRH336. One physical R followed by H, without a second R.
    // The Y opener wasn't in release until that same cast activated it.
    for next in [304, 302] {
        let mut s = start(315, 0, false, json!({}));
        s.advance(2536.08);
        assert!(s.world().flag("infighterAggressive"));
        assert!(press(&mut s, 311, 2));
        let at = s.world().actor().pose;
        let first = s.world().active().unwrap().origin.cast;
        s.advance(40.);
        assert_eq!(s.world().actor().pose.z, 0.);
        assert_eq!(s.world().actor().pose.x, at.x);
        s.advance(170.);
        let peak = s.world().actor().pose;
        assert!((peak.z - 25.).abs() <= 1.);
        assert!(peak.x > at.x);
        assert!(!press(&mut s, next, 0));
        s.advance(129.14);
        let t = s.world().active().unwrap();
        assert_eq!(t.origin.cast, first);
        assert!(t.frame >= 7);
        assert_eq!(t.pose.z, 0.);
        let paid = s.world().cooldown(311);
        assert!(press(&mut s, next, 0));
        assert_eq!(s.world().active().unwrap().skill(), next);
        assert!(s.world().has("brutalCombinationSecond"));
        assert_eq!(s.world().cooldown(311), paid);
        s.advance(3300.);
        assert!(s.world().flag("infighterAggressive"));
        assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
        assert!(s.world().has("brutalCombinationSecond"));
        let mp = s.world().actor().mp;
        assert!(press(&mut s, 311, 2));
        assert!(
            s.world()
                .active()
                .unwrap()
                .stage
                .motion
                .ends_with("vp02_2_body.ani")
        );
        assert_eq!(s.world().actor().mp, mp);
    }
}

#[test]
fn released_violent_crush_rejects_an_early_hurricane_but_hands_off_after_the_hit() {
    // K10-YWG300/+323.30 ms started with a full gauge, while
    // K10-YWG650/+651.57 ms used Y to release it. Both W casts use VP0.
    for (precharged, w_at, gap, accepted) in [
        (true, 2537.1022, 323.2977, false),
        (false, 2526.6951, 651.5661, true),
    ] {
        let mut s = Session::new(Arc::clone(&MEDIA), Scenario::new(key(315), 0).unwrap()).unwrap();
        if precharged {
            s.advance(35020.);
            assert!(s.world().flag("infighterAggressive"));
        }
        assert!(press(&mut s, 315, 0));
        s.advance(w_at);
        assert!(press(&mut s, 309, 0));
        assert!(
            s.world()
                .active()
                .unwrap()
                .stage
                .motion
                .ends_with("violentcrushaggresive_body.ani")
        );
        s.advance(gap);
        let paid = s.world().cooldown(309);
        assert_eq!(press(&mut s, 302, 0), accepted);
        assert_eq!(s.world().cooldown(309), paid);
        assert_eq!(
            s.world().active().unwrap().skill(),
            if accepted { 302 } else { 309 }
        );
        s.advance(2600.);
        let mut hits = [0; 2];
        for e in s.events() {
            if matches!(
                e.kind,
                dnf_sim::world::EventKind::Write {
                    damage_input: Some(_),
                    ..
                }
            ) {
                match e.skill.id {
                    309 => hits[0] += 1,
                    302 => hits[1] += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(hits, [1, if accepted { 8 } else { 0 }]);
    }
}
