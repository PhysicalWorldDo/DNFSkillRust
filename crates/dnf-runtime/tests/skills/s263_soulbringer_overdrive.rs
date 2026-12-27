//! 7142, 0:2:263 Lv38. Turn the actor, keep the HP-locked bag at x=713.
//! Milliseconds from input_queued in wrath263-vp{0,1,2}: right A/C, A/B,
//! A/B and left A/B, A/B, A/C respectively. The 39 ms key-up reproduces
//! the v48 comparison input. Native press and release times remain unknown.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::{
    control::{VolumeOrigin, bounds, overlaps},
    world::{EventKind, attack_bounds},
};
use serde_json::json;
use std::collections::BTreeSet;

const WRATH: SkillKey = SkillKey::new(0, 2, 263);
const BOOM: u32 = 25791;
const WIND: u32 = 109049306;
const CUT: u32 = 30582;
const HP: i64 = 4_675_375_616;

fn session(vp: u32, dir: i32) -> Session {
    let mut sc = Scenario::new(WRATH, vp).unwrap();
    sc.options = json!({
        "variant":vp, "level":38, "speed":148.5, "seed":20261220,
        "hp":10000, "mp":10000, "cubes":100,
        "x":613, "y":255, "z":0, "dir":dir,
        "targets":[{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":HP}]
    });
    sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
    // Stop at the earlier end of each pair of footage clocks.
    sc.until = if dir == 1 {
        [2386.7812, 5500.213, 3745.2132]
    } else {
        [2547.2138, 5482.9196, 3745.9987]
    }[vp as usize];
    Session::new(crate::media(), sc).unwrap()
}

fn replay(vp: u32, dir: i32) -> Session {
    let mut s = session(vp, dir);
    s.replay();
    s
}

fn next_step(s: &mut Session) -> bool {
    let next = s.world().time() + s.world().base_step();
    if next > s.scene().until {
        return false;
    }
    s.play_to(next);
    true
}

// Compare every event to both independent observations. Do not shift a series
// to its first hit or let a per-interval allowance accumulate over the cast.
#[track_caller]
fn measured(s: &Session, label: &str, actual: &[f64], native: &[[f64; 2]]) {
    let step = s.world().base_step();
    assert_eq!(actual.len(), native.len(), "{label}: {actual:?}");
    assert!(
        actual
            .iter()
            .zip(native)
            .all(|(&at, pair)| { pair.iter().all(|&ms| (at - ms).abs() <= step) }),
        "{label}: actual {actual:?}, native {native:?}, step {step} ms"
    );
}

// A registration and its own accepts, writes and removal must remain paired
// even while the explosion and wind coexist or a template is reused.
fn check_sources(s: &Session, vp: u32, expected: &[(u32, &str, usize)]) {
    let r = s.report();
    assert!(r.missing.is_empty() && r.refused.is_empty());
    assert_eq!(r.begin.len(), 1);
    assert_eq!(r.end.len(), 1);
    assert_eq!((r.end[0].1, r.end[0].2.as_str()), (263, "complete"));
    let start = s
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Begin { .. }))
        .unwrap();
    assert_eq!(start.skill, WRATH);
    assert!(matches!(start.kind, EventKind::Begin { level: 38, variant, .. } if variant == vp));
    let count = expected.iter().map(|x| x.2).sum::<usize>();
    assert_eq!((r.contacts.len(), r.hits.len()), (count, count));
    assert_eq!(r.objects.len(), expected.len());
    assert_eq!(r.removals.len(), expected.len());
    let mut ids = Vec::new();
    let registrations = s
        .events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Register { .. }));
    for (src, &(id, key, n)) in registrations.zip(expected) {
        assert_eq!((src.skill, src.cast), (WRATH, start.cast));
        assert!(matches!(src.kind, EventKind::Register { object, .. } if object == id));
        assert_ne!(src.entity, start.entity);
        assert!(!ids.contains(&src.entity));
        ids.push(src.entity);
        let mut registered = false;
        let mut pending = false;
        let mut writes = 0;
        let mut removed = false;
        for e in s.events().iter().filter(|e| e.entity == src.entity) {
            assert_eq!((e.skill, e.cast), (WRATH, start.cast));
            match &e.kind {
                EventKind::Register { .. } => registered = true,
                EventKind::Accept { target } => {
                    assert!(registered && !pending && !removed);
                    assert_eq!(target, "1");
                    pending = true;
                }
                EventKind::Write {
                    target,
                    key: group,
                    before,
                    after,
                    net,
                    damage_input,
                    ..
                } => {
                    assert!(pending && damage_input.is_some());
                    assert_eq!((target.as_str(), group.as_str()), ("1", key));
                    assert_eq!((*before, *after, *net), (HP, HP, 0));
                    pending = false;
                    writes += 1;
                }
                EventKind::Remove { object } => {
                    assert!(registered && !pending && !removed);
                    assert_eq!((*object, writes), (id, n));
                    removed = true;
                }
                _ => {}
            }
        }
        assert!(
            removed,
            "unreleased VP{vp} object {id}, entity {}",
            src.entity
        );
    }
    assert!(s.world().active().is_none());
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.world().timer("cutter").is_none());
    assert_eq!(r.targets, [("1".to_owned(), 0)]);
}

