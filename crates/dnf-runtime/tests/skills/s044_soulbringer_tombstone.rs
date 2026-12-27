//! 7142 samples cover one fixed bag (both facings) and an empty room.
//! Extra targets, incoming damage, Kalla switches and retries are practice
//! controls. The native logs do not identify the initial Kalla state.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::{Pose, control::collision_substeps};
use serde_json::json;

const TOMB: SkillKey = SkillKey::new(0, 2, 44);
const KALLA: SkillKey = SkillKey::new(0, 2, 82);
const BODY: &str = "/newtombstonebodyeffect_00.ani";
const FLOOR: &str = "/newtombstoneeffectbottom_00.ani";
const STONE: &str = "/newtombstoneeffect_02.ani";
const SIEG: &str = "/newtombstoneeffectvp_02.ani";

fn scene(v: u32) -> Scenario {
    let mut sc = Scenario::new(TOMB, v).unwrap();
    sc.options["x"] = 613.into();
    sc.options["y"] = 255.into();
    sc.options["intension"] = 2.into();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    sc.options["passives"] = json!({"82":0});
    sc
}

fn times(events: &[(f64, String)], suffix: &str) -> Vec<f64> {
    events
        .iter()
        .filter(|e| e.1.ends_with(suffix))
        .map(|e| e.0)
        .collect()
}

#[test]
fn cast_rain_and_every_attack_window_match_the_selected_form() {
    let media = crate::media();
    for v in 0..3 {
        let (life, hits, suffix) = if v == 2 {
            (400., 18, "_vp02_body.ani")
        } else {
            (1000., 9, "_body.ani")
        };
        for (dir, empty) in [(1, false), (-1, false), (1, true)] {
            let mut sc = scene(v);
            sc.options["dir"] = dir.into();
            if empty {
                sc.options["targets"] = json!([]);
            }
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(300.);
            let w = s.world();
            assert!(!w.has("kalla"));
            assert_eq!(w.actor().pose.dir, dir);
            if !empty {
                assert_eq!(w.targets()[0].pose.x - w.actor().pose.x, 100.);
            }
            let rain = w.active().unwrap();
            let unit = &w.objects()[0].track;
            assert_eq!((rain.limit, unit.limit), (life, life));
            assert_eq!(unit.object, Some(26398));
            let scale = if v == 2 { 5.04 } else { 3.6 };
            assert!((unit.scale - scale).abs() < 1e-8);
            let step = collision_substeps(w.base_step(), Some(rain.stage.contact_interval))[0];
            s.play_to(7000.);
            let r = s.report();
            assert!(r.refused.is_empty() && r.missing.is_empty());
            assert_eq!(r.begin, [(0., 44)]);
            assert_eq!(r.motions.len(), 2);
            for (i, phase) in ["cast", "start"].iter().enumerate() {
                let name = format!("/newtombstonebodya{phase}{suffix}");
                assert!(r.motions[i].1.ends_with(&name));
            }
            let start = r.motions[1].0;
            assert_eq!((start, r.motions[0].2, r.motions[1].2), (165.75, 1.776, 1.));
            assert_eq!(r.objects, [(start, 26398)]);
            assert_eq!(r.end.len(), 1);
            assert_eq!(r.end[0].2, "complete");
            assert!((start + life..start + life + step).contains(&r.end[0].0));
            assert_eq!(r.removals.len(), 1);
            assert_eq!(r.removals[0].1, 26398);
            assert!((r.end[0].0..=r.end[0].0 + s.world().base_step()).contains(&r.removals[0].0));
            assert_eq!(r.hits.len(), if empty { 0 } else { hits });
            assert_eq!(r.contacts.len(), r.hits.len());
            for (i, hit) in r.hits.iter().enumerate() {
                let due = start + i as f64 * life / hits as f64;
                assert!(
                    (due..=due + step).contains(&hit.0),
                    "VP{v} hit {i} at {}",
                    hit.0
                );
                assert_eq!((hit.1.as_str(), hit.2.as_str(), hit.3), ("1", "attack", 0));
                assert_eq!(r.contacts[i], (hit.0, hit.1.clone()));
            }
            assert_eq!(times(&r.effects, BODY).len(), 1);
            let release = times(&r.releases, BODY);
            assert_eq!(release.len(), 1);
            assert_eq!(release[0] < r.end[0].0, v != 2);
            assert!(s.world().active().is_none() && s.world().objects().is_empty());
            assert!(s.world().effects().is_empty());
        }
    }
}

fn drops(s: &Session, suffix: &str) -> Vec<(f64, Pose)> {
    s.world()
        .effects()
        .iter()
        .filter(|fx| fx.track.motion.clock.path.ends_with(suffix))
        .map(|fx| (fx.track.start, fx.track.pose))
        .collect()
}

