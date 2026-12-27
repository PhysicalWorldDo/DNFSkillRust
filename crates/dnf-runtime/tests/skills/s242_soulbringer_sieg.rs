//! 7142, 0:2:242 Lv7. Right B/C, left A/B and empty A/B.
//! Both bag setups keep x=713. Facing left, each attack overlaps the bag
//! by 5 units. The 18 additional native accepts on unit 262144 only run
//! extra_dispatch. No bag write belongs to it. The scene supplies no such unit.
//! Times in ms from input_queued. The bag locks HP. Native contacts and
//! HP requests have distinct clocks, even when Rust settles in one update.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::{Event, EventKind};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const SIEG: SkillKey = SkillKey::new(0, 2, 242);
const BODY: u32 = 25795;
const WIND: u32 = 25796;
const SWORD: u32 = 25797;
const FALL: u32 = 25798;
const HP: i64 = 4_675_375_616;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Setup {
    Right,
    Left,
    Empty,
}
use Setup::{Empty, Left, Right};

fn session(setup: Setup) -> Session {
    let mut scene = Scenario::new(SIEG, 0).unwrap();
    let dir = if setup == Left { -1 } else { 1 };
    scene.options = json!({
        "level":7,"variant":0,"speed":148.5,"seed":20261220,
        "x":613,"y":255,"z":0,"dir":dir,"hp":10000,"mp":10000,"cubes":100,
        "targets":[]
    });
    if setup != Empty {
        scene.options["targets"] = json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":HP}]);
    }
    scene.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
    Session::new(crate::media(), scene).unwrap()
}

fn complete(setup: Setup) -> Session {
    let mut s = session(setup);
    s.play_to(8000.);
    s
}

fn registered(s: &Session, id: u32) -> &Event {
    let mut found = s
        .events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Register { object, .. } if object == id));
    let event = found.next().unwrap_or_else(|| panic!("missing {id}"));
    assert!(found.next().is_none(), "duplicate registration of {id}");
    event
}

// Identify the live entity before taking per-source ordinals. A global zip
// pairs the ninth wind hit with the body strike on the failing build.
fn impacts(s: &Session, id: u32) -> (Vec<f64>, Vec<f64>) {
    let source = registered(s, id);
    let mut accepted = Vec::new();
    let mut written = Vec::new();
    for e in s.events().iter().filter(|e| e.entity == source.entity) {
        match &e.kind {
            EventKind::Accept { target } if target == "1" => accepted.push(e.time),
            EventKind::Write { target, .. } if target == "1" => written.push(e.time),
            _ => {}
        }
    }
    (accepted, written)
}

// The same body enters frame zero in Start, Ready and Finish.
fn body_starts(s: &Session) -> [f64; 3] {
    let body = registered(s, BODY).entity;
    let starts: Vec<_> = s
        .events()
        .iter()
        .filter(|e| e.entity == body && matches!(e.kind, EventKind::Frame { frame: 0 }))
        .map(|e| e.time)
        .collect();
    starts.try_into().expect("expected Start, Ready and Finish")
}

