//! 7142 Ghost Crown group 3, one consumed request. No manual follow-up was recorded.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::collections::BTreeMap;

const MOON: SkillKey = SkillKey::new(0, 2, 77);
const EXPLOSION: u32 = 109054640;
const HP: i64 = 4_675_375_616;
const BACK: &str = "character/swordman/effect/animation/moonlightslashfull/secondslash_00.ani";
const FRONT: &str = "character/swordman/effect/animation/moonlightslashfull/secondslash_01.ani";

fn scene(dir: i32, empty: bool) -> Scenario {
    let mut scene = Scenario::new(MOON, 0).unwrap();
    scene.options["dir"] = dir.into();
    // The left-facing cast hits the same bag behind the actor.
    scene.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":HP}])
    };
    scene
}

fn check_second_slash(dir: i32, empty: bool) {
    let media = crate::media();
    let mut s = Session::new(media, scene(dir, empty)).unwrap();
    s.play_to(234.);
    assert_eq!(s.world().active().unwrap().stage.motion, "295");
    assert!(s.world().effects().is_empty());

    // Frame 0 has no image. On frame 1 all four instances submit a visible sprite,
    // including the front pair that fades to zero on frame 6.
    s.play_to(if empty { 312. } else { 390. });
    let body = s.world().active().unwrap();
    assert_eq!(body.stage.motion, "296");
    let (cast, start) = (body.origin.cast, body.start);
    let mut ids = BTreeMap::new();
    let mut counts = [0, 0];
    for fx in s.world().effects() {
        let t = &fx.track;
        let (index, y, depth, alpha) = match t.motion.clock.path.as_str() {
            BACK => (0, 254., -1, 255),
            FRONT => (1, 256., 1, 126),
            path => panic!("unexpected second slash layer {path}"),
        };
        counts[index] += 1;
        assert_ne!(t.origin.entity, 0);
        assert!(
            ids.insert(t.origin.entity, t.motion.clock.path.clone())
                .is_none()
        );
        assert_eq!((t.request().key, t.origin.cast), (MOON, cast));
        assert_eq!((t.start, t.rate, t.frame), (start, 1.48, 1));
        assert_eq!(fx.depth, depth);
        assert_eq!(
            (t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
            (613. + 15. * f64::from(dir), y, 0., dir)
        );

        // Native fx_render reports unit axes. draw_sprite reports the final
        // signed scale. The runtime applies the 135% factor exactly once.
        let clip = s.media().scripts.motion(&t.motion.clock.path).unwrap();
        let frame = &clip.frames[t.frame as usize];
        assert!(!t.hidden && t.draw_alpha == 255);
        assert_eq!(frame.images[0].index, 0);
        assert_eq!((frame.alpha * 255.).round() as u8, alpha);
        assert_eq!(frame.scale, [1., 1.]);
        assert_eq!(t.draw_flip, [false, false]);
        let sx = f64::from(t.pose.dir) * t.scale * t.draw_scale[0];
        let sy = t.scale * t.draw_scale[1];
        assert_eq!((sx, sy), (f64::from(dir) * 1.35, 1.35));
    }
    assert_eq!(counts, [2, 2], "visible rear and front draws");

    s.play_to(780.);
    assert!(s.world().active().is_none());
    assert_eq!(s.world().effects().len(), ids.len());
    for fx in s.world().effects() {
        assert_eq!(
            ids.get(&fx.track.origin.entity),
            Some(&fx.track.motion.clock.path)
        );
        assert_eq!(fx.track.frame, 6);
    }
    s.play_to(1404.);
    assert!(s.world().effects().is_empty());
    assert_eq!(s.world().objects().len(), 1);
    let report = s.report();
    assert_eq!((report.effects.len(), report.releases.len()), (4, 4));
    for (id, path) in ids {
        let lifetime: Vec<_> = s
            .events()
            .iter()
            .filter(|e| e.entity == id && e.cast == cast && e.skill == MOON)
            .filter_map(|e| match &e.kind {
                EventKind::FxCreate { path: p } if *p == path => Some((true, e.time)),
                EventKind::FxRelease { path: p } if *p == path => Some((false, e.time)),
                _ => None,
            })
            .collect();
        let [(true, created), (false, released)] = lifetime.as_slice() else {
            panic!("unpaired layer {id} {path} {lifetime:?}");
        };
        assert_eq!(*created, start);
        assert!((980.0..=1000.0).contains(&(released - created)));
    }
}

#[test]
fn crown_draws_both_pairs_facing_the_bag() {
    check_second_slash(1, false);
}

#[test]
fn crown_draws_both_pairs_facing_away_from_the_bag() {
    check_second_slash(-1, false);
}

#[test]
fn crown_draws_both_pairs_without_contact() {
    check_second_slash(1, true);
}

#[test]
fn one_tap_installs_two_actor_attacks_then_one_independent_explosion() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut s = Session::new(media.clone(), scene(dir, empty)).unwrap();
        s.play_to(780.);
        let w = s.world();
        assert!(w.active().is_none());
        assert_eq!(w.targets().len(), usize::from(!empty));
        assert!(w.targets().iter().all(|t| t.pose.x == 713. && t.hp == HP));
        let [object] = w.objects() else {
            panic!("expected one moon explosion")
        };
        let moon = &object.track;
        let id = moon.origin.entity;
        let cast = moon.origin.cast;
        assert_ne!(id, 0);
        assert_eq!(moon.object, Some(EXPLOSION));
        assert_eq!(moon.request().key, MOON);
        assert_eq!((moon.rate, moon.scale), (1.48, 1.35));
        assert_eq!(
            (moon.pose.x, moon.pose.y, moon.pose.z, moon.pose.dir),
            (613. + 15. * f64::from(dir), 254., 0., dir)
        );
        assert_eq!(s.report().hits.len(), if empty { 0 } else { 2 });
        s.play_to(2106.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 77)]);
        assert_eq!(r.costs, [(0., 138, 0, Some(4000.))]);
        assert_eq!(r.motions.len(), 2);
        assert_eq!(r.end.len(), 1);
        assert_eq!(r.end[0].2, "complete");
        assert_eq!(r.actor[0], 613. + 15. * f64::from(dir));
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.removals.len(), 1);
        assert!(r.objects[0].0 < r.end[0].0 && r.end[0].0 < r.removals[0].0);
        assert!(r.missing.is_empty() && r.refused.is_empty() && r.summons.is_empty());
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());

        // Only group 3 has the three awakeattack keys. The nested 174
        // calculation and any summon's chase are separate from these writes.
        let mut installs = Vec::new();
        let mut contacts = Vec::new();
        let mut writes = Vec::new();
        for e in s
            .events()
            .iter()
            .filter(|e| e.skill == MOON && e.cast == cast)
        {
            match &e.kind {
                EventKind::Install { slot, key, .. } => {
                    installs.push((e.entity, key.as_str()));
                    if e.entity == 0 {
                        assert_eq!(slot, if installs.len() == 1 { "184" } else { "185" });
                    }
                }
                EventKind::Accept { target } => {
                    assert_eq!(target, "1");
                    contacts.push(e.entity);
                }
                EventKind::Write {
                    target,
                    key,
                    before,
                    after,
                    net,
                    damage_input,
                    ..
                } => {
                    assert_eq!(target, "1");
                    assert_eq!((*before, *after, *net), (HP, HP, 0));
                    writes.push((e.entity, key.as_str(), damage_input.unwrap().attack));
                }
                EventKind::Register { object, .. } | EventKind::Remove { object } => {
                    assert_eq!((e.entity, *object), (id, EXPLOSION));
                }
                _ => {}
            }
        }
        assert_eq!(
            installs,
            [
                (0, "awakeattack1"),
                (0, "awakeattack2"),
                (id, "awakeattack3")
            ]
        );
        if empty {
            assert!(r.contacts.is_empty() && r.hits.is_empty());
        } else {
            assert_eq!((r.contacts.len(), r.hits.len()), (3, 3));
            assert!(r.hits[1].0 < r.end[0].0 && r.end[0].0 < r.hits[2].0);
            assert_eq!(contacts, [0, 0, id]);
            assert_eq!(
                writes,
                [
                    (0, "awakeattack1", 34241),
                    (0, "awakeattack2", 38687),
                    (id, "awakeattack3", 54351)
                ]
            );
        }
    }
}

