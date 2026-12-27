//! The 7142 DOWN/C samples entered ordinary jump action 6. A ring owned
//! by 49 did not imply a Cutter cast. The 169 -> 49 cases below exercise
//! the Rust training rules separately from those native input traces.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const CUTTER: SkillKey = SkillKey::new(0, 1, 49);
const STEP: SkillKey = SkillKey::new(0, 1, 169);
const MANUAL: u32 = 1;

fn scene(variant: u32) -> Scenario {
    let mut scene = Scenario::new(CUTTER, variant).unwrap();
    scene.options["targets"] = json!([{"id":"bag","x":713,"y":255,"mode":"lock"}]);
    scene
}

#[test]
fn ordinary_jump_with_cutter_selected_never_pays_for_a_backstep_slash() {
    let media = crate::media();
    // Times from the first DOWN edge. Replay the actions the client
    // actually entered, without resolving a backstep via linked/A.
    for (jump, release, down_up, attack) in [
        (82.016, 131.699, 183.205, Some((203.866, 250.006))),
        (81.337, 130.596, 180.286, Some((204.833, 245.836))),
        (0.003, 53.036, 101.174, Some((121.211, 166.894))),
        (0.004, 53.758, 100.217, Some((123.227, 168.528))),
        (80.145, 133.125, 180.633, None),
        (81.518, 130.867, 181.694, None),
    ] {
        let mut scene = scene(MANUAL);
        scene.inputs = vec![
            Input::new(0., "down", true),
            Input::new(jump, "jump", true),
            Input::new(release, "jump", false),
            Input::new(down_up, "down", false),
        ];
        if let Some((press, up)) = attack {
            scene
                .inputs
                .extend([Input::new(press, "X", true), Input::new(up, "X", false)]);
        }
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(380.);
        assert_eq!(s.world().actor().pose.x, 613.);
        assert!(s.world().actor().pose.z > 0.);
        if attack.is_some() {
            assert_eq!(s.world().objects().len(), 1);
            let ring = &s.world().objects()[0].track;
            assert_eq!(ring.request().key, CUTTER);
            assert_eq!((ring.pose.x, ring.pose.y, ring.pose.z), (713., 255., 0.));
            assert!(ring.strike().is_none());
        }
        s.play_to(1600.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(r.costs.is_empty() && s.world().cooldown(49) == 0.);
        let casts: Vec<_> = r.begin.iter().map(|&(_, id)| id).collect();
        if attack.is_some() {
            assert_eq!(casts, [0, 17]);
            assert_eq!(r.contacts.len(), 1);
            assert_eq!(
                r.hits,
                [(r.contacts[0].0, "bag".into(), "jump_attack".into(), 0)]
            );
            assert_eq!(r.objects, [(r.contacts[0].0, 20059)]);
        } else {
            assert_eq!(casts, [0]);
            assert!(r.objects.is_empty() && r.contacts.is_empty() && r.hits.is_empty());
        }
        assert_eq!(r.removals.len(), r.objects.len());
        assert!(s.world().objects().is_empty() && s.world().active().is_none());
    }
}

fn start_step(s: &mut Session) {
    assert!(s.press_skill(STEP, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(39.);
    assert_eq!(s.world().active().unwrap().skill(), 169);
    assert!(s.world().actor().pose.z > 0.);
}

#[test]
fn linked_backstep_and_two_manual_shortcuts_produce_the_same_sword_gust() {
    let media = crate::media();
    let mut linked = Session::new(media.clone(), scene(MANUAL)).unwrap();
    linked.play_to(1200.);
    let mut manual = Session::new(media, scene(MANUAL)).unwrap();
    start_step(&mut manual);
    assert!(manual.press_skill(CUTTER, MANUAL));
    manual.advance(39.);
    manual.input("A", false);
    manual.advance(1200. - 117.);

    let a = linked.report();
    let b = manual.report();
    assert!(a.missing.is_empty() && b.missing.is_empty());
    assert!(a.refused.is_empty() && b.refused.is_empty());
    assert_eq!(a.begin, [(0., 169), (78., 49)]);
    assert_eq!(a.begin, b.begin);
    assert_eq!(a.costs, b.costs);
    assert_eq!(a.motions, b.motions);
    assert_eq!(a.actor, b.actor);
    assert_eq!(a.objects, b.objects);
    assert_eq!(a.removals, b.removals);
    assert_eq!(a.hits, b.hits);
    assert!(matches!(a.objects.as_slice(), [(_, 25533)]));
    let gust = manual
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Register { object: 25533, .. }))
        .unwrap();
    assert_eq!(gust.skill, CUTTER);
    let gust_hits = manual.events().iter().filter(|e| {
        e.entity == gust.entity
            && e.cast == gust.cast
            && matches!(&e.kind, EventKind::Write { key, target, .. }
                if key == "attack2" && target == "bag")
    });
    assert_eq!(gust_hits.count(), 1);
}

#[test]
fn manual_slash_rejects_a_normal_jump_and_an_expired_backstep() {
    let media = crate::media();
    let mut s = Session::new(media, scene(MANUAL)).unwrap();
    assert!(s.input("jump", true));
    s.advance(39.);
    s.input("jump", false);
    s.advance(117.);
    assert!(s.world().actor().pose.z > 0.);
    assert!(!s.press_skill(CUTTER, MANUAL));
    assert_eq!(s.world().active().unwrap().skill(), 0);
    assert!(s.report().costs.is_empty());
    s.advance(1200.);
    start_step(&mut s);
    s.advance(500.);
    assert!(s.world().active().is_none());
    assert!(!s.press_skill(CUTTER, MANUAL));
    assert_eq!(s.world().cooldown(49), 0.);
    let r = s.report();
    assert_eq!(r.costs.len(), 1);
    assert!(r.objects.is_empty() && r.hits.is_empty() && r.missing.is_empty());
    assert!(r.begin.iter().all(|&(_, id)| id != 49));
}

#[test]
fn insufficient_mp_or_cooldown_leaves_the_backstep_in_progress() {
    let media = crate::media();
    for mp in [3, 4, 10] {
        let mut scene = scene(MANUAL);
        scene.options["mp"] = mp.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        start_step(&mut s);
        assert_eq!(s.world().actor().mp, mp - 1);
        assert_eq!(s.press_skill(CUTTER, MANUAL), mp >= 4);
        if mp == 3 {
            assert_eq!(s.report().refused.last().unwrap().1, "mp");
            assert_eq!(s.world().active().unwrap().skill(), 169);
            assert_eq!(s.world().actor().mp, 2);
            assert_eq!(s.world().cooldown(49), 0.);
            s.advance(600.);
            assert!(s.report().objects.is_empty());
        } else {
            assert_eq!(s.world().actor().mp, mp - 4);
            assert_eq!(s.world().active().unwrap().skill(), 49);
            s.input("A", false);
            s.advance(800.);
            assert!(s.world().cooldown(49) > 0.);
            if mp == 10 {
                start_step(&mut s);
                assert!(!s.press_skill(CUTTER, MANUAL));
                assert_eq!(s.report().refused.last().unwrap().1, "cooldown");
                assert_eq!(s.world().active().unwrap().skill(), 169);
                assert_eq!(s.world().actor().mp, 5);
                s.advance(1600.);
                start_step(&mut s);
                assert!(s.press_skill(CUTTER, MANUAL));
                assert_eq!(s.world().actor().mp, 1);
            }
        }
        s.reset();
        assert_eq!(s.world().cooldown(49), 0.);
        assert_eq!(s.world().actor().mp, mp);
        assert!(s.world().objects().is_empty() && s.world().active().is_none());
    }
}

#[test]
fn sword_gust_and_blunt_landing_have_independent_gates_in_training() {
    let media = crate::media();
    for (weapon, rank, gust, expected) in [
        ("short", 22, 0, &[][..]),
        ("short", 22, 14, &[25533]),
        ("light", 22, 14, &[25533]),
        ("blunt", 2, 14, &[25533]),
        ("blunt", 3, 0, &[20059]),
        ("blunt", 3, 14, &[25533, 20059]),
    ] {
        for variant in [0, MANUAL] {
            let mut scene = scene(variant);
            scene.options["weapon"] = weapon.into();
            scene.options["passives"] = json!({"15":rank,"239":gust});
            scene.options["targets"] = json!([]);
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.play_to(1200.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            let casts: Vec<_> = r.begin.iter().map(|&(_, id)| id).collect();
            assert_eq!(
                casts,
                if variant == MANUAL {
                    &[169, 49][..]
                } else {
                    &[49]
                }
            );
            assert_eq!(r.costs.len(), casts.len());
            assert!(s.world().actor().pose.x < 613.);
            assert_eq!(s.world().actor().pose.z, 0.);
            assert!(r.contacts.is_empty() && r.hits.is_empty());
            let objects: Vec<_> = r.objects.iter().map(|&(_, id)| id).collect();
            assert_eq!(objects, expected, "{weapon} {rank} {gust} {variant}");
            let end = r.end.last().unwrap().0;
            for e in s.events() {
                if let EventKind::Register { object, .. } = e.kind {
                    assert_eq!(e.skill, CUTTER);
                    match object {
                        25533 => assert!(e.time < end),
                        20059 => assert_eq!(e.time, end),
                        _ => panic!("unexpected Cutter object {object}"),
                    }
                }
            }
            assert_eq!(r.removals.len(), expected.len());
            assert!(s.world().objects().is_empty() && s.world().active().is_none());
        }
    }
}