#[test]
fn right_casts_keep_their_own_hit_groups_and_leave_no_extra_damage() {
    for vp in 0..=2 {
        let s = replay(vp, 1);
        match vp {
            // The ordinary attack also has a ghost wind marker.
            0 => check_sources(&s, vp, &[(BOOM, "attack", 1)]),
            1 => check_sources(&s, vp, &[(BOOM, "attack", 1), (WIND, "attack_tal", 10)]),
            // Seven damage selections include setup. Only three entities hit.
            _ => check_sources(&s, vp, &[(CUT, "attack", 1); 3]),
        }
    }
}

#[test]
fn ordinary_and_vp1_keep_both_motion_stages_and_the_single_explosion() {
    for vp in [0, 1] {
        let s = replay(vp, 1);
        let r = s.report();
        assert_eq!(r.motions.len(), 2);
        assert!(r.motions[0].1.ends_with("/slashofboom_ready.ani"));
        assert!(r.motions[1].1.ends_with("/slashofboom_attack.ani"));
        assert_eq!(r.objects[0].1, BOOM);
        assert_eq!(r.removals[0].1, BOOM);
        assert_eq!(r.hits[0].2, "attack");
        assert_eq!((r.effects.len(), r.releases.len()), (1, 1));
        assert!(r.effects[0].1.ends_with("/slashofboom_expl_ringdust.ani"));
        assert_eq!(r.effects[0].1, r.releases[0].1);
        let actual = [
            r.motions[0].0,
            r.motions[1].0,
            r.end[0].0,
            r.objects[0].0,
            r.hits[0].0,
            r.removals[0].0,
            r.effects[0].0,
            r.releases[0].0,
        ];
        let native = if vp == 0 {
            [
                [2.715, 1.635],
                [247.603, 249.823],
                [579.946, 583.461],
                [257.014, 256.432],
                [261.759, 258.980],
                [986.552, 983.036],
                [259.600, 257.177],
                [983.336, 978.597],
            ]
        } else {
            [
                [1.786, 2.736],
                [248.082, 250.370],
                [581.086, 582.896],
                [253.953, 260.581],
                [256.502, 263.882],
                [981.177, 986.898],
                [254.729, 261.415],
                [977.987, 983.016],
            ]
        };
        measured(
            &s,
            "ready, swing, idle, boom, write, remove, dust, release",
            &actual,
            &native,
        );
    }
}

