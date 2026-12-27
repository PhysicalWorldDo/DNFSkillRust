//! Single grounded 96 in 7142, level 28 at 148.5%. The bag stays at x=713.
//! VP1 has only two valid front-facing windows. Behind and empty attempts
//! left the input unconsumed, without a skill check or a recorded action.
//! They establish neither a range predicate nor a fallback cast.
use dnf_core::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};

const ABYSS: SkillKey = SkillKey::new(0, 2, 96);
const SWORD: u32 = 25792;
const SEARCH: u32 = 109129019;
const EXPLOSION: u32 = 30582;
const LOCK_HP: i64 = 4_675_375_616;
const BOOM: &str = "/slashofhell_boom_dodge.ani";
const BOTTOM: &str = "/slashofhellvpbottom_00.ani";

fn single(media: &Arc<Media>, vp: u32, dir: i32, empty: bool) -> Session {
    let mut sc = Scenario::new(ABYSS, vp).unwrap();
    sc.options["x"] = 613.into();
    sc.options["y"] = 255.into();
    sc.options["z"] = 0.into();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":LOCK_HP}])
    };
    Session::new(media.clone(), sc).unwrap()
}

// Enclose the observed first and repeat times with one simulation update.
fn near(ms: f64, first: f64, last: f64) {
    assert!(
        (first - 19.5..=last + 19.5).contains(&ms),
        "{ms} ms outside {first}..{last} ± one tick"
    );
}

fn settled(s: &Session, vp: u32, locked: bool) {
    let r = s.report();
    assert_eq!(r.begin, [(0., 96)]);
    assert_eq!(r.end.len(), 1);
    assert_eq!(r.end[0].2, "complete");
    assert_eq!(r.effects.len(), r.releases.len());
    assert!(r.missing.is_empty() && r.refused.is_empty());
    assert!(s.world().active().is_none());
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());

    let mut cast = None;
    let mut live = BTreeMap::new();
    let mut writes = vec![];
    for e in s.events().iter().filter(|e| e.skill == ABYSS) {
        match &e.kind {
            EventKind::Begin { level, variant, .. } => {
                assert_eq!((*level, *variant), (28, vp));
                assert!(cast.replace(e.cast).is_none());
            }
            EventKind::Register { object, .. } => {
                assert_eq!(Some(e.cast), cast);
                assert_ne!(e.entity, 0);
                assert!(live.insert(e.entity, *object).is_none());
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
                assert_eq!(Some(e.cast), cast);
                let source = if e.entity == 0 { 0 } else { live[&e.entity] };
                assert_eq!(target, "1");
                assert_eq!(before - after, *net);
                if locked {
                    assert_eq!((*before, *after), (LOCK_HP, LOCK_HP));
                } else {
                    assert!(*net > 0);
                }
                writes.push((source, key.as_str(), damage_input.unwrap().attack));
            }
            EventKind::Remove { object } => {
                assert_eq!(Some(e.cast), cast);
                assert_eq!(live.remove(&e.entity), Some(*object));
            }
            _ => {}
        }
    }
    assert!(live.is_empty());
    // One sword entity supplies both sword writes. The VP1 search object
    // supplies cut even though the body also read that coefficient.
    let primary = if vp == 1 { SEARCH } else { SWORD };
    assert_eq!(
        r.objects.iter().map(|v| v.1).collect::<Vec<_>>(),
        [primary, EXPLOSION]
    );
    assert_eq!(
        r.removals.iter().map(|v| v.1).collect::<Vec<_>>(),
        [primary, EXPLOSION]
    );
    if vp == 1 {
        assert_eq!(
            writes,
            [(SEARCH, "cut", 385920), (EXPLOSION, "boom", 146541)]
        );
    } else {
        assert_eq!(
            writes,
            [
                (0, "cut", 43844),
                (SWORD, "sword", 170937),
                (SWORD, "sword", 170937),
                (EXPLOSION, "boom", 146541)
            ]
        );
    }
    assert_eq!(
        (r.contacts.len(), r.hits.len()),
        (writes.len(), writes.len())
    );
    let last = r.hits.last().unwrap().0;
    assert!(r.end[0].0 < r.removals[0].0 && r.removals[0].0 < r.objects[1].0);
    assert!(r.objects[1].0 <= last && last <= r.removals[1].0);
    near(r.removals[1].0 - r.objects[1].0, 10., 15.);
}

