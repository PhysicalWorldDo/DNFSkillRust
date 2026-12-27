//! Handling Sword, 0:1:245. The 7142 preset allowed both cast orders.
//! The awakening selector itself was not observed.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::collections::BTreeSet;

const SWORDS: SkillKey = SkillKey::new(0, 1, 245);
const PENTASTRIKE: SkillKey = SkillKey::new(0, 1, 114);
const COMBO: SkillKey = SkillKey::new(0, 1, 67);

fn session(empty: bool) -> Session {
    facing(empty, 1)
}

fn facing(empty: bool, dir: i32) -> Session {
    let mut scene = Scenario::new(SWORDS, 0).unwrap();
    scene.inputs.clear();
    scene.options["dir"] = json!(dir);
    scene.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"id":"bag", "x":713, "y":255, "dir":1, "mode":"lock", "hp":4_675_375_616_i64}])
    };
    Session::new(crate::media(), scene).unwrap()
}

fn press(s: &mut Session, ms: f64, key: SkillKey) {
    s.play_to(ms);
    assert!(s.press_skill(key, 0), "{key} at {ms}");
    s.play_to(ms + 39.);
    s.input("A", false);
}

fn swords(s: &Session) -> BTreeSet<u64> {
    s.world()
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(25576))
        .map(|o| o.track.origin.entity)
        .collect()
}

// RemoveEntity changes World immediately without emitting a Remove event.
// Inspect the interval after recall and before 25577 can appear.
fn recalled(s: &Session) {
    assert!(swords(s).is_empty());
    assert!(!s.world().has("swords"));
    assert!(s.world().timer("swordEscort").is_none());
    assert!(s.world().timer("swordRegroup").is_none());
    assert!(s.world().timer("swordRelease").is_some());
    assert!(registered(s, 25577).is_empty());
}

fn writes(s: &Session, key: SkillKey) -> usize {
    s.events()
        .iter()
        .filter(|e| e.skill == key && matches!(e.kind, EventKind::Write { .. }))
        .count()
}

// Keep one world across both real shortcuts. The empty room still has two
// scenery contacts per Pentastrike pulse. Neither is a sandbag HP request.
fn after_summon(ms: f64, empty: bool) {
    let mut s = session(empty);
    press(&mut s, 0., SWORDS);
    s.play_to(ms);
    let ids = swords(&s);
    let cast = s.world().timer("swordEscort").unwrap().origin.cast;
    assert_eq!(ids.len(), 5);
    let ready = s.world().ready_at(245);
    press(&mut s, ms, PENTASTRIKE);
    let mut flights = vec![];
    let mut flying = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for step in 2..=400 {
        s.play_to(ms + 19.5 * step as f64);
        for o in s.world().objects() {
            let t = &o.track;
            if t.object != Some(25576) {
                continue;
            }
            let id = t.origin.entity;
            assert!(ids.contains(&id));
            assert_eq!(t.origin.cast, cast);
            let clip = t.motion.clock.path.rsplit('/').next().unwrap();
            seen.insert(clip.to_owned());
            if clip == "handlingsword_flyingsword_eff_b.ani" {
                if flying.insert(id) {
                    flights.push((id, [t.pose.x, t.pose.y, t.pose.z]));
                }
            } else {
                flying.remove(&id);
            }
        }
    }
    assert_eq!(swords(&s), ids);
    assert_eq!(s.world().ready_at(245), ready);
    assert_eq!(s.report().costs.len(), 2);
    assert_eq!(writes(&s, PENTASTRIKE), if empty { 0 } else { 14 });
    assert_eq!(writes(&s, SWORDS), if empty { 0 } else { 7 });
    for e in s.events().iter().filter(|e| e.skill == SWORDS) {
        if let EventKind::Write {
            target, key, net, ..
        } = &e.kind
        {
            assert_eq!(e.cast, cast);
            assert!(ids.contains(&e.entity));
            assert_eq!((target.as_str(), key.as_str(), *net), ("bag", "attack1", 0));
        }
    }
    let bag = [713., 255., 111.];
    let right = [1400., 200., 33.];
    let left = [140., 290., 33.];
    // Independent B and C windows both end during launch 16. Check order
    // as well as total, including the contacts made by the swords themselves.
    let expected = if empty {
        [
            right, left, right, right, left, left, right, right, left, right, left, right, left,
            right, left,
        ]
    } else {
        [
            bag, right, left, bag, bag, right, left, right, left, bag, bag, bag, right, left, bag,
        ]
    };
    assert_eq!(flights.iter().map(|x| x.1).collect::<Vec<_>>(), expected);
    for id in ids {
        assert_eq!(flights.iter().filter(|f| f.0 == id).count(), 3);
    }
    for clip in [
        "handlingsword_launch_eff_g.ani",
        "handlingsword_returning_sword_normal_e.ani",
        "handlingsword_lifting_sword_normal_b.ani",
    ] {
        assert!(seen.contains(clip), "missing {clip}");
    }
    assert!(s.report().missing.is_empty());
    assert!(s.world().has("swords"));
    assert_eq!(s.world().actor().pose.x, 613.);
    assert!(
        !s.report()
            .objects
            .iter()
            .any(|e| matches!(e.1, 25577 | 25578))
    );
    s.reset();
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.world().timer("swordEscort").is_none());
    assert_eq!(s.world().ready_at(245), None);
}