#[test]
fn reset_drops_live_moons_and_restores_the_single_cast_budget() {
    let media = crate::media();
    let mut s = Session::new(media, scene(1, false)).unwrap();
    s.play_to(780.);
    assert!(!s.world().effects().is_empty() && !s.world().objects().is_empty());
    assert!(!s.press_skill(MOON, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.report().costs.len(), 1);

    // World::new emits the profession's initial buffs under the selected key.
    // Those events have no cast or entity. A live slash must leave neither.
    let mut fresh = Session::new(s.media().clone(), s.scene().clone()).unwrap();
    s.reset();
    assert_eq!(json!(s.events()), json!(fresh.events()));
    assert!(s.events().iter().all(|e| e.cast == 0 && e.entity == 0));
    assert_eq!(s.report().actor, fresh.report().actor);
    assert_eq!(s.world().time(), 0.);
    assert!(s.world().active().is_none());
    assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    assert_eq!(s.world().cooldown(77), 0.);
    s.play_to(2106.);
    fresh.play_to(2106.);
    assert_eq!(json!(s.report()), json!(fresh.report()));
    assert_eq!(s.report().begin, [(0., 77)]);
    assert_eq!(s.report().hits.len(), 3);
    assert_eq!(s.report().objects.len(), 1);
    assert_eq!(s.report().removals.len(), 1);
    assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
}

#[test]
fn uncrowned_follow_up_and_low_mp_never_create_crown_moons() {
    let media = crate::media();
    // Practice controls only. Keep Full Moon Slash at its preset level.
    let mut ordinary = Scenario::new(MOON, 1).unwrap();
    ordinary.options["passives"] = json!({"341":0});
    let mut s = Session::new(media.clone(), ordinary).unwrap();
    s.play_to(2106.);
    let r = s.report();
    assert!(r.motions.len() >= 2 && r.refused.is_empty() && r.missing.is_empty());
    assert!(
        !r.effects
            .iter()
            .chain(&r.releases)
            .any(|(_, path)| path == BACK || path == FRONT)
    );
    assert!(r.objects.is_empty() && r.hits.iter().all(|h| !h.2.starts_with("awakeattack")));

    let mut poor = scene(1, false);
    poor.options["mp"] = 137.into();
    let mut s = Session::new(media, poor).unwrap();
    assert!(!s.press_skill(MOON, 0));
    let r = s.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.costs.is_empty() && r.effects.is_empty() && r.objects.is_empty());
}
