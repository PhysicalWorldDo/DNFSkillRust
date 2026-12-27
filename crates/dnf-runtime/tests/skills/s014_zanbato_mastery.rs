//! The 7142 Draw Sword captures use a lightsabre (weapon 5). The heavy
//! weapon, mastery toggle and held inputs below are Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const MASTERY: SkillKey = SkillKey::new(0, 1, 14);
const DRAW: SkillKey = SkillKey::new(0, 1, 9);

#[test]
fn zanbato_demo_toggle_keeps_the_weapon_and_only_pays_for_draw_sword() {
    let media = crate::media();
    for toggle in [0, 1] {
        let mut scene = Scenario::new(MASTERY, toggle).unwrap();
        scene.options["mp"] = 1162.into();
        scene.options["cubes"] = 2.into();
        let mut session = Session::new(media.clone(), scene).unwrap();
        assert_eq!(session.world().actor().weapon, "heavy");
        assert_eq!(
            session.world().actor().passives[&14],
            if toggle == 0 { 22 } else { 0 }
        );
        assert!(!session.press_skill(MASTERY, toggle));
        session.play_to(2000.);
        let report = session.report();
        assert!(report.refused.is_empty() && report.missing.is_empty());
        assert_eq!(report.begin, [(0., 9)]);
        let (request, _, end) = session.world().last_cast().unwrap();
        assert_eq!((request.key, request.level, request.variant), (DRAW, 41, 1));
        assert!(request.linked && end == Some("complete"));
        assert_eq!(report.costs, [(0., 581, 1, Some(15000.))]);
        assert_eq!(session.world().ready_at(9), Some(15000.));
        assert_eq!(session.world().ready_at(14), None);
        assert_eq!(
            (session.world().actor().mp, session.world().actor().cubes),
            (581, 1)
        );
        assert!(!session.input("A", true));
        session.input("A", false);
        assert_eq!(session.report().refused[0].1, "cooldown");
        assert_eq!(session.report().costs, report.costs);

        // VP1 grants haste on contact, later than the start of its cooldown.
        // Compare the two casts at the same speed after both have expired.
        session.advance(14000.);
        assert!(!session.world().has("weaponSwitch"));
        assert!(session.input("A", true));
        session.advance(900.);
        session.input("A", false);
        session.advance(1800.);
        let repeated = session.report();
        let slashes: Vec<_> = repeated
            .objects
            .iter()
            .filter_map(|&(t, id)| (id == 109133604).then_some(t))
            .collect();
        assert_eq!(repeated.begin.len(), 2);
        assert_eq!(slashes.len(), 2);
        let extra = slashes[1] - repeated.begin[1].0 - slashes[0];
        if toggle == 0 {
            assert!((520.0..520.0 + session.world().base_step()).contains(&extra));
        } else {
            assert_eq!(extra, 0.);
        }
        assert_eq!(
            (session.world().actor().mp, session.world().actor().cubes),
            (0, 0)
        );

        session.reset();
        assert!(session.events().is_empty() && !session.world().held("A"));
        assert_eq!(session.world().ready_at(9), None);
        session.play_to(2000.);
        assert_eq!(session.report().contacts, report.contacts);
        assert_eq!(session.report().costs, report.costs);
    }
}

#[test]
fn zanbato_demo_rejects_insufficient_resources_before_charging() {
    let media = crate::media();
    for toggle in [0, 1] {
        for (mp, cubes, reason) in [(580, 1, "mp"), (581, 0, "cubes")] {
            let mut scene = Scenario::new(MASTERY, toggle).unwrap();
            scene.options["mp"] = mp.into();
            scene.options["cubes"] = cubes.into();
            let mut session = Session::new(media.clone(), scene).unwrap();
            assert!(!session.input("A", true));
            session.advance(900.);
            session.input("A", false);
            let report = session.report();
            assert_eq!(report.refused, [(0., reason.into())]);
            assert!(
                report.begin.is_empty() && report.costs.is_empty() && report.objects.is_empty()
            );
            let w = session.world();
            assert_eq!((w.actor().mp, w.actor().cubes), (mp, cubes));
            assert!(w.ready_at(9).is_none() && w.ready_at(14).is_none());
        }
    }
}

#[test]
fn zanbato_rank_three_enables_hold_and_release_except_for_instant_draw() {
    let media = crate::media();
    for vp in 0..=2 {
        for rank in [2, 3] {
            let mut scene = Scenario::new(DRAW, vp).unwrap();
            scene.options["weapon"] = "heavy".into();
            scene.options["passives"] = json!({"14":rank});
            scene.options["targets"] = json!([]);
            let mut session = Session::new(media.clone(), scene).unwrap();
            let charge = rank == 3 && vp != 2;
            let [tap, early, held] = [39., 234., 900.].map(|release| {
                session.reset();
                assert_eq!(session.world().actor().passives[&14], rank);
                assert!(session.press_skill(DRAW, vp));
                session.advance(release);
                session.input("A", false);
                session.advance(1800.);
                let r = session.report();
                assert!(r.refused.is_empty() && r.missing.is_empty());
                assert!(r.hits.is_empty() && r.contacts.is_empty() && r.buffs.is_empty());
                assert_eq!(r.objects.len(), 1);
                assert_eq!(r.objects[0].1, 109133604);
                assert!(session.world().active().is_none() && session.world().objects().is_empty());
                r.objects[0].0
            });
            if charge {
                assert!(tap < early && early < held);
                assert!((520.0..520.0 + session.world().base_step()).contains(&(held - tap)));
            } else {
                assert_eq!((early, held), (tap, tap));
            }
        }
    }
}

#[test]
fn zanbato_rank_does_not_change_lightsabre_draw_in_any_vp() {
    let media = crate::media();
    for vp in 0..=2 {
        let run = |rank| {
            let mut scene = Scenario::new(DRAW, vp).unwrap();
            scene.options["weapon"] = "light".into();
            scene.options["passives"] = json!({"14":rank});
            scene.options["targets"] = json!([{"x":713,"y":255,"mode":"lock"}]);
            let mut session = Session::new(media.clone(), scene).unwrap();
            assert_eq!(session.world().actor().passives[&14], rank);
            assert!(session.press_skill(DRAW, vp));
            session.advance(900.);
            session.input("A", false);
            session.advance(3100.);
            let r = session.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert_eq!(r.begin, [(0., 9)]);
            assert!(!r.contacts.is_empty() && !r.hits.is_empty());
            assert!(session.events().iter().all(|e| {
                e.skill != MASTERY
                    || !matches!(e.kind, EventKind::Cost { .. } | EventKind::Write { .. })
            }));
            // A locked bag reports zero net HP change for every strike.
            // Compare the inputs to settlement as well as the hit records.
            let attacks: Vec<_> = session
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Write {
                        damage_input: Some(d),
                        ..
                    } => Some((e.skill, d.attack)),
                    _ => None,
                })
                .collect();
            assert!(attacks.iter().any(|&(owner, _)| owner == DRAW));
            (r, attacks)
        };
        let (off, off_attacks) = run(0);
        let (on, on_attacks) = run(22);
        assert_eq!(on_attacks, off_attacks);
        assert_eq!(on.motions, off.motions);
        assert_eq!(on.objects, off.objects);
        assert_eq!(on.contacts, off.contacts);
        assert_eq!(on.hits, off.hits);
        assert_eq!(on.states, off.states);
        assert_eq!(on.costs, off.costs);
        assert_eq!(on.end, off.end);
    }
}