#[test]
fn pentastrike_hits_reuse_the_five_summoned_swords_and_their_own_attack() {
    for ms in [2261.805, 2266.152] {
        after_summon(ms, false);
    }
}

#[test]
fn empty_room_contacts_launch_swords_without_creating_hp_requests() {
    for ms in [2250.127, 2287.067] {
        after_summon(ms, true);
    }
}

#[test]
fn previous_pentastrike_cannot_feed_a_later_summon() {
    for ms in [7049.310, 7104.526] {
        let mut s = session(false);
        press(&mut s, 0., PENTASTRIKE);
        s.play_to(ms);
        assert_eq!(writes(&s, PENTASTRIKE), 14);
        assert!(swords(&s).is_empty());
        press(&mut s, ms, SWORDS);
        s.play_to(ms + 2100.);
        assert_eq!(swords(&s).len(), 5);
        assert_eq!(writes(&s, SWORDS), 0);
        assert!(s.world().objects().iter().all(|o| {
            o.track
                .motion
                .clock
                .path
                .contains("handlingsword_stand_sword_normal")
        }));
        assert_eq!(
            s.world().timer("swordEscort").unwrap().value("remaining"),
            30.
        );
    }
}

fn registered(s: &Session, id: u32) -> Vec<f64> {
    s.report()
        .objects
        .iter()
        .filter(|e| e.1 == id)
        .map(|e| e.0)
        .collect()
}

fn check_groups(s: &Session, expected: [usize; 4]) {
    let mut counts = [0; 4];
    for e in s.events().iter().filter(|e| e.skill == SWORDS) {
        let EventKind::Write {
            target, key, net, ..
        } = &e.kind
        else {
            continue;
        };
        assert_eq!((target.as_str(), *net), ("bag", 0));
        let object = s
            .events()
            .iter()
            .find_map(|v| match v.kind {
                EventKind::Register { object, .. } if v.entity == e.entity && v.cast == e.cast => {
                    Some(object)
                }
                _ => None,
            })
            .unwrap();
        counts[match (object, key.as_str()) {
            (25576, "attack1") => 0,
            (25577, "attack2") => 1,
            (25578, "attack2") => 2,
            (25578, "attack3") => 3,
            v => panic!("unexpected object and attack {v:?}"),
        }] += 1;
    }
    assert_eq!(counts, expected);
}

#[test]
fn combo_releases_one_sword_on_contact_and_returns_the_same_unit() {
    for ms in [2245.840, 2292.321] {
        let mut s = session(false);
        press(&mut s, 0., SWORDS);
        s.play_to(ms);
        let ids = swords(&s);
        press(&mut s, ms, COMBO);
        s.play_to(ms + 440.);
        assert_eq!(writes(&s, COMBO), 2);
        assert_eq!(writes(&s, SWORDS), 0);
        s.play_to(ms + 760.);
        check_groups(&s, [1, 0, 0, 0]);
        s.play_to(ms + 14_400.);
        assert_eq!(registered(&s, 25576).len(), 5);
        assert_eq!(swords(&s), ids);
        assert_eq!(
            s.world().timer("swordEscort").unwrap().value("remaining"),
            29.
        );
        assert!(s.world().objects().iter().any(|o| {
            o.track.origin.entity == *ids.first().unwrap()
                && o.track
                    .motion
                    .clock
                    .path
                    .ends_with("stand_sword_normal_e.ani")
        }));
        check_groups(&s, [1, 0, 0, 0]);
        assert!(registered(&s, 25577).is_empty());
    }
}

#[test]
fn pressing_during_flight_waits_for_the_replacement_before_finishing() {
    for (combo, again) in [(2257.447, 3516.845), (2253.801, 3533.021)] {
        let mut s = session(false);
        press(&mut s, 0., SWORDS);
        press(&mut s, combo, COMBO);
        let ids = swords(&s);
        press(&mut s, again, SWORDS);
        s.play_to(again + 500.);
        assert_eq!(swords(&s).intersection(&ids).count(), 4);
        assert_eq!(swords(&s).len(), 5);
        s.play_to(again + 5000.);
        assert_eq!(swords(&s).len(), 5);
        assert!(registered(&s, 25577).is_empty());
        s.play_to(again + 5300.);
        recalled(&s);
        s.play_to(again + 13_000.);
        let start = registered(&s, 25577);
        assert_eq!(start.len(), 1);
        assert!((start[0] - again - 5408.).abs() < 20., "{start:?}");
        assert_eq!(registered(&s, 25578).len(), 1);
        assert_eq!(writes(&s, COMBO), 2);
        check_groups(&s, [1, 10, 4, 2]);
        assert_eq!(s.report().costs.len(), 2);
        assert_eq!(swords(&s).len(), 5);
        assert!(swords(&s).is_disjoint(&ids));
        assert!(s.report().missing.is_empty());
    }
}

