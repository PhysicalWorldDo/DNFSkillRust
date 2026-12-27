//! 7142 lightsabre, action 172. Native captures cover single casts and
//! recasting after idle. Mid-action inputs and MP limits use practice rules.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::{Value, json};

const SLASH: SkillKey = SkillKey::new(0, 1, 67);

fn scene(variant: u32, targets: Value) -> Scenario {
    let mut s = Scenario::new(SLASH, variant).unwrap();
    s.options["weapon"] = "light".into();
    s.options["targets"] = targets;
    s.options["mp"] = 6.into();
    s
}

fn start(s: Scenario) -> Session {
    Session::new(crate::media(), s).unwrap()
}

fn right() -> Scenario {
    scene(0, json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]))
}

#[test]
fn dual_sword_keeps_the_slash_origin_when_its_victim_moves() {
    let mut sc = right();
    sc.inputs.push(Input {
        time: 97.5,
        key: "target".into(),
        down: true,
        params: json!({"id":"1","x":950,"y":255}),
    });
    let mut s = start(sc);
    // Both registration_result and subsequent passive_after records use
    // (613, 255), even though the collision target is at (713, 255).
    for (time, victim_x) in [(78., 713.), (136.5, 950.)] {
        s.play_to(time);
        let w = s.world();
        assert_eq!(w.targets()[0].pose.x, victim_x);
        assert_eq!(w.objects().len(), 1);
        let obj = &w.objects()[0];
        assert_eq!(obj.track.object, Some(20029));
        let p = obj.track.pose;
        assert_eq!((p.x, p.y, p.z, p.dir), (613., 255., 0., 1));
        assert_eq!(obj.track.strike().unwrap().direct, Some(0));
    }
    s.play_to(600.);
    assert_eq!(
        s.report().contacts,
        [(73.125, "1".into()), (136.5, "1".into())]
    );
    assert_eq!(s.report().hits.len(), 2);
}

#[test]
fn the_follow_up_pauses_its_own_track_without_refreezing_the_actor() {
    let mut s = start(right());
    s.play_to(78.);
    assert!(s.world().active().unwrap().freeze > 0.);
    assert_eq!(s.world().objects()[0].track.freeze, 0.);
    s.play_to(136.5);
    let w = s.world();
    let obj = &w.objects()[0].track;
    assert_eq!(obj.freeze, 60.);
    assert_eq!(w.active().unwrap().freeze, 0.);
    let writes: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                target,
                key,
                damage_input,
                net,
                ..
            } => {
                assert_eq!((e.skill, e.cast), (SLASH, obj.origin.cast));
                assert_eq!((target.as_str(), key.as_str(), *net), ("1", "attack1", 0));
                Some((e.entity, damage_input.unwrap().attack))
            }
            _ => None,
        })
        .collect();
    // Group 4 selects attack1 once. Both resolutions carry skill 67 and
    // raw_6 = 1034. The locked dummy's HP readback is unchanged.
    assert_eq!(writes, [(0, 1034), (obj.origin.entity, 1034)]);
    s.play_to(600.);
    let r = s.report();
    assert_eq!(r.end, [(394.875, 67, "complete".into())]);
    assert_eq!(r.objects, [(73.125, 20029)]);
    assert_eq!(r.hits.len(), 2);
    assert!(s.world().effects().is_empty() && s.world().active().is_none());
}

#[test]
fn turning_away_keeps_the_bag_on_the_right_and_contacts_it_one_frame_later() {
    for (dir, frame, contact) in [(1, 2, 73.125), (-1, 3, 112.125)] {
        let mut sc = right();
        sc.options["dir"] = dir.into();
        let mut s = start(sc);
        s.play_to(117.);
        let w = s.world();
        assert_eq!(w.targets()[0].pose.x, 713.);
        assert_eq!(w.active().unwrap().frame, frame);
        let p = w.objects()[0].track.pose;
        assert_eq!((p.x, p.y, p.dir), (613., 255., dir));
        s.play_to(600.);
        let r = s.report();
        assert_eq!(r.objects, [(contact, 20029)]);
        assert_eq!(
            r.contacts,
            [(contact, "1".into()), (contact + 63.375, "1".into())]
        );
        assert_eq!(r.end, [(394.875, 67, "complete".into())]);
    }
}

