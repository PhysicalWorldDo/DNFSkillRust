//! The 7142 ground requests were removed unconsumed. The airborne Z
//! receipts had binding=0 and only showed a jump. Successful shortcut
//! casts and the assisted jump below exercise Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const FORK: SkillKey = SkillKey::new(0, 1, 16);

fn manual() -> Scenario {
    let mut scene = Scenario::new(FORK, 0).unwrap();
    scene.inputs.clear();
    scene.options["targets"] = json!([{"id":"bag","x":713,"y":255,"dir":1,"mode":"lock"}]);
    scene
}

fn jump(s: &mut Session, ms: f64) {
    assert!(s.input("jump", true));
    s.advance(50.);
    s.input("jump", false);
    s.advance(ms - 50.);
}

#[test]
fn ground_before_takeoff_and_after_landing_never_start_the_drill() {
    let media = crate::media();
    let mut s = Session::new(media, manual()).unwrap();
    let start = s.world().actor().pose;
    assert!(!s.press_skill(FORK, 0));
    s.advance(1200.);
    assert_eq!(s.world().actor().pose, start);
    assert!(s.report().begin.is_empty());

    // An early shortcut must leave the ordinary jump in progress.
    jump(&mut s, 60.);
    assert!(!s.press_skill(FORK, 0));
    assert_eq!(s.world().active().unwrap().skill(), 0);
    s.advance(200.);
    assert!(s.world().actor().pose.z > 0.);
    s.advance(900.);
    assert!(s.world().active().is_none());
    assert!(!s.press_skill(FORK, 0));
    let r = s.report();
    assert_eq!(r.refused.len(), 3);
    assert!(r.refused.iter().all(|(_, reason)| reason == "midairOnly"));
    assert_eq!(s.world().actor().pose, start);
    assert_eq!(s.world().actor().mp, 10000);
    assert!(s.world().ready_at(16).is_none());
    assert!(r.costs.is_empty() && r.contacts.is_empty() && r.hits.is_empty());
    assert!(r.objects.is_empty() && r.effects.is_empty() && r.missing.is_empty());

    // Both 270 ms takes completed an ordinary jump. A rejected shortcut
    // must not restart the flight clock or postpone the landing.
    let landing = s
        .events()
        .iter()
        .find(|e| e.entity == 0 && matches!(e.kind, EventKind::Frame { frame: 15 }))
        .unwrap();
    let jump_start = r.begin[0].0;
    let landed = landing.time - jump_start;
    let finished = r.end[0].0 - jump_start;
    for (touch, idle) in [(1006.160, 1056.280), (1016.109, 1069.725)] {
        assert!((landed - touch).abs() <= 19.5);
        assert!((finished - idle).abs() <= 19.5);
    }
}

#[test]
fn a_short_press_separates_the_body_stab_from_the_landing_wave() {
    let media = crate::media();
    // Keep the bag on the right when turning left. Only the wave reaches it.
    for (ms, dir, empty, stab, wave) in [
        (155., 1, false, true, false),
        (270., 1, false, true, true),
        (270., -1, false, false, true),
        (270., 1, true, false, true),
    ] {
        let mut scene = manual();
        scene.options["dir"] = dir.into();
        if empty {
            scene.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        jump(&mut s, ms);
        let z = s.world().actor().pose.z;
        assert!(z > 0. && (z >= 50.) == wave);
        assert!(s.press_skill(FORK, 0));
        let body = s.world().active().unwrap();
        assert_eq!(body.stage.motion, "433");
        assert_eq!(body.pose.z, z);
        let cast = body.origin.cast;
        s.advance(45.);
        s.input("A", false);
        s.advance(1300.);

        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.costs.len(), 1);
        assert_eq!(r.objects.len(), usize::from(wave));
        assert_eq!(r.removals.len(), r.objects.len());
        let land = r
            .motions
            .iter()
            .find(|m| m.1.ends_with("/sit.ani"))
            .unwrap()
            .0;
        let mut expected = vec![];
        if stab {
            expected.push((0, "attack1"));
        }
        if wave {
            assert_eq!(r.objects[0], (land, 20016));
            let ring = s
                .events()
                .iter()
                .find(|e| matches!(e.kind, EventKind::Register { object: 20016, .. }))
                .unwrap();
            assert_eq!((ring.skill, ring.cast), (FORK, cast));
            assert_ne!(ring.entity, 0);
            if !empty {
                expected.push((ring.entity, "attack2"));
            }
        }
        let mut writes = vec![];
        for e in s.events() {
            if let EventKind::Write {
                target,
                key,
                net,
                damage_input,
                ..
            } = &e.kind
            {
                assert_eq!((e.skill, e.cast), (FORK, cast));
                assert_eq!((target.as_str(), *net), ("bag", 0));
                assert!(damage_input.is_some());
                assert_eq!(e.time < land, e.entity == 0);
                writes.push((e.entity, key.as_str()));
            }
        }
        assert_eq!(writes, expected);
        assert_eq!(r.contacts.len(), writes.len());
        assert_eq!(s.world().actor().pose.z, 0.);
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
        assert!(s.world().effects().is_empty());
        assert!(s.input("jump", true));
    }
}

#[test]
fn light_sabre_wave_is_independent_of_bludgeon_mastery() {
    let media = crate::media();
    let run = |rank| {
        let mut scene = manual();
        scene.options["passives"] = json!({"15":rank});
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().weapon, "light");
        assert_eq!(s.world().actor().passives[&15], rank);
        jump(&mut s, 270.);
        assert!(s.press_skill(FORK, 0));
        s.input("A", false);
        s.advance(400.);
        let wave = &s.world().objects()[0].track;
        assert_eq!(wave.object, Some(20016));
        let scale = wave.scale;
        let attack = s
            .events()
            .iter()
            .find_map(|e| match &e.kind {
                EventKind::Write {
                    damage_input: Some(input),
                    ..
                } if e.entity == wave.origin.entity => Some(input.attack),
                _ => None,
            })
            .unwrap();
        (scale, attack)
    };
    assert_eq!(run(0), run(22));
}

#[test]
fn assisted_jump_pays_once_and_reset_removes_the_active_wave() {
    let media = crate::media();
    let mut scene = Scenario::new(FORK, 1).unwrap();
    scene.options["mp"] = 96.into();
    let mut poor = Session::new(media.clone(), scene.clone()).unwrap();
    poor.play_to(1200.);
    assert_eq!(poor.report().refused, [(0., "mp".into())]);
    assert!(poor.report().motions.is_empty() && poor.world().ready_at(16).is_none());

    scene.options["mp"] = 194.into();
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(195.);
    assert_eq!(s.world().active().unwrap().stage.motion, "jump");
    assert!(s.world().actor().pose.z > 0.);
    s.play_to(650.);
    assert_eq!(s.world().objects()[0].track.object, Some(20016));
    s.reset();
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.world().ready_at(16).is_none());
    assert_eq!(s.world().actor().mp, 194);
    s.play_to(1300.);
    let r = s.report();
    assert_eq!(r.begin, [(0., 16)]);
    assert_eq!(r.costs, [(0., 97, 0, Some(3600.))]);
    assert_eq!(r.objects.len(), 1);
    assert_eq!(r.removals.len(), 1);
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert!(!s.press_skill(FORK, 1));
    assert_eq!(s.report().refused[0].1, "cooldown");
    s.advance(2400.);
    assert!(s.press_skill(FORK, 1));
    assert_eq!(s.world().actor().mp, 0);
}