#[test]
fn left_swing_misses_the_right_bag_even_when_wind_follows() {
    for vp in [0, 1] {
        let s = replay(vp, -1);
        let r = s.report();
        if vp == 0 {
            check_sources(&s, vp, &[(BOOM, "attack", 0)]);
        }
        assert_eq!(r.motions.len(), 2);
        assert!(r.motions[0].1.ends_with("/slashofboom_ready.ani"));
        assert!(r.motions[1].1.ends_with("/slashofboom_attack.ani"));
        assert_eq!(r.objects[0].1, BOOM);
        assert_eq!(r.removals[0].1, BOOM);
        assert!(r.hits.iter().all(|x| x.2 == "attack_tal"));
        let native = if vp == 0 {
            [
                [1.708, 1.787],
                [250.055, 249.862],
                [580.379, 582.264],
                [255.912, 255.587],
                [982.061, 981.293],
                [257.028, 256.302],
                [978.837, 978.066],
            ]
        } else {
            [
                [1.886, 1.699],
                [246.369, 249.664],
                [580.332, 583.121],
                [252.528, 255.231],
                [981.828, 982.700],
                [253.253, 256.145],
                [977.378, 978.345],
            ]
        };
        measured(
            &s,
            "left swing and explosion",
            &[
                r.motions[0].0,
                r.motions[1].0,
                r.end[0].0,
                r.objects[0].0,
                r.removals[0].0,
                r.effects[0].0,
                r.releases[0].0,
            ],
            &native,
        );
    }
}

#[test]
fn vp1_left_wind_alone_hits_the_right_bag_ten_times() {
    let s = replay(1, -1);
    check_sources(&s, 1, &[(BOOM, "attack", 0), (WIND, "attack_tal", 10)]);
    let at: Vec<_> = s.report().hits.iter().map(|h| h.0).collect();
    measured(
        &s,
        "left wind writes",
        &at,
        &[
            [576.578, 579.374],
            [765.821, 768.915],
            [959.562, 961.035],
            [1152.903, 1153.335],
            [1347.053, 1349.730],
            [1540.760, 1541.563],
            [1731.705, 1732.646],
            [1923.844, 1928.362],
            [2120.090, 2119.039],
            [2309.955, 2312.151],
        ],
    );
}

#[test]
fn vp1_right_wind_lands_all_ten_writes_on_the_native_clock() {
    let s = replay(1, 1);
    let r = s.report();
    let at: Vec<_> = r
        .hits
        .iter()
        .filter(|h| h.2 == "attack_tal")
        .map(|h| h.0)
        .collect();
    measured(
        &s,
        "wind writes",
        &at,
        &[
            [581.002, 578.642],
            [770.261, 771.337],
            [962.954, 962.215],
            [1154.812, 1157.261],
            [1347.801, 1350.233],
            [1540.571, 1540.404],
            [1735.056, 1733.019],
            [1928.243, 1928.438],
            [2119.679, 2121.582],
            [2310.971, 2317.425],
        ],
    );
}

#[test]
fn vp1_explosion_retires_between_the_third_and_fourth_wind_writes() {
    for dir in [1, -1] {
        let s = replay(1, dir);
        let r = s.report();
        let end = r.removals.iter().find(|x| x.1 == BOOM).unwrap().0;
        let wind: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.2 == "attack_tal")
            .map(|h| h.0)
            .collect();
        assert_eq!(wind.len(), 10);
        assert!(
            wind[2] < end && end < wind[3],
            "boom retired at {end}, wind {wind:?}"
        );
    }
}

#[test]
fn vp1_wind_retires_after_its_last_hit_on_its_own_clock() {
    for (dir, native) in [
        (1, [[574.259, 575.255], [2740.338, 2739.118]]),
        (-1, [[572.297, 574.899], [2738.782, 2740.212]]),
    ] {
        let s = replay(1, dir);
        let r = s.report();
        let start = r.objects.iter().find(|x| x.1 == WIND).unwrap().0;
        let end = r.removals.iter().find(|x| x.1 == WIND).unwrap().0;
        measured(&s, "wind lifetime", &[start, end], &native);
        assert!(r.hits.last().unwrap().0 < end);
    }
}

