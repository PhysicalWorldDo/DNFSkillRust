use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;

const GUARD: SkillKey = SkillKey::new(0, 1, 1);

fn incoming(s: &Session) -> Vec<(f64, i64)> {
    s.events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Incoming { accepted } => Some((e.time, accepted)),
            _ => None,
        })
        .collect()
}

#[test]
fn unopposed_guard_keeps_its_facing_and_never_schedules_a_hit() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = Scenario::new(GUARD, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            serde_json::json!([])
        } else {
            serde_json::json!([{"x":713,"mode":"lock"}])
        };
        let mut s = Session::new(media.clone(), scene).unwrap();
        let start = s.world().actor().pose;
        // Free practice has no Shift input. The manual F3 example supplies one.
        assert!(s.press_skill(GUARD, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(448.5);
        assert_eq!(s.world().active().unwrap().skill(), 1);
        assert_eq!(s.world().actor().pose, start);
        s.advance(19.5);
        assert!(s.world().active().is_none());
        s.advance(3000.);
        let r = s.report();
        assert_eq!(
            r.motions,
            [(0., "character/swordman/animation/guard.ani".into(), 1.)]
        );
        assert_eq!(r.end, [(502.125, 1, "complete".into())]);
        assert_eq!(
            r.voices,
            [
                (0., "SM_GUARD".into()),
                (0., "SWD_GUARD".into()),
                (502.125, "SWD_GUARD_END".into()),
            ]
        );
        assert_eq!(s.world().actor().pose, start);
        assert_eq!((s.world().actor().hp, s.world().actor().mp), (10000, 10000));
        assert!(incoming(&s).is_empty() && r.objects.is_empty() && r.hits.is_empty());
        assert!(r.buffs.is_empty() && r.missing.is_empty() && r.refused.is_empty());
        s.input("right", true);
        s.advance(39.);
        assert!(s.world().actor().pose.x > start.x);
    }
}

#[test]
fn held_guard_only_pays_for_the_first_frontal_block_and_stops_on_release() {
    let media = crate::media();
    let mut s = Session::new(media, Scenario::new(GUARD, 0).unwrap()).unwrap();
    assert!(s.press_skill(GUARD, 0));
    s.advance(117.);
    s.input("down", true);
    s.input("shift", true);
    s.input("shift", false);
    s.input("down", false);
    assert_eq!(s.world().actor().mp, 10000);
    for elapsed in [117., 351.] {
        s.advance(elapsed);
        s.input("shift", true);
        s.input("shift", false);
    }
    assert_eq!(s.world().active().unwrap().skill(), 1);
    assert_eq!(s.world().actor().mp, 9997);
    s.input("A", false);
    s.advance(19.5);
    assert!(s.world().active().is_none());
    s.input("shift", true);
    s.input("shift", false);
    assert_eq!(
        incoming(&s),
        [(117., 500), (234., 300), (585., 300), (604.5, 500)]
    );
    let paid: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Payment { mp } => Some((e.time, e.skill, mp)),
            _ => None,
        })
        .collect();
    assert_eq!(paid, [(234., GUARD, 3)]);
    let r = s.report();
    let blocks: Vec<_> = r
        .voices
        .iter()
        .filter(|v| v.1 == "SWD_GUARDED")
        .map(|v| v.0)
        .collect();
    assert_eq!(blocks, [234., 585.]);
    assert_eq!(s.world().actor().hp, 8400);
    assert!(r.objects.is_empty() && r.buffs.is_empty());
    s.advance(1250.);
    assert!(s.press_skill(GUARD, 0));
    s.reset();
    assert!(!s.world().held("A") && s.world().active().is_none());
    assert_eq!(s.world().cooldown(1), 0.);
    assert_eq!((s.world().actor().hp, s.world().actor().mp), (10000, 10000));
}

#[test]
fn both_guard_demos_block_one_hit_without_activating_auto_guard() {
    let media = crate::media();
    for (variant, hit) in [(0, 117.), (1, 97.5)] {
        let mut s = Session::new(media.clone(), Scenario::new(GUARD, variant).unwrap()).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(r.begin, [(0., 1)]);
        assert_eq!(incoming(&s), [(hit, 300)]);
        assert_eq!((s.world().actor().hp, s.world().actor().mp), (9700, 9997));
        assert!(r.buffs.is_empty() && r.objects.is_empty() && r.hits.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn reflection_requires_a_frontal_block_and_the_matching_weapon_mastery() {
    let media = crate::media();
    for (weapon, skill, group) in [("short", "12", "guard_s"), ("heavy", "14", "guard_h")] {
        for (level, behind) in [(4, false), (5, true), (5, false)] {
            let mut scene = Scenario::new(GUARD, 0).unwrap();
            scene.options["weapon"] = weapon.into();
            scene.options["passives"][skill] = level.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(s.press_skill(GUARD, 0));
            s.advance(117.);
            s.input("down", behind);
            s.input("shift", true);
            s.input("shift", false);
            s.input("down", false);
            s.input("A", false);
            s.advance(1000.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            if level == 5 && !behind {
                assert_eq!(r.objects, [(117., 20039)]);
                assert_eq!(r.hits.len(), 1);
                assert_eq!(r.hits[0].2, group);
            } else {
                assert!(r.objects.is_empty() && r.hits.is_empty());
            }
        }
    }
}