fn check_front(media: &Arc<Media>, vp: u32, times: &[(f64, f64)]) {
    let mut s = single(media, vp, 1, false);
    s.play_to(390.);
    assert_eq!(s.world().objects().len(), 1);
    let primary = &s.world().objects()[0].track;
    let (object, x) = if vp == 1 {
        (SEARCH, 713.)
    } else {
        (SWORD, 998.)
    };
    assert_eq!(primary.object, Some(object));
    assert_eq!(
        (primary.pose.x, primary.pose.y, primary.pose.z),
        (x, 255., 0.)
    );
    assert_eq!(primary.request().key, ABYSS);
    assert_eq!(primary.request().variant, vp);
    s.play_to(624.);
    assert!(s.world().active().is_none());
    let early = s.report();
    assert_eq!(early.begin, [(0., 96)]);
    assert_eq!(early.motions.len(), 1);
    assert_eq!(early.end.len(), 1);
    assert!(early.motions[0].1.ends_with("/slashofhell.ani"));
    assert!((early.motions[0].2 - 1.485).abs() < 0.001);
    assert_eq!(early.hits.len(), times.len() - 1);
    if vp == 1 {
        near(early.end[0].0, 543.679, 547.282);
        near(early.objects[0].0, 309.689, 311.567);
    } else {
        near(early.end[0].0, 564.364, 565.924);
        near(early.objects[0].0, 329.086, 332.646);
    }
    s.play_to(2106.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.report().hits, early.hits);
    s.play_to(7000.);
    settled(&s, vp, true);
    let r = s.report();
    for (hit, &(low, high)) in r.hits.iter().zip(times) {
        near(hit.0, low, high);
    }
    if vp == 1 {
        near(r.removals[0].0, 919.108, 922.649);
    } else {
        near(r.removals[0].0, 1382.658, 1386.010);
    }
}

#[test]
fn normal_front_cut_two_sword_writes_and_delayed_explosion() {
    let media = crate::media();
    check_front(
        &media,
        0,
        &[
            (260.739, 264.294),
            (469.736, 473.845),
            (536.248, 539.805),
            (2271.526, 2274.255),
        ],
    );
}

#[test]
fn vp1_front_search_owns_the_cut_then_explosion_owns_the_second_write() {
    let media = crate::media();
    check_front(&media, 1, &[(315.938, 321.098), (2326.272, 2332.204)]);
}

#[test]
fn vp2_single_cast_keeps_the_post_idle_explosion_without_a_follow_up_input() {
    let media = crate::media();
    check_front(
        &media,
        2,
        &[
            (263.308, 266.690),
            (474.871, 475.340),
            (537.607, 537.837),
            (2273.551, 2278.526),
        ],
    );
}

#[test]
fn normal_and_vp2_sword_contacts_do_not_renew_the_first_binding() {
    let media = crate::media();
    for vp in [0, 2] {
        let mut s = single(&media, vp, 1, false);
        s.play_to(292.5);
        let cut = s.report().hits[0].0;
        let expiry = cut + 2000.;
        for ms in [292.5, 624., 2203.5] {
            s.play_to(ms);
            assert_eq!(
                s.world().targets()[0].statuses.get("overpower"),
                Some(&expiry)
            );
        }
        s.play_to(2340.);
        assert!(!s.world().targets()[0].statuses.contains_key("overpower"));
    }
}