#[test]
fn manual_taps_hold_and_demo_keep_each_blades_victims_separate() {
    for (variant, downs, duration, count) in [
        (0, &[0.][..], 39., 1),
        (0, &[0., 120.], 39., 2),
        (0, &[0., 120., 520.], 39., 3),
        (0, &[0.], 900., 3),
        (1, &[0.], 39., 3),
    ] {
        let mut sc = scene(
            variant,
            json!([{"x":690,"mode":"lock"},{"x":713,"mode":"lock"}]),
        );
        sc.inputs = downs
            .iter()
            .flat_map(|&t| {
                [
                    Input::new(t, "A", true),
                    Input::new(t + duration, "A", false),
                ]
            })
            .collect();
        let mut s = start(sc);
        s.play_to(1800.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.costs, [(0., 6, 0, Some(0.))]);
        assert_eq!(r.motions.len(), count);
        assert_eq!(&r.objects[..2], &[(73.125, 20029); 2]);
        assert_eq!(r.contacts.len(), 4 * count);
        assert_eq!(r.hits.len(), r.contacts.len());
        for (i, blade) in r.hits.chunks_exact(4).enumerate() {
            let key = format!("attack{}", i + 1);
            let time = r.motions[i].0 + 73.125;
            for (hit, target) in blade.iter().zip(["1", "2", "1", "2"]) {
                assert_eq!(hit.1, target);
                assert_eq!(hit.2, key);
            }
            assert_eq!([blade[0].0, blade[1].0], [time; 2]);
            assert_eq!([blade[2].0, blade[3].0], [time + 63.375; 2]);
        }
        assert_eq!(r.effects.len(), 6 * count);
        assert_eq!(r.effects.len(), r.releases.len());
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
    }
}

#[test]
fn no_contact_skips_dual_sword_and_hit_stop_but_keeps_the_blade_layers() {
    for targets in [json!([]), json!([{"x":950,"mode":"lock"}])] {
        let mut s = start(scene(0, targets));
        s.play_to(600.);
        let r = s.report();
        assert_eq!(r.end, [(331.5, 67, "complete".into())]);
        assert!(r.contacts.is_empty() && r.objects.is_empty() && r.hits.is_empty());
        assert!(r.states.is_empty() && r.missing.is_empty());
        assert_eq!(r.effects.len(), 6);
        for (index, (time, path)) in r.effects.iter().enumerate() {
            assert_eq!(*time, 0.);
            assert!(path.ends_with(&format!("light1-{}.ani", index + 1)));
            let end = if matches!(index, 2 | 5) {
                180.375
            } else {
                331.5
            };
            assert!(r.releases.contains(&(end, path.clone())));
        }
        assert!(s.world().effects().is_empty());
    }
}

#[test]
fn free_recast_has_two_writes_per_press_and_reset_clears_the_pending_hit() {
    let mut sc = right();
    sc.options["mp"] = 12.into();
    sc.options["targets"][0]["hp"] = 4_675_375_616_i64.into();
    let mut s = start(sc);
    // On the second press 7142 reports the original 20029 via
    // resident_contact. Count its HP request even without a new registration.
    let mut previous_cast = 0;
    for start_ms in [0., 585.] {
        assert!(s.press_skill(SLASH, 0));
        let cast = s.world().active().unwrap().origin.cast;
        assert_ne!(cast, previous_cast);
        previous_cast = cast;
        s.advance(39.);
        s.input("A", false);
        s.advance(546.);
        assert!(s.world().effects().is_empty() && s.world().active().is_none());
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    target,
                    key,
                    before,
                    after,
                    net,
                    damage_input,
                    ..
                } if e.time >= start_ms => {
                    assert_eq!((e.skill, e.cast), (SLASH, cast));
                    assert_eq!((target.as_str(), key.as_str()), ("1", "attack1"));
                    assert_eq!(*before, s.world().targets()[0].start_hp);
                    assert_eq!(before, after);
                    assert_eq!(*net, 0);
                    assert_eq!(damage_input.unwrap().attack, 1034);
                    Some((e.time - start_ms, e.entity == 0))
                }
                _ => None,
            })
            .collect();
        assert_eq!(writes, [(73.125, true), (136.5, false)]);
    }
    assert!(!s.press_skill(SLASH, 0));
    s.advance(2000.);
    let r = s.report();
    assert_eq!(r.refused, [(1170., "mp".into())]);
    assert_eq!(r.costs, [(0., 6, 0, Some(0.)), (585., 6, 0, Some(0.))]);
    assert_eq!(r.begin, [(0., 67), (585., 67)]);
    assert_eq!(r.contacts.len(), 4);
    assert_eq!(r.hits.len(), 4);
    s.reset();
    assert!(s.press_skill(SLASH, 0));
    s.advance(78.);
    assert_eq!(s.world().objects().len(), 1);
    s.reset();
    s.advance(600.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.report().hits.is_empty());
    assert_eq!(s.world().actor().mp, 12);
}