#[test]
fn vp1_wind_uses_the_observed_animation_rate_and_scale_after_registration() {
    // Registration itself still reports 100% and unit scale. Check the
    // first live collision frame, before the next target-list clear.
    for dir in [-1, 1] {
        let mut s = session(1, dir);
        let t = loop {
            assert!(next_step(&mut s), "missing first wind frame");
            if let Some(wind) = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(WIND) && o.track.frame >= 0)
            {
                break &wind.track;
            }
        };
        assert!(
            t.motion
                .clock
                .path
                .ends_with("/slashofboom/ghostwind/ghostwind_1.ani")
        );
        assert_eq!(t.motion.clock.frames.len(), 48);
        assert!((t.rate - 1.2).abs() < 1e-6, "wind rate {}", t.rate);
        assert!((t.scale - 1.3).abs() < 1e-6, "wind scale {}", t.scale);
    }
}

#[test]
fn vp1_wind_contacts_use_mirrored_frame_boxes_and_stop_before_the_empty_tail() {
    // World min/max from rect_test on the same stationary right bag. With
    // unit scale the left edge of the bag (660) is beyond the wind (626).
    for (dir, center, min_x, max_x) in [(-1, 433., 171.7, 683.9), (1, 793., 542.1, 1054.3)] {
        let mut s = session(1, dir);
        let mut seen = [false; 48];
        let mut contacts = 0;
        while next_step(&mut s) {
            let Some(wind) = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(WIND))
            else {
                continue;
            };
            let t = &wind.track;
            if t.frame < 0 {
                continue;
            }
            let p = t.pose;
            assert_eq!((p.x, p.y, p.z, p.dir), (center, 255., 0., dir));
            let strike = t.strike().unwrap();
            assert!(strike.direct.is_none() && strike.box6.is_none() && t.fields.is_none());
            seen[t.frame as usize] = true;
            let boxes = attack_bounds(t);
            if t.frame >= 43 {
                assert!(boxes.is_empty());
                assert_eq!(t.contacts(0), 10);
                continue;
            }
            assert_eq!(boxes.len(), 1);
            let expected = [min_x, 125., -44.2, max_x, 385., 396.5];
            for (a, b) in boxes[0].into_iter().zip(expected) {
                assert!((a - b).abs() < 0.001, "frame {}: {:?}", t.frame, boxes[0]);
            }
            let target = &s.world().targets()[0];
            let bag = target.pose;
            assert_eq!((bag.x, bag.y, bag.z), (713., 255., 0.));
            let hurt = bounds(target.hurt(), VolumeOrigin::new(bag.x, bag.y, bag.z, 1));
            assert!(overlaps(boxes[0], hurt));
            assert!((contacts..=contacts + 1).contains(&t.contacts(0)));
            contacts = t.contacts(0);
        }
        assert!(seen.into_iter().all(|live| live));
        assert_eq!(contacts, 10);
    }
}

#[test]
fn vp2_keeps_the_right_target_when_facing_left_without_a_boom_or_wind() {
    let s = replay(2, -1);
    check_sources(&s, 2, &[(CUT, "attack", 1); 3]);
    assert_eq!(s.world().actor().pose.dir, -1);
    assert_eq!(s.world().targets()[0].pose.x, 713.);
}

#[test]
fn vp2_cuts_start_at_the_actor_but_the_mark_belongs_to_the_right_target() {
    for dir in [1, -1] {
        let mut s = session(2, dir);
        let mut cuts = BTreeSet::new();
        let mut marks = BTreeSet::new();
        while next_step(&mut s) {
            for layer in s.world().effects() {
                let t = &layer.track;
                if t.motion.clock.path.ends_with("/soulcutter_normal.ani") {
                    assert_eq!(t.request().key, WRATH);
                    assert_eq!((t.from.x, t.from.y, t.from.z), (713., 255., 111.));
                    assert_eq!(t.from.dir, 1);
                    marks.insert(t.origin.entity);
                }
            }
            for obj in s.world().objects() {
                let t = &obj.track;
                assert_eq!((t.request().key, t.object), (WRATH, Some(CUT)));
                assert_eq!(t.strike().unwrap().direct, Some(0));
                assert_eq!(
                    (t.from.x, t.from.y, t.from.z, t.from.dir),
                    (613., 255., 0., dir)
                );
                cuts.insert(t.origin.entity);
            }
        }
        assert_eq!((cuts.len(), marks.len()), (3, 1));
    }
}

