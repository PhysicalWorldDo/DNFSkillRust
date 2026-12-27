//! The 7142 Moonlight Slash samples show Crown Lv7 and one automatic moon
//! per cast. Full Moon's rank was not exposed. Switching ranks, holding
//! the shortcut and entering extra presses are Rust practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Report, Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::{REGISTRY, linked};
use serde_json::json;

const MOON: SkillKey = SkillKey::new(0, 2, 77);
const FULL: SkillKey = SkillKey::new(0, 2, 80);
const EXPLOSION: u32 = 109_054_640;
const NORMAL: [&str; 3] = ["attack1", "attack2", "attack3"];
const CROWN: [&str; 3] = ["awakeattack1", "awakeattack2", "awakeattack3"];

fn scene(variant: u32, crown: u32) -> Scenario {
    let mut sc = Scenario::new(FULL, variant).unwrap();
    sc.options["passives"] = json!({"341": crown});
    // The bag stays to the right of the initial actor even when facing left.
    sc.options["targets"] =
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

fn tap(s: &mut Session, variant: u32) {
    assert!(s.press_skill(MOON, variant));
    s.advance(39.);
    assert!(s.input("A", false));
}

fn completed(s: &Session, expected: &[&str]) -> Report {
    let r = s.report();
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    assert_eq!(r.begin, [(0., MOON.id)]);
    assert_eq!(r.end.len(), 1);
    assert_eq!((r.end[0].1, r.end[0].2.as_str()), (MOON.id, "complete"));
    assert_eq!(r.costs, [(0., 138, 0, Some(4000.))]);
    assert_eq!(s.world().ready_at(FULL.id), None);
    assert_eq!(r.contacts.len(), expected.len());
    assert_eq!(
        r.hits.iter().map(|h| h.2.as_str()).collect::<Vec<_>>(),
        expected
    );
    assert!(r.hits.iter().all(|h| h.1 == "1" && h.3 == 0));
    assert!(s.world().active().is_none() && s.world().objects().is_empty());
    r
}

#[test]
fn only_full_moon_unlocks_a_third_key_and_crown_replaces_the_group() {
    let media = crate::media();
    for (full, crown, expected) in [
        (0, 0, &NORMAL[..2]),
        (0, 7, &NORMAL[..2]),
        (1, 0, &NORMAL[..]),
        (1, 7, &CROWN[..]),
    ] {
        let mut sc = Scenario::new(MOON, 0).unwrap();
        sc.options["passives"] = json!({"80": full, "341": crown});
        let s = Session::new(media.clone(), sc).unwrap();
        let w = s.world();
        let slash = linked(w, MOON.id, Some(0)).unwrap();
        // Probe eligibility before any attack or repeat input.
        let available: Vec<_> = NORMAL
            .into_iter()
            .chain(CROWN)
            .filter(|key| REGISTRY.damage_input(w, slash, key, 0.).is_some())
            .collect();
        assert_eq!(available, expected, "full {full}, crown {crown}");
    }
}

#[test]
fn passive_demo_uses_moonlight_and_the_switch_survives_reset() {
    let media = crate::media();
    for (variant, level, crown, rank, expected) in [
        (0, 1, 0, 1, &NORMAL[..]),
        (0, 1, 7, 1, &CROWN[..]),
        (1, 1, 0, 0, &NORMAL[..2]),
        (1, 1, 7, 0, &NORMAL[..2]),
        (0, 0, 0, 0, &NORMAL[..2]),
        (0, 0, 7, 0, &NORMAL[..2]),
    ] {
        let mut sc = scene(variant, crown);
        sc.options["level"] = json!(level);
        let mut s = Session::new(media.clone(), sc).unwrap();
        let before = s.events().len();
        assert!(!s.press_skill(FULL, variant));
        assert_eq!(s.events().len(), before);
        s.replay();
        let demo = completed(&s, expected);
        assert!(demo.refused.is_empty());
        assert!(s.world().last_cast().unwrap().0.linked);

        s.reset();
        let levels = &s.world().actor().passives;
        assert_eq!((levels[&80], levels[&341]), (rank, crown));
        tap(&mut s, 1); // Guided Moonlight, independent of the passive demo.
        s.advance(2500.);
        let guided = completed(&s, expected);
        assert!(guided.refused.is_empty());
        assert!(!s.world().last_cast().unwrap().0.linked);
        assert_eq!(guided.objects, demo.objects);
        if rank == 0 || crown == 0 {
            assert!(guided.objects.is_empty() && guided.removals.is_empty());
        }
    }
}

#[test]
fn manual_normal_slashes_require_repeats_or_hold_and_stop_at_the_learned_limit() {
    let media = crate::media();
    for (variant, level, crown, limit) in [
        (0, 1, 0, 3),
        (1, 1, 0, 2),
        (1, 1, 7, 2),
        (0, 0, 0, 2),
        (0, 0, 7, 2),
    ] {
        let mut sc = scene(variant, crown);
        sc.options["level"] = json!(level);
        let mut s = Session::new(media.clone(), sc.clone()).unwrap();
        for presses in 1..=3_usize {
            s.reset();
            tap(&mut s, 0);
            if presses >= 2 {
                s.advance(156.);
                assert_eq!(s.world().active().unwrap().index, 0);
                tap(&mut s, 0);
            }
            if presses == 3 {
                s.advance(390.);
                assert_eq!(s.world().active().unwrap().index, 1);
                // Even a consumed repeat cannot grant an unlearned swing.
                tap(&mut s, 0);
            }
            s.advance(2500.);
            let r = completed(&s, &NORMAL[..presses.min(limit)]);
            assert!(r.refused.is_empty() && r.objects.is_empty());
            assert_eq!(r.motions.len(), presses.min(limit));
        }
        for empty in [false, true] {
            if empty {
                sc.options["targets"] = json!([]);
            }
            let mut held = Session::new(media.clone(), sc.clone()).unwrap();
            assert!(held.press_skill(MOON, 0));
            held.advance(1755.);
            held.input("A", false);
            held.advance(1000.);
            let r = completed(&held, if empty { &[] } else { &NORMAL[..limit] });
            assert!(r.refused.is_empty() && r.objects.is_empty());
            assert_eq!(r.motions.len(), limit);
            assert!(
                held.events()
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::Write { .. }))
                    .all(|e| e.entity == 0)
            );
        }
    }
}