// Allow one world step outside the two observed input-relative values.
// The ordering assertions below are strict even inside that interval.
fn observed(s: &Session, points: &[(&str, f64, [f64; 2])]) {
    let step = s.world().base_step();
    let mut failures = Vec::new();
    for &(label, at, [b, c]) in points {
        if !(b.min(c) - step..=b.max(c) + step).contains(&at) {
            failures.push(format!("{label} {at} ms, B {b}, C {c}, step {step}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn check_world(setup: Setup) {
    let mut s = session(setup);
    let (x, dir) = if setup == Left { (361., -1) } else { (865., 1) };
    let (body, wind, idle) = match setup {
        Right => ([536.307, 534.780], [536.871, 535.327], [826.962, 826.518]),
        Left => ([530.594, 533.645], [531.173, 534.209], [826.464, 826.638]),
        Empty => ([531.008, 534.768], [534.168, 535.316], [823.741, 825.583]),
    };
    s.play_to(600.);
    let actor = s.world().active().unwrap();
    let cast = actor.origin.cast;
    assert_eq!(actor.request().key, SIEG);
    assert_ne!(cast, 0);
    let checkpoints: &[(f64, &[u32])] = &[
        (600., &[BODY, WIND]),
        (1000., &[BODY, WIND]),
        (2300., &[BODY, WIND, SWORD]),
        (2900., &[BODY, WIND]),
        (3500., &[BODY]),
        (4400., &[BODY, FALL]),
        (6800., &[BODY]),
        (8000., &[]),
    ];
    for &(at, expected) in checkpoints {
        s.play_to(at);
        assert_eq!(s.world().active().is_some(), at == 600.);
        if setup == Empty {
            assert!(s.world().targets().is_empty());
        } else {
            assert_eq!(s.world().targets().len(), 1);
            let bag = &s.world().targets()[0];
            assert_eq!(
                (bag.pose.x, bag.pose.y, bag.pose.z, bag.hp),
                (713., 255., 0., HP)
            );
        }
        let objects = s.world().objects();
        assert_eq!(objects.len(), expected.len(), "at {at} ms");
        for &id in expected {
            let entity = registered(&s, id).entity;
            let obj = objects
                .iter()
                .find(|o| o.track.origin.entity == entity)
                .unwrap();
            let t = &obj.track;
            assert_eq!(
                (t.object, t.origin.cast, t.request().key),
                (Some(id), cast, SIEG)
            );
            let y = if id == WIND { 256. } else { 254. };
            assert_eq!((t.pose.x, t.pose.y, t.pose.z, t.pose.dir), (x, y, 0., dir));
        }
    }
    let r = s.report();
    assert_eq!(r.begin, [(0., 242)]);
    assert_eq!(r.end.len(), 1);
    assert_eq!((r.end[0].1, r.end[0].2.as_str()), (242, "complete"));
    assert!(r.motions[0].1.ends_with("zigadvent_new.ani"));
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert!(s.world().effects().is_empty());
    assert_eq!(r.objects.len(), 4);
    assert_eq!(
        r.removals.iter().map(|r| r.1).collect::<Vec<_>>(),
        [SWORD, WIND, FALL, BODY]
    );
    if setup == Empty {
        assert!(r.contacts.is_empty() && r.hits.is_empty());
    }
    observed(
        &s,
        &[
            ("body", registered(&s, BODY).time, body),
            ("wind", registered(&s, WIND).time, wind),
            ("idle", r.end[0].0, idle),
        ],
    );
}

#[test]
fn actor_recovers_while_the_original_pair_and_later_children_keep_their_offsets() {
    check_world(Right);
}

#[test]
fn facing_left_mirrors_only_the_objects_and_keeps_the_bag_on_the_right() {
    check_world(Left);
}

#[test]
fn empty_room_keeps_all_four_objects_and_retires_them_without_a_contact_or_write() {
    check_world(Empty);
}

fn check_bag_sources(setup: Setup) {
    let s = complete(setup);
    let cast = s
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Begin { .. }))
        .unwrap()
        .cast;
    assert_ne!(cast, 0);
    let mut live = BTreeMap::new();
    let mut installed = BTreeMap::new();
    let mut pending = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut writes = BTreeMap::<u32, usize>::new();
    let mut retired = Vec::new();
    for e in s.events() {
        match &e.kind {
            // A spawn can install its strike before Register. The body installs
            // on its first motion change. Both must be ready before Accept.
            EventKind::Install { key, .. } if e.skill == SIEG => {
                installed.insert(e.entity, key.as_str());
            }
            EventKind::Register { object, .. } => {
                assert_ne!(e.entity, 0);
                assert!(seen.insert(e.entity));
                live.insert(e.entity, *object);
            }
            EventKind::Accept { target } => {
                assert!(live.contains_key(&e.entity) && installed.contains_key(&e.entity));
                if target == "1" {
                    assert!(pending.insert(e.entity));
                } else {
                    assert!(setup == Left && target == "262144");
                }
            }
            EventKind::Write {
                target,
                key,
                before,
                after,
                net,
                ..
            } => {
                assert!(pending.remove(&e.entity));
                let id = live[&e.entity];
                let expected = match id {
                    BODY => "zig",
                    WIND => "zigwind",
                    SWORD => "zigsword",
                    FALL => "zigfall",
                    _ => panic!("unexpected source {id}"),
                };
                assert_eq!((installed[&e.entity], key.as_str()), (expected, expected));
                assert_eq!((target.as_str(), *before, *after, *net), ("1", HP, HP, 0));
                *writes.entry(id).or_default() += 1;
            }
            EventKind::Remove { object } => {
                assert_eq!(live.remove(&e.entity), Some(*object));
                assert!(!pending.contains(&e.entity));
                retired.push(*object);
            }
            _ => continue,
        }
        assert_eq!((e.skill, e.cast), (SIEG, cast));
    }
    assert!(live.is_empty() && pending.is_empty());
    assert_eq!(retired, [SWORD, WIND, FALL, BODY]);
    assert_eq!(
        writes,
        BTreeMap::from([(BODY, 1), (WIND, 15), (SWORD, 1), (FALL, 1)])
    );
}

#[test]
fn every_bag_write_has_a_matching_contact_and_installed_attack_on_one_live_source() {
    check_bag_sources(Right);
}

#[test]
fn five_units_of_overlap_behind_the_actor_still_give_the_bag_exactly_eighteen_writes() {
    check_bag_sources(Left);
}

fn check_order(setup: Setup) {
    let s = complete(setup);
    let (wind, wind_hp) = impacts(&s, WIND);
    let (body, body_hp) = impacts(&s, BODY);
    assert_eq!(
        (wind.len(), wind_hp.len(), body.len(), body_hp.len()),
        (15, 15, 1, 1)
    );
    let contact = [wind[7], body[0], wind[8]];
    let write = [wind_hp[7], body_hp[0], wind_hp[8]];
    let ordered = |[a, b, c]: [f64; 3]| a < b && b < c;
    assert!(
        ordered(contact) && ordered(write),
        "expected wind 8 < body < wind 9, got contacts {contact:?}, writes {write:?}"
    );
}

#[test]
fn body_contact_and_write_are_both_between_wind_eight_and_nine() {
    check_order(Right);
}

#[test]
fn body_is_also_between_wind_eight_and_nine_on_the_bag_behind_the_actor() {
    check_order(Left);
}

#[test]
fn wind_pulses_continue_after_actor_recovery_and_stop_before_the_sword() {
    let s = complete(Right);
    let (wind, hp) = impacts(&s, WIND);
    let idle = s.report().end[0].0;
    assert_eq!((wind.len(), hp.len()), (15, 15));
    assert!(wind[1] < idle && idle < wind[2]);
    assert!(hp[14] < registered(&s, SWORD).time);
    observed(
        &s,
        &[
            ("first contact", wind[0], [651.471, 651.058]),
            ("first write", hp[0], [651.963, 651.567]),
            ("eighth contact", wind[7], [1334.660, 1336.281]),
            ("eighth write", hp[7], [1335.052, 1336.701]),
            ("ninth contact", wind[8], [1435.544, 1437.812]),
            ("ninth write", hp[8], [1435.905, 1438.178]),
            ("last contact", wind[14], [2036.122, 2038.073]),
            ("last write", hp[14], [2036.482, 2038.453]),
        ],
    );
}

#[test]
fn body_strike_follows_the_start_motion() {
    let s = complete(Right);
    let (contact, hp) = impacts(&s, BODY);
    observed(
        &s,
        &[
            ("ready frame 0", body_starts(&s)[1], [1422.685, 1420.277]),
            ("body contact", contact[0], [1422.859, 1420.420]),
            ("body write", hp[0], [1423.297, 1420.927]),
        ],
    );
}

#[test]
fn sword_hits_on_the_transition_to_finish() {
    let s = complete(Right);
    let (contact, hp) = impacts(&s, SWORD);
    let finish = body_starts(&s)[2];
    assert!((registered(&s, SWORD).time - finish).abs() <= s.world().base_step());
    observed(
        &s,
        &[
            ("finish frame 0", finish, [2202.183, 2200.299]),
            ("sword contact", contact[0], [2206.176, 2204.634]),
            ("sword write", hp[0], [2206.694, 2205.272]),
        ],
    );
}

#[test]
fn fall_registers_from_body_frame_25_and_delivers_the_last_hit() {
    let s = complete(Right);
    let body = registered(&s, BODY).entity;
    let marker = s
        .events()
        .iter()
        .find(|e| e.entity == body && matches!(e.kind, EventKind::Frame { frame: 25 }))
        .unwrap();
    let fall = registered(&s, FALL);
    assert_eq!(marker.cast, fall.cast);
    assert!((0.0..=s.world().base_step()).contains(&(fall.time - marker.time)));
    let (contact, hp) = impacts(&s, FALL);
    assert_eq!(s.report().hits.last().unwrap().0, hp[0]);
    observed(
        &s,
        &[
            ("finish frame 25", marker.time, [4202.861, 4200.574]),
            ("fall contact", contact[0], [4205.402, 4205.704]),
            ("fall write", hp[0], [4205.842, 4206.133]),
        ],
    );
}

#[test]
fn facing_left_preserves_the_bag_impact_times_for_all_four_sources() {
    let s = complete(Left);
    let (wind, wind_hp) = impacts(&s, WIND);
    let (body, body_hp) = impacts(&s, BODY);
    let (sword, sword_hp) = impacts(&s, SWORD);
    let (fall, fall_hp) = impacts(&s, FALL);
    observed(
        &s,
        &[
            ("first contact", wind[0], [648.121, 651.526]),
            ("first write", wind_hp[0], [649.397, 654.148]),
            ("body contact", body[0], [1414.013, 1422.062]),
            ("body write", body_hp[0], [1414.395, 1422.452]),
            ("ninth contact", wind[8], [1431.857, 1433.861]),
            ("ninth write", wind_hp[8], [1432.214, 1434.225]),
            ("last wind contact", wind[14], [2030.846, 2034.294]),
            ("last wind write", wind_hp[14], [2031.236, 2034.683]),
            ("sword contact", sword[0], [2196.592, 2206.064]),
            ("sword write", sword_hp[0], [2196.968, 2206.686]),
            ("fall contact", fall[0], [4197.683, 4205.447]),
            ("fall write", fall_hp[0], [4198.452, 4205.912]),
        ],
    );
}

fn check_lifecycle(setup: Setup) {
    let s = complete(setup);
    let r = s.report();
    let removed = |id| r.removals.iter().find(|e| e.1 == id).unwrap().0;
    // Native registration_result and destructor_begin, both relative to input.
    let [sword, fall, sword_end, wind_end, fall_end, body_end] = match setup {
        Right => [
            [2202.531, 2200.633],
            [4203.222, 4200.997],
            [2693.994, 2686.433],
            [3184.778, 3183.459],
            [4911.004, 4908.276],
            [6968.813, 6965.484],
        ],
        Left => [
            [2193.398, 2202.784],
            [4192.996, 4202.905],
            [2683.558, 2692.376],
            [3182.571, 3184.474],
            [4901.947, 4909.297],
            [6962.285, 6965.867],
        ],
        Empty => [
            [2196.893, 2197.509],
            [4195.441, 4197.186],
            [2688.468, 2685.639],
            [3184.265, 3183.451],
            [4907.867, 4904.499],
            [6962.635, 6962.644],
        ],
    };
    observed(
        &s,
        &[
            ("sword registration", registered(&s, SWORD).time, sword),
            ("fall registration", registered(&s, FALL).time, fall),
            ("sword removal", removed(SWORD), sword_end),
            ("wind removal", removed(WIND), wind_end),
            ("fall removal", removed(FALL), fall_end),
            ("body removal", removed(BODY), body_end),
        ],
    );
}

#[test]
fn right_bag_uses_the_observed_registration_and_removal_times() {
    check_lifecycle(Right);
}

#[test]
fn left_bag_uses_the_observed_registration_and_removal_times() {
    check_lifecycle(Left);
}

#[test]
fn empty_room_uses_the_observed_registration_and_removal_times() {
    check_lifecycle(Empty);
}
