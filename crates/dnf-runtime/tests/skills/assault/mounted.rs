use super::*;
use dnf_sim::world::EventKind;

fn pilot(walker: u32, dir: i32, bag: bool) -> Session {
    let mut s = session(378, walker, dir, bag);
    tap(&mut s, "A");
    s.advance(2450.);
    tap(&mut s, "A");
    s.advance(1770.);
    assert!(s.world().has("walkerRide"));
    s
}

fn fire(s: &mut Session, id: u32, vp: u32) -> f64 {
    let start = s.world().now();
    assert!(
        s.press_skill(SkillKey::new(2, 5, id), vp),
        "{id}/{vp} {:?}",
        s.report().refused
    );
    s.input("A", false);
    start
}

#[test]
fn a378_vp1_fires_from_idle_and_keeps_each_payload_on_its_own_clock() {
    let cases: &[(u32, u32, &[u32], &[f64])] = &[
        (362, 0, &[109080071], &[19.]),
        (367, 0, &[490018042], &[12., 175., 323.]),
        (368, 0, &[109079653, 109079654], &[737., 804., 875.]),
        (
            370,
            1,
            &[490019024, 490019025],
            &[10., 257., 371., 493., 616.],
        ),
    ];
    for &(id, vp, objects, contacts) in cases {
        let mut s = pilot(1, 1, true);
        let start = fire(&mut s, id, vp);
        assert!(s.world().active().is_none());
        s.advance(2100.);
        let r = s.report();
        assert!(
            r.objects
                .iter()
                .filter(|e| e.0 >= start)
                .map(|e| e.1)
                .eq(objects.iter().copied()),
            "{id} {:?}",
            r.objects
        );
        check_times(
            s.events().iter().filter_map(|e| {
                (e.skill.id == id && matches!(e.kind, EventKind::Accept { .. }))
                    .then_some(e.time - start)
            }),
            contacts,
        );
        assert!(s.world().has("walkerRide") && s.world().cooldown(id) > 0.);
        assert!(s.world().objects().iter().all(|o| o.track.skill() != id));
        assert!(r.missing.is_empty(), "{id} {:?}", r.missing);
    }
}

#[test]
fn a378_radar_dummy_only_fires_at_acquired_targets_and_vp2_owns_the_paired_hits() {
    for (vp, dir, bag, primary, linked) in [
        (2, 1, true, 10, 10),
        (2, 1, false, 0, 0),
        (0, -1, true, 0, 0),
        (1, -1, true, 15, 0),
    ] {
        let mut s = pilot(1, dir, bag);
        let start = fire(&mut s, 372, vp);
        s.advance(1750.);
        let r = s.report();
        let mut objects = r.objects.iter().filter(|e| e.0 >= start);
        assert_eq!(objects.next().unwrap().1, 109082999);
        assert!(objects.map(|e| e.1).eq(vec![30582; primary + linked]));
        for (id, expected) in [(372, primary), (360, linked)] {
            let hits: Vec<_> = s
                .events()
                .iter()
                .filter(|e| e.skill.id == id && matches!(e.kind, EventKind::Accept { .. }))
                .map(|e| e.time - start)
                .collect();
            assert_eq!(hits.len(), expected, "{vp} {id} {hits:?}");
            if expected == 10 {
                near(hits[0], if id == 372 { 341. } else { 349. });
                near(hits[9], if id == 372 { 835. } else { 843. });
            }
        }
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        assert!(
            s.world()
                .objects()
                .iter()
                .all(|o| !matches!(o.track.skill(), 360 | 372))
        );
    }
}

#[test]
fn a378_normal_mount_uses_rider_clips_and_only_allows_the_single_blast_scorch() {
    for (id, vp, clip) in [
        (362, 0, "askillbody_body"),
        (367, 0, "atriplegunshotbody_body"),
        (368, 0, "aneodymiumfuseebody_body"),
        (370, 1, "askillbody_body"),
        (371, 2, "askillbody_body"),
        (372, 2, "adirectfeedback_scanbody"),
    ] {
        let mut s = pilot(0, 1, true);
        let start = fire(&mut s, id, vp);
        let t = s.world().active().unwrap();
        assert!(t.stage.motion.ends_with(&format!("atsowalker{clip}.ani")));
        s.advance(2100.);
        let r = s.report();
        assert!(s.world().active().is_none() && s.world().has("walkerRide"));
        assert!(r.missing.is_empty(), "{id} {:?}", r.missing);
        let objects: Vec<_> = r
            .objects
            .iter()
            .filter(|e| e.0 >= start)
            .map(|e| e.1)
            .collect();
        assert!(!objects.is_empty(), "{id}");
        if id == 371 {
            assert_eq!(objects, [490018022]);
            near(s.world().cooldown(371), 11900.);
            assert_eq!(s.world().actor().pose.z, 0.);
        }
    }
    let mut s = pilot(0, 1, true);
    for (id, vp) in [(364, 0), (371, 0), (371, 1)] {
        assert!(!s.press_skill(SkillKey::new(2, 5, id), vp));
        assert_eq!(s.world().cooldown(id), 0.);
        assert!(s.world().has("walkerRide"));
    }
}

#[test]
fn a378_airborne_triple_does_not_cancel_the_jump_or_hit_a_missing_bag() {
    let mut s = pilot(0, 1, false);
    tap(&mut s, "jump");
    s.advance(250.);
    let z = s.world().actor().pose.z;
    assert!(z > 0.);
    fire(&mut s, 367, 0);
    s.advance(28.);
    assert_eq!(s.world().active().unwrap().stage.name, "walkerJump");
    assert!(
        s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(490018042))
    );
    s.advance(2100.);
    assert_eq!(s.world().actor().pose.z, 0.);
    assert!(s.report().contacts.is_empty() && s.report().missing.is_empty());
}
