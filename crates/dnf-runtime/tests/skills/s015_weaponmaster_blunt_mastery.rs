//! The 7142 light-sabre jump attack can submit 20059 through skill 49
//! without a second settlement. Object ID alone does not identify mastery.
//! Blunt weapon and rank switches below exercise the Rust training rules.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::{
    rule::{Request, Rules},
    world::EventKind,
};
use dnf_skills::registry::REGISTRY;
use serde_json::json;

const MASTERY: SkillKey = SkillKey::new(0, 1, 15);
const CUTTER: SkillKey = SkillKey::new(0, 1, 49);
const STEP: SkillKey = SkillKey::new(0, 1, 169);
const HYPERVIGILANCE: SkillKey = SkillKey::new(0, 1, 239);

// Check the actual writer and coefficient, even though the locked bag loses no HP.
fn check_wave(s: &Session, object: u32, key: &str, source: SkillKey, source_key: &str) {
    let spawn = s
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Register { object: id, .. } if id == object))
        .unwrap();
    assert_eq!(spawn.skill, CUTTER);
    let w = s.world();
    let request = Request {
        key: source,
        level: w.actor().passives[&source.id],
        variant: 0,
        linked: true,
        finish: false,
    };
    let expected = REGISTRY.damage_input(w, request, source_key, 0.).unwrap();
    let mut writes = s
        .events()
        .iter()
        .filter(|e| e.entity == spawn.entity && matches!(e.kind, EventKind::Write { .. }));
    let write = writes.next().unwrap();
    assert!(writes.next().is_none());
    assert_eq!((write.skill, write.cast), (CUTTER, spawn.cast));
    assert!(matches!(&write.kind, EventKind::Write {
        target, key: actual, net: 0, damage_input: Some(input), ..
    } if target == "bag" && actual == key && input.attack == expected.attack));
    assert!(s.events().iter().any(|e| {
        e.entity == spawn.entity
            && e.time > write.time
            && matches!(e.kind, EventKind::Remove { object: id } if id == object)
    }));
}

#[test]
fn disabling_blunt_mastery_keeps_the_weapon_and_the_separate_sword_wave() {
    let media = crate::media();
    for variant in [0, 1] {
        let mut scene = Scenario::new(MASTERY, variant).unwrap();
        scene.options["targets"] = json!([{"id":"bag","x":713,"y":255,"mode":"lock"}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().weapon, "blunt");
        assert_eq!(
            s.world().actor().passives[&15],
            if variant == 0 { 22 } else { 0 }
        );
        assert!(!s.press_skill(MASTERY, variant));
        s.play_to(1200.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.begin, [(0., 49)]);
        assert_eq!(r.costs, [(0., 3, 0, Some(2000.))]);
        assert_eq!(s.world().cooldown(15), 0.);
        assert!(s.world().cooldown(49) > 0.);
        assert_eq!(r.contacts.len(), r.hits.len());
        assert_eq!(r.hits.len(), if variant == 0 { 2 } else { 1 });
        check_wave(&s, 25533, "attack2", HYPERVIGILANCE, "wave_bc");
        if variant == 0 {
            check_wave(&s, 20059, "attack1", MASTERY, "shock_blunt2");
        } else {
            assert!(r.objects.iter().all(|&(_, id)| id != 20059));
        }
        assert!(s.world().objects().is_empty() && s.world().active().is_none());
        s.reset();
        assert!(s.events().is_empty() && s.world().objects().is_empty());
        assert_eq!(s.world().cooldown(49), 0.);
        s.play_to(1200.);
        assert_eq!(s.report().hits, r.hits);
    }
}

#[test]
fn manual_cutter_requires_backstep_and_checks_weapon_and_rank_at_landing() {
    let media = crate::media();
    for (weapon, rank, dir, wave) in [
        ("light", 22, 1, false),
        ("blunt", 2, 1, false),
        ("blunt", 3, 1, true),
        ("blunt", 3, -1, true),
    ] {
        let mut scene = Scenario::new(CUTTER, 1).unwrap();
        scene.options["weapon"] = weapon.into();
        scene.options["dir"] = dir.into();
        scene.options["passives"] = json!({"15":rank,"239":0});
        scene.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        // A standalone 49 request was left unconsumed in both 7142 takes.
        assert!(!s.press_skill(CUTTER, 1));
        assert!(s.report().costs.is_empty() && s.report().begin.is_empty());
        assert_eq!(s.world().cooldown(49), 0.);
        assert!(s.world().objects().is_empty());
        s.reset();
        assert!(s.press_skill(STEP, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(78.);
        assert!(s.world().actor().pose.z > 0.);
        assert!(s.press_skill(CUTTER, 1));
        s.advance(39.);
        s.input("A", false);
        assert!(s.world().objects().is_empty());
        s.advance(300.);
        let pose = s.world().actor().pose;
        assert_eq!(pose.z, 0.);
        assert!((pose.x - 613.) * f64::from(dir) < 0.);
        assert_eq!(s.world().objects().len(), usize::from(wave));
        if wave {
            let track = &s.world().objects()[0].track;
            assert_eq!(track.object, Some(20059));
            assert_eq!(track.pose.x, pose.x + 95. * f64::from(dir));
            assert_eq!((track.pose.y, track.pose.z), (pose.y, 0.));
        }
        s.advance(2000.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(
            r.begin.iter().map(|&(_, id)| id).collect::<Vec<_>>(),
            [169, 49]
        );
        assert_eq!(r.objects.len(), usize::from(wave));
        assert_eq!(r.removals.len(), r.objects.len());
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.states.is_empty());
        assert!(s.world().objects().is_empty() && s.world().active().is_none());
    }
}

#[test]
fn light_sabre_jump_hit_does_not_add_a_blunt_mastery_settlement() {
    let media = crate::media();
    // Replay the observed action 6 -> 7 path at the received button times.
    // Both takes drew 20059 at the bag, but only the actor hit it. Allow the
    // visual without treating it as a second attack or a passive activation.
    for (times, contact) in [
        ([20.335, 70.361, 103.216, 141.569, 187.308], 242.608),
        ([23.669, 70.0, 100.917, 141.132, 185.758], 241.019),
    ] {
        let mut scene = Scenario::new(CUTTER, 1).unwrap();
        scene.options["targets"] = json!([{"id":"bag","x":713,"y":255,"mode":"lock"}]);
        scene.inputs = vec![
            Input::new(0., "down", true),
            Input::new(times[0], "jump", true),
            Input::new(times[1], "jump", false),
            Input::new(times[2], "down", false),
            Input::new(times[3], "X", true),
            Input::new(times[4], "X", false),
        ];
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert_eq!(s.world().actor().weapon, "light");
        s.play_to(1800.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.contacts.len(), 1);
        assert!((r.contacts[0].0 - contact).abs() <= 19.5);
        assert_eq!(
            r.hits,
            [(r.contacts[0].0, "bag".into(), "jump_attack".into(), 0)]
        );
        assert_eq!(s.world().cooldown(15), 0.);
        assert!(s.world().active().is_none() && s.world().objects().is_empty());
    }
}