#[test]
fn body_flash_uses_the_named_hand_offset_in_both_directions() {
    let media = crate::media();
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    for v in 0..3 {
        for dir in [1, -1] {
            let mut sc = scene(v);
            sc.options["dir"] = dir.into();
            sc.options["targets"] = json!([]);
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(300.);
            let rain = s.world().active().unwrap();
            assert_eq!(rain.index, 1);
            // Both AStart clips also have a damage type event on frame 1.
            assert!(rain.marker(1, "damage type").is_some());
            let &[dx, dy, dz] = rain.marker(1, "Create BodyEffect").unwrap() else {
                panic!("VP{v} missing hand offset components");
            };
            // The local ANI offset agrees with all 18 native registrations.
            assert_eq!([dx, dy, dz], [14., 0., 132.]);
            let actor = s.world().actor().pose;
            assert_eq!(actor.dir, dir);
            let flash = drops(&s, BODY);
            assert_eq!(flash.len(), 1);
            actual.push((v, dir, flash[0].1));
            expected.push((
                v,
                dir,
                Pose {
                    x: actor.x + dx * dir as f64,
                    y: actor.y + dy,
                    z: actor.z + dz,
                    dir,
                },
            ));
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn separate_falls_share_their_own_ground_point_and_outlive_recovery() {
    let media = crate::media();
    for v in 0..3 {
        let mut previous = None;
        for seed in [20261220, 20261221] {
            let mut sc = scene(v);
            sc.options["seed"] = seed.into();
            sc.options["targets"] = json!([]);
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(1250.);
            assert!(s.world().active().is_none() && s.world().objects().is_empty());
            let stone = if v == 1 { SIEG } else { STONE };
            let points = drops(&s, stone);
            // Only the ground layers are counted in the native FX log.
            // VP1's dispersed blue stones are visible in the empty-room frames.
            assert_eq!(points.len(), if v == 2 { 17 } else { 9 });
            assert!(points.windows(2).any(|w| w[0].1 != w[1].1));
            let period = if v == 2 { 400. / 18. } else { 1000. / 9. };
            for pair in points.windows(2) {
                assert!((period..period + 5.).contains(&(pair[1].0 - pair[0].0)));
            }
            if v == 1 {
                assert!(drops(&s, STONE).is_empty() && drops(&s, FLOOR).is_empty());
            } else {
                assert_eq!(drops(&s, FLOOR), points);
                assert!(drops(&s, SIEG).is_empty());
            }
            let xy: Vec<_> = points.iter().map(|(_, p)| (p.x, p.y)).collect();
            if let Some(old) = previous.replace(xy.clone()) {
                assert_ne!(old, xy);
            }
            s.play_to(3500.);
            let r = s.report();
            assert_eq!(times(&r.effects, stone).len(), points.len());
            assert_eq!(times(&r.releases, stone).len(), points.len());
            assert_eq!(
                times(&r.effects, FLOOR).len(),
                if v == 1 { 0 } else { points.len() }
            );
            assert_eq!(r.effects.len(), r.releases.len());
            assert!(s.world().effects().is_empty() && r.hits.is_empty());
        }
    }
}

#[test]
fn overlapping_bags_share_each_window_but_the_far_bag_is_outside() {
    let media = crate::media();
    for v in 0..3 {
        let mut sc = scene(v);
        sc.options["targets"] = json!([
            {"x":713,"mode":"lock"}, {"x":713,"mode":"lock"},
            {"x":903,"mode":"lock"}, {"x":1100,"mode":"lock"}
        ]);
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(1500.);
        let r = s.report();
        let hits = |id: &str| {
            r.hits
                .iter()
                .filter(|h| h.1 == id && h.2 == "attack")
                .map(|h| h.0)
                .collect::<Vec<_>>()
        };
        let near = hits("1");
        assert_eq!(near.len(), if v == 2 { 18 } else { 9 });
        assert_eq!(hits("2"), near);
        if v == 2 {
            assert_eq!(hits("3"), near);
        } else {
            assert!(hits("3").is_empty());
        }
        assert!(hits("4").is_empty());
    }
}

#[test]
fn prepared_kalla_and_its_off_switch_keep_the_same_tombstone_hits() {
    let media = crate::media();
    for v in 0..3 {
        for disabled in [false, true] {
            let mut sc = scene(v);
            sc.options["passives"] = json!({});
            let mut s = Session::new(media.clone(), sc).unwrap();
            assert!(s.world().has("kalla") && !s.world().flag("flameDisabled"));
            if disabled {
                assert!(s.press_skill(KALLA, 0));
                s.input("A", false);
                s.advance(1500.);
                assert!(s.world().active().is_none());
            }
            assert_eq!(s.world().flag("flameDisabled"), disabled);
            assert!(s.press_skill(TOMB, v));
            s.input("A", false);
            s.advance(7000.);
            let r = s.report();
            assert_eq!(
                r.hits.iter().filter(|h| h.2 == "attack").count(),
                if v == 2 { 18 } else { 9 }
            );
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 109137648).count(),
                if disabled { 0 } else { 3 }
            );
            assert_eq!(r.objects.iter().any(|o| o.1 == 30582), !disabled);
            assert_eq!(r.hits.iter().any(|h| h.2 == "flame"), !disabled);
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn only_sieg_reduces_the_injected_damage_during_rain() {
    let media = crate::media();
    for v in 0..3 {
        for time in [78., 390., 1300.] {
            let mut s = Session::new(media.clone(), scene(v)).unwrap();
            s.play_to(time);
            let before = s.world().actor().hp;
            assert!(s.input("damage", true));
            let damage = before - s.world().actor().hp;
            assert_eq!(damage, if v == 1 && time == 390. { 30 } else { 100 });
        }
    }
}

#[test]
fn cooldown_rejects_reentry_and_reset_clears_a_live_rain() {
    let media = crate::media();
    for v in 0..3 {
        let mut s = Session::new(media.clone(), scene(v)).unwrap();
        s.play_to(1300.);
        let first = s.report();
        assert_eq!(first.costs.len(), 1);
        assert!(!s.press_skill(TOMB, v));
        let retry = s.report();
        assert_eq!(retry.refused[0].1, "cooldown");
        assert_eq!(retry.costs, first.costs);
        assert_eq!(retry.objects, first.objects);
        s.reset();
        s.play_to(300.);
        assert!(!s.world().effects().is_empty() && !s.world().objects().is_empty());
        s.reset();
        assert!(s.world().active().is_none() && s.world().ready_at(44).is_none());
        assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
        s.play_to(1300.);
        assert_eq!(s.report().hits, first.hits);
    }
}