#[test]
fn facing_away_and_empty_still_create_one_sword_without_a_bound_explosion() {
    let media = crate::media();
    for vp in [0, 2] {
        for (dir, empty, x) in [(-1, false, 228.), (1, true, 998.)] {
            let mut s = single(&media, vp, dir, empty);
            if !empty {
                assert_eq!(s.world().targets()[0].pose.x, 713.);
            }
            s.play_to(390.);
            let blade = &s.world().objects()[0].track;
            assert_eq!(blade.object, Some(SWORD));
            assert_eq!((blade.pose.x, blade.pose.y, blade.pose.dir), (x, 255., dir));
            s.play_to(7000.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 96)]);
            near(r.end[0].0, 544.324, 546.997);
            assert_eq!(r.objects.len(), 1);
            assert_eq!(r.removals.len(), 1);
            assert_eq!(r.removals[0].1, SWORD);
            near(r.removals[0].0, 1361.273, 1372.782);
            // The native scenery contacts to the left never wrote to the bag.
            assert!(r.contacts.is_empty() && r.hits.is_empty());
            assert!(!r.states.iter().any(|v| v.1 == "overpower"));
            assert!(
                !r.effects
                    .iter()
                    .any(|v| v.1.ends_with(BOOM) || v.1.ends_with(BOTTOM))
            );
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert!(s.world().active().is_none());
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn each_casting_layer_has_two_distinct_draws_and_two_matching_releases() {
    let media = crate::media();
    for (vp, dir, empty) in [
        (0, 1, false),
        (0, -1, false),
        (0, 1, true),
        (1, 1, false),
        (2, 1, false),
        (2, -1, false),
        (2, 1, true),
    ] {
        let mut s = single(&media, vp, dir, empty);
        s.play_to(390.);
        let mut layers = BTreeMap::new();
        for (path, y) in [
            ("/slashofhell_casting_2.ani", 257.),
            ("/slashofhell_casting_3.ani", 258.),
        ] {
            let mut count = 0;
            for fx in s.world().effects() {
                let t = &fx.track;
                if !t.motion.clock.path.ends_with(path) {
                    continue;
                }
                count += 1;
                assert_eq!(t.request().key, ABYSS);
                assert_eq!((t.pose.x, t.pose.y, t.pose.dir), (613., y, dir));
                assert!((t.rate - 1.485).abs() < 0.001);
                assert!(layers.insert(t.origin.entity, path).is_none());
            }
            assert_eq!(count, 2, "{vp}/{dir}/{empty} {path}");
        }
        s.play_to(780.);
        for e in s.events() {
            if let EventKind::FxRelease { path } = &e.kind
                && path.contains("/slashofhell_casting_")
            {
                assert!(path.ends_with(layers.remove(&e.entity).unwrap()));
                near(e.time, 680., 700.);
            }
        }
        assert!(layers.is_empty());
    }
}

#[test]
fn explosion_opens_at_the_original_target_after_the_primary_effect_has_left() {
    let media = crate::media();
    for vp in 0..=2 {
        let mut s = single(&media, vp, 1, false);
        s.play_to(390.);
        if vp == 1 {
            let floor = s
                .world()
                .effects()
                .iter()
                .map(|fx| &fx.track)
                .find(|t| t.motion.clock.path.ends_with(BOTTOM))
                .unwrap();
            assert_eq!((floor.pose.x, floor.pose.y), (713., 255.));
            near(floor.start, 309.986, 312.332);
        }
        s.play_to(2418.);
        let r = s.report();
        let floors: Vec<_> = r
            .releases
            .iter()
            .filter(|fx| fx.1.ends_with(BOTTOM))
            .collect();
        if vp == 1 {
            assert_eq!(floors.len(), 1);
            near(floors[0].0, 1513.214, 1514.897);
        } else {
            assert!(floors.is_empty());
        }
        assert_eq!(
            r.effects.iter().filter(|fx| fx.1.ends_with(BOOM)).count(),
            1
        );
        let explosion = s
            .world()
            .effects()
            .iter()
            .map(|fx| &fx.track)
            .find(|t| t.motion.clock.path.ends_with(BOOM))
            .unwrap();
        let pose = explosion.pose;
        assert_eq!((pose.x, pose.y, pose.z, pose.dir), (713., 256., 111., 1));
        assert_eq!(explosion.rate, 1.);
        // Column 2 (2000 ms) was read during the first resolution in every
        // successful front cast, before both links and the target HP request.
        near(explosion.start - r.hits[0].0, 1998., 2006.);
        let id = explosion.origin.entity;
        let start = explosion.start;
        s.play_to(3100.);
        let release = s
            .events()
            .iter()
            .find(|e| {
                e.entity == id
                    && matches!(&e.kind, EventKind::FxRelease { path } if path.ends_with(BOOM))
            })
            .unwrap();
        near(release.time - start, 562., 569.);
        assert!(s.world().effects().is_empty());
    }
}

// Rust practice controls below. The lock captures have no net HP loss,
// cooldown re-press, reset, or death of the original bag.
#[test]
fn catalog_bag_uses_the_same_sources_and_pays_real_damage() {
    let media = crate::media();
    for vp in 0..=2 {
        let mut s = Session::new(media.clone(), Scenario::new(ABYSS, vp).unwrap()).unwrap();
        assert_eq!(s.world().targets()[0].mode, "bag");
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        s.replay();
        settled(&s, vp, false);
    }
}

#[test]
fn cooldown_retry_keeps_one_pending_explosion_and_reset_discards_it() {
    let media = crate::media();
    for vp in 0..=2 {
        let mut s = single(&media, vp, 1, false);
        s.play_to(1560.);
        let before = s.report();
        assert_eq!(before.costs.len(), 1);
        assert!(!s.press_skill(ABYSS, vp));
        s.play_to(7000.);
        let result = s.report();
        assert_eq!(result.refused, [(1560., "cooldown".into())]);
        assert_eq!(result.costs, before.costs);
        assert_eq!(result.begin, before.begin);
        assert_eq!(result.hits.len(), before.hits.len() + 1);
        assert_eq!(
            result.objects.iter().filter(|o| o.1 == EXPLOSION).count(),
            1
        );
        s.reset();
        s.play_to(1560.);
        s.reset();
        assert!(s.world().ready_at(96).is_none());
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        s.play_to(7000.);
        settled(&s, vp, true);
    }
}

#[test]
fn a_dead_bag_cannot_take_a_second_write() {
    let media = crate::media();
    for vp in 0..=2 {
        let mut sc = Scenario::new(ABYSS, vp).unwrap();
        sc.options["targets"][0]["hp"] = 1.into();
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(r.hits.len(), 1);
        assert_eq!(r.hits[0].3, 1);
        assert_eq!(s.world().targets()[0].hp, 0);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}