#[test]
fn the_full_moon_switch_controls_the_automatic_explosion_even_without_contact() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut sc = scene(0, 7);
        sc.options["dir"] = json!(dir);
        if empty {
            sc.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), sc.clone()).unwrap();
        s.play_to(780.);
        let [object] = s.world().objects() else {
            panic!("expected one automatic moon after the actor returned to idle")
        };
        let origin = object.track.origin;
        assert_eq!(object.track.object, Some(EXPLOSION));
        assert_eq!(object.track.request().key, MOON);
        assert_ne!(origin.entity, 0);
        assert!(s.world().active().is_none());
        s.play_to(2500.);
        let r = completed(&s, if empty { &[] } else { &CROWN });
        assert!(r.refused.is_empty());
        assert_eq!(r.motions.len(), 2);
        assert_eq!((r.objects.len(), r.removals.len()), (1, 1));
        assert_eq!((r.objects[0].1, r.removals[0].1), (EXPLOSION, EXPLOSION));
        assert!(r.objects[0].0 < r.end[0].0 && r.end[0].0 < r.removals[0].0);

        let events = s.events();
        let begin = events
            .iter()
            .find(|e| matches!(e.kind, EventKind::Begin { .. }))
            .unwrap();
        assert_eq!(origin.cast, begin.cast);
        assert!(events.iter().any(|e| e.cast == begin.cast
            && e.entity == origin.entity
            && matches!(e.kind, EventKind::Remove { object: EXPLOSION })));
        if !empty {
            assert!(r.end[0].0 < r.hits[2].0 && r.hits[2].0 < r.removals[0].0);
            // The locked bag retains its HP. Compare the attack inputs before resolution.
            let writes: Vec<_> = events
                .iter()
                .filter_map(|e| {
                    if let EventKind::Write { damage_input, .. } = &e.kind {
                        assert_eq!((e.skill, e.cast), (MOON, begin.cast));
                        return Some((e.entity, damage_input.as_ref().unwrap().attack));
                    }
                    None
                })
                .collect();
            assert_eq!(writes, [(0, 34241), (0, 38687), (origin.entity, 54351)]);
        }

        // The disabled demo still attempts both normal swings on a miss.
        sc.options["variant"] = 1.into();
        let mut off = Session::new(media.clone(), sc).unwrap();
        off.replay();
        let r = completed(&off, if empty || dir < 0 { &[] } else { &NORMAL[..2] });
        assert!(r.refused.is_empty());
        assert_eq!(r.motions.len(), 2);
        assert!(r.objects.is_empty() && r.removals.is_empty());
    }
}

#[test]
fn extra_presses_cannot_stack_a_manual_finish_on_the_crowned_cast() {
    let media = crate::media();
    let mut s = Session::new(media, scene(0, 7)).unwrap();
    tap(&mut s, 0);
    s.advance(156.);
    assert!(!s.press_skill(MOON, 0));
    s.advance(585.);
    assert!(s.world().active().is_none() && s.world().objects().len() == 1);
    assert!(!s.press_skill(MOON, 0));
    s.advance(1800.);
    let r = completed(&s, &CROWN);
    assert_eq!(
        r.refused
            .iter()
            .map(|row| row.1.as_str())
            .collect::<Vec<_>>(),
        ["busy", "cooldown"]
    );
    assert_eq!((r.objects.len(), r.removals.len()), (1, 1));
}

#[test]
fn reset_drops_the_pending_moon_and_a_failed_cast_cannot_create_one() {
    let media = crate::media();
    let mut sc = scene(0, 7);
    let mut s = Session::new(media.clone(), sc.clone()).unwrap();
    tap(&mut s, 0);
    s.advance(741.);
    assert_eq!(s.report().hits.len(), 2);
    assert_eq!(s.world().objects().len(), 1);
    s.reset();
    assert_eq!(s.world().actor().mp, 10000);
    assert_eq!(s.world().ready_at(MOON.id), None);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    s.advance(2000.);
    let reset = s.report();
    assert!(reset.hits.is_empty() && reset.contacts.is_empty() && reset.removals.is_empty());
    assert!(s.press_skill(MOON, 0));

    sc.options["mp"] = 137.into();
    let mut short = Session::new(media, sc).unwrap();
    short.replay();
    let r = short.report();
    assert_eq!(r.refused, [(0., "mp".to_owned())]);
    assert!(r.begin.is_empty() && r.costs.is_empty() && r.objects.is_empty());
    assert!(r.contacts.is_empty() && r.hits.is_empty());
    assert_eq!(short.world().ready_at(MOON.id), None);
}