#[test]
fn whiff_does_not_send_a_sword_or_delay_the_empty_room_finisher() {
    for (combo, again) in [(2262.841, 3537.370), (2278.159, 3573.850)] {
        let mut s = session(true);
        press(&mut s, 0., SWORDS);
        press(&mut s, combo, COMBO);
        s.play_to(again);
        assert_eq!(
            s.world().timer("swordEscort").unwrap().value("remaining"),
            30.
        );
        assert_eq!(registered(&s, 25576).len(), 5);
        assert!(registered(&s, 20029).is_empty());
        press(&mut s, again, SWORDS);
        recalled(&s);
        s.play_to(again + 300.);
        let blade = s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(25577))
            .unwrap();
        let p = blade.track.pose;
        assert_eq!([p.x, p.y, p.z], [763., 257., 80.]);
        s.play_to(again + 13_000.);
        assert_eq!(swords(&s).len(), 5);
        assert_eq!(registered(&s, 25578).len(), 1);
        assert!(s.report().hits.is_empty());
    }
}

#[test]
fn direct_repress_removes_all_five_guards_on_the_input_update() {
    for (empty, dir, inputs) in [
        (false, 1, [2263.485, 2284.700]),
        (false, -1, [2262.253, 2246.091]),
        (true, 1, [2249.875, 2274.727]),
    ] {
        for ms in inputs {
            let mut s = facing(empty, dir);
            press(&mut s, 0., SWORDS);
            s.play_to(ms);
            let ids = swords(&s);
            assert_eq!(ids.len(), 5);
            assert_eq!(s.world().actor().pose.dir, dir);
            let before = s.world().now();
            assert!(s.press_skill(SWORDS, 0));
            assert_eq!(s.world().now(), before);
            recalled(&s);
            s.play_to(ms + 39.);
            s.input("A", false);
            s.play_to(ms + 150.);
            recalled(&s);
            s.play_to(ms + 300.);
            assert!(swords(&s).is_empty());
            assert_eq!(registered(&s, 25577).len(), 1);
            s.play_to(ms + 7000.);
            assert_eq!(swords(&s).len(), 5);
            assert!(swords(&s).is_disjoint(&ids));
        }
    }
}

#[test]
fn manual_finisher_restores_the_guard_without_repaying_or_looping() {
    for ms in [2263.485, 2284.700] {
        let mut s = session(false);
        press(&mut s, 0., SWORDS);
        s.play_to(ms);
        let ids = swords(&s);
        press(&mut s, ms, SWORDS);
        s.play_to(ms + 14_900.);
        check_groups(&s, [0, 10, 4, 2]);
        assert_eq!(swords(&s).len(), 5);
        assert!(swords(&s).is_disjoint(&ids));
        assert_eq!(s.report().costs.len(), 1);
        assert_eq!(s.world().ready_at(245), Some(170000.));
        s.play_to(50_000.);
        assert_eq!(registered(&s, 25577).len(), 1);
        assert_eq!(registered(&s, 25578).len(), 1);
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn natural_expiry_starts_only_after_the_full_guard_duration() {
    let mut s = session(false);
    press(&mut s, 0., SWORDS);
    s.play_to(40_700.);
    assert!(s.world().has("swords"));
    assert_eq!(swords(&s).len(), 5);
    s.play_to(40_800.);
    recalled(&s);
    s.play_to(44_800.);
    assert!(!s.world().has("swords"));
    assert!(swords(&s).is_empty());
    assert!((registered(&s, 25577)[0] - 40_932.).abs() < 19.5);
    check_groups(&s, [0, 10, 4, 0]);
    // Rust cleanup only. The live event windows end before the final hit.
    s.play_to(50_000.);
    assert_eq!(s.report().costs.len(), 1);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}

#[test]
fn related_shortcut_obeys_summon_state_and_the_real_combo_mp_cost() {
    let mut s = session(false);
    assert!(!s.input("linked", true));
    s.input("linked", false);
    s.reset();
    press(&mut s, 0., SWORDS);
    s.play_to(2100.);
    assert!(s.input("linked", true));
    s.play_to(2139.);
    s.input("linked", false);
    s.play_to(3200.);
    assert_eq!(
        s.report().costs.iter().map(|c| c.1).collect::<Vec<_>>(),
        [2665, 6]
    );
    assert_eq!(writes(&s, COMBO), 2);
    check_groups(&s, [1, 0, 0, 0]);
}