#[test]
fn vp2_marks_after_recovery_then_registers_three_cuts() {
    for dir in [1, -1] {
        let s = replay(2, dir);
        let r = s.report();
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("/slashofboom_vp_02_slash.ani"));
        assert_eq!(r.effects.len(), 1);
        assert!(r.effects[0].1.ends_with("/soulcutter_normal.ani"));
        assert!(r.end[0].0 < r.effects[0].0 && r.effects[0].0 < r.objects[0].0);
        let native = if dir == 1 {
            [
                [2.220, 1.683],
                [641.808, 645.121],
                [1369.141, 1367.756],
                [1449.577, 1449.960],
                [1528.935, 1529.288],
                [1609.548, 1608.823],
            ]
        } else {
            [
                [1.660, 1.967],
                [647.322, 648.404],
                [1367.608, 1364.373],
                [1447.700, 1448.748],
                [1530.431, 1527.250],
                [1610.657, 1607.477],
            ]
        };
        let mut at = vec![r.motions[0].0, r.end[0].0, r.effects[0].0];
        at.extend(r.objects.iter().map(|x| x.0));
        measured(&s, "slash, idle, mark, cut registrations", &at, &native);
    }
}

#[test]
fn vp2_each_cut_writes_without_an_extra_update_of_delay() {
    for (dir, native) in [
        (
            1,
            [
                [1454.184, 1453.778],
                [1535.143, 1534.727],
                [1612.360, 1614.253],
            ],
        ),
        (
            -1,
            [
                [1452.396, 1454.456],
                [1533.970, 1533.200],
                [1615.030, 1611.226],
            ],
        ),
    ] {
        let s = replay(2, dir);
        let at: Vec<_> = s.report().hits.iter().map(|h| h.0).collect();
        measured(&s, "cut writes", &at, &native);
    }
}

#[test]
fn vp2_each_cut_retires_on_its_own_native_update() {
    for (dir, native) in [
        (
            1,
            [
                [1463.697, 1463.910],
                [1541.430, 1541.957],
                [1622.289, 1621.387],
            ],
        ),
        (
            -1,
            [
                [1459.205, 1460.429],
                [1543.758, 1540.525],
                [1621.377, 1619.316],
            ],
        ),
    ] {
        let s = replay(2, dir);
        let at: Vec<_> = s.report().removals.iter().map(|x| x.0).collect();
        measured(&s, "cut removals", &at, &native);
    }
}

#[test]
fn vp2_cut_lifetimes_do_not_overlap_or_outlive_the_mark() {
    for dir in [1, -1] {
        let s = replay(2, dir);
        let r = s.report();
        assert_eq!((r.objects.len(), r.removals.len()), (3, 3));
        for i in 1..3 {
            assert!(
                r.removals[i - 1].0 < r.objects[i].0,
                "overlapping cuts: {:?}, removals {:?}",
                r.objects,
                r.removals
            );
        }
        assert!(r.removals[2].0 < r.releases[0].0);
    }
}

#[test]
fn vp2_mark_releases_on_the_observed_clock() {
    for (dir, native) in [(1, [1780.126, 1778.089]), (-1, [1779.801, 1778.584])] {
        let s = replay(2, dir);
        let r = s.report();
        assert_eq!(r.releases.len(), 1);
        assert!(r.releases[0].1.ends_with("/soulcutter_normal.ani"));
        measured(&s, "mark release", &[r.releases[0].0], &[native]);
    }
}
