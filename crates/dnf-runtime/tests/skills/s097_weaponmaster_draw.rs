//! Lightning Draw Sword, 7142 light sword. The bag stays at world x=713.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const DRAW: SkillKey = SkillKey::new(0, 1, 97);

fn scene(v: u32, dir: i32) -> Scenario {
    let mut s = Scenario::new(DRAW, v).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    s
}

#[test]
fn charge_intro_hands_off_to_the_loop_once_even_while_held() {
    let media = crate::media();
    for v in 0..=2 {
        for hold in [39., 500.] {
            let mut scenario = scene(v, 1);
            scenario.inputs[1].time = hold;
            let mut s = Session::new(media.clone(), scenario).unwrap();
            s.play_to(78.);
            assert_eq!(s.world().effects().len(), 1);
            s.play_to(400.);
            if hold > 400. {
                assert_eq!(s.report().motions.len(), 1);
                assert!(s.report().objects.is_empty());
            }
            s.play_to(2000.);
            let r = s.report();
            assert_eq!(r.effects.len(), 4);
            assert!(r.effects[0].1.ends_with("chargestartfront_00.ani"));
            assert!(r.effects[1].1.ends_with("chargeloopfront_00.ani"));
            assert_eq!(r.releases[0].1, r.effects[0].1);
            assert_eq!(r.releases[0].0, r.effects[1].0);
            assert_eq!(r.releases[1].0, r.motions[1].0);
            assert_eq!(r.releases.len(), 4);
            assert!(s.world().effects().is_empty());
        }
    }
}

#[test]
fn light_sword_vp_keeps_hit_stop_and_wave_lifetime_separate() {
    let media = crate::media();
    // Registration, first idle sample and destroy request in the right-facing takes.
    for (v, born, idle, removed) in [
        (1, 280.004, 512.124, 1246.166),
        (2, 383.406, 614.825, 7108.210),
    ] {
        for dir in [-1, 1] {
            let mut s = Session::new(media.clone(), scene(v, dir)).unwrap();
            s.play_to(468.);
            let wave = &s.world().objects()[0].track;
            assert_eq!(wave.object, Some(20064));
            assert_eq!(
                (wave.pose.x, wave.pose.y, wave.pose.z, wave.pose.dir),
                (613., 255., 50., dir)
            );
            s.play_to(8000.);
            let r = s.report();
            let times = [r.objects[0].0, r.end[0].0, r.removals[0].0];
            for (actual, observed) in times.into_iter().zip([born, idle, removed]) {
                assert!((actual - observed).abs() <= 19.5, "v{v} {times:?}");
            }
            assert_eq!(r.motions[0].2, if v == 1 { 1.67 } else { 1. });
            assert_eq!(r.motions[1].2, 1.629);
            assert_eq!(r.contacts.len(), 1);
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert!(s.world().objects().is_empty());
        }
    }
}

#[test]
fn light_sword_slash_pays_twenty_shock_ticks_without_a_second_contact() {
    let media = crate::media();
    for v in 0..=2 {
        for dir in [-1, 1] {
            let mut s = Session::new(media.clone(), scene(v, dir)).unwrap();
            s.play_to(11500.);
            let r = s.report();
            assert_eq!(r.contacts.len(), 1);
            assert_eq!(r.states, [(r.contacts[0].0, "shock".into())]);
            assert_eq!(r.hits.len(), 21);
            assert_eq!(r.hits[0].2, "attack1");
            assert!(r.hits.iter().all(|h| h.1 == "1" && h.3 == 0));
            assert!(r.hits[1..].iter().all(|h| h.2 == "attack3"));
            let delay = r.hits[1].0 - r.hits[0].0;
            assert!(delay > 0. && delay <= 19.5);
            assert!(
                r.hits[1..]
                    .windows(2)
                    .all(|pair| (480. ..=522.).contains(&(pair[1].0 - pair[0].0)))
            );
            assert!(!s.world().targets()[0].statuses.contains_key("shock"));
            let inputs: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match e.kind {
                    EventKind::Write { damage_input, .. } => {
                        Some((e.skill, e.cast, damage_input.unwrap().attack))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(inputs[0].2, if v == 2 { 636969 } else { 1274038 });
            assert!(inputs.iter().all(|p| p.0 == DRAW && p.1 == inputs[0].1));
        }
    }
}

#[test]
fn wave_skips_the_blade_victim_and_does_not_copy_its_ticks_to_other_targets() {
    let media = crate::media();
    for v in 0..=2 {
        let mut mixed = scene(v, 1);
        mixed.options["targets"] = json!([
            {"id":"blade","x":713,"mode":"lock"},
            {"id":"immune","x":743,"mode":"lock","controlImmune":true},
            {"id":"wave","x":1113,"mode":"lock"},
            {"id":"high","x":713,"z":3500,"mode":"lock"},
            {"id":"evaded","x":723,"mode":"lock","evasion":1}
        ]);
        let mut s = Session::new(media.clone(), mixed).unwrap();
        s.play_to(11500.);
        let r = s.report();
        let keys = |id: &str| {
            r.hits
                .iter()
                .filter(|h| h.1 == id)
                .map(|h| h.2.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(r.contacts.len(), 3);
        assert_eq!(keys("immune"), ["attack1"]);
        assert_eq!(keys("wave"), ["attack2"]);
        assert!(keys("high").is_empty() && keys("evaded").is_empty());
        let blade = keys("blade");
        assert_eq!(blade.len(), 21);
        assert_eq!(blade[0], "attack1");
        assert!(blade[1..].iter().all(|&key| key == "attack3"));

        let mut empty = scene(v, 1);
        empty.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), empty).unwrap();
        s.replay();
        let r = s.report();
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.states.is_empty());
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.removals.len(), 1);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn two_charges_keep_distinct_waves_and_refresh_one_at_a_time() {
    let media = crate::media();
    let mut s = Session::new(media, scene(2, 1)).unwrap();
    s.play_to(897.);
    assert_eq!(s.world().cooldown(97), 0.);
    assert!(s.press_skill(DRAW, 2));
    s.input("A", false);
    s.advance(897.);
    assert_eq!(s.world().objects().len(), 2);
    assert!(!s.press_skill(DRAW, 2));
    assert_eq!(s.world().ready_at(97), Some(22500.));
    assert_eq!(
        s.report().costs,
        [(0., 1195, 2, Some(22500.)), (897., 1195, 2, Some(22500.))]
    );
    s.advance(10000.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 2);
    assert_eq!(r.removals.len(), 2);
    assert_eq!(r.refused, [(1794., "cooldown".into())]);
    let casts: Vec<_> = s
        .events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Register { object: 20064, .. }))
        .map(|e| e.cast)
        .collect();
    assert_eq!(casts.len(), 2);
    assert_ne!(casts[0], casts[1]);
    for cast in casts {
        assert_eq!(
            s.events()
                .iter()
                .filter(|e| e.cast == cast
                    && matches!(&e.kind, EventKind::Write { key, .. } if key == "attack3"))
                .count(),
            20
        );
    }
    s.advance(11000.);
    assert!(s.press_skill(DRAW, 2));
    assert_eq!(s.world().ready_at(97), Some(45000.));
}

#[test]
fn changing_selection_keeps_the_cast_and_reset_removes_pending_damage() {
    let media = crate::media();
    let mut s = Session::new(media, scene(2, 1)).unwrap();
    s.play_to(234.);
    assert!(s.select(DRAW, 0));
    s.play_to(2000.);
    let wave = &s.world().objects()[0].track;
    assert_eq!(wave.variant(), 2);
    assert!(wave.draw_alpha > 0);
    assert_eq!(s.report().contacts.len(), 1);
    s.reset();
    s.advance(11500.);
    assert!(s.report().hits.is_empty() && s.world().objects().is_empty());
    assert!(s.world().effects().is_empty() && s.world().targets()[0].statuses.is_empty());
    assert_eq!(s.world().cooldown(97), 0.);
    assert!(s.press_skill(DRAW, 0));
    s.input("A", false);
    s.advance(2000.);
    assert!(s.world().objects().is_empty());
    assert!(!s.press_skill(DRAW, 0));
    assert_eq!(s.report().costs.len(), 1);
}

#[test]
fn quick_draw_can_cancel_into_upward_slash_only_after_wave_creation() {
    let media = crate::media();
    for (v, time, allowed) in [
        (1, 234., false),
        (1, 351., true),
        (0, 448.5, false),
        (2, 448.5, false),
    ] {
        let mut s = Session::new(media.clone(), scene(v, 1)).unwrap();
        s.play_to(time);
        assert_eq!(s.press_skill(SkillKey::new(0, 1, 46), 0), allowed);
        s.input("A", false);
        s.advance(11500.);
        let r = s.report();
        assert_eq!(r.costs.len(), 1 + usize::from(allowed));
        assert_eq!(r.hits.iter().filter(|h| h.2 == "attack3").count(), 20);
        assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    }
}

#[test]
fn charge_costs_and_light_sword_cooldown_use_the_current_passive_level() {
    let media = crate::media();
    for v in 0..=2 {
        for (option, amount) in [("mp", 1194), ("cubes", 1)] {
            let mut scene = scene(v, 1);
            scene.options[option] = amount.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(!s.press_skill(DRAW, v));
            s.advance(11500.);
            let r = s.report();
            assert_eq!(r.refused, [(0., option.into())]);
            assert!(r.costs.is_empty() && r.objects.is_empty() && r.hits.is_empty());
            assert_eq!(s.world().cooldown(97), 0.);
        }
        let mut scene = scene(v, 1);
        scene.options["passives"] = json!({"33":0});
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1000.);
        assert_eq!(
            s.report().costs[0].3,
            Some(if v == 2 { 25000. } else { 50000. })
        );
    }
}

#[test]
fn passive_modifies_the_blade_and_wave_but_only_the_light_sword_applies_shock() {
    let media = crate::media();
    for v in 0..=2 {
        let mut inputs = Vec::new();
        for enabled in [false, true] {
            let mut scene = scene(v, 1);
            scene.options["targets"] = json!([{"x":713,"mode":"lock"},{"x":1113,"mode":"lock"}]);
            if !enabled {
                scene.options["passives"] = json!({"239":0});
            }
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.play_to(11500.);
            let attacks: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Write {
                        key, damage_input, ..
                    } if key == "attack1" || key == "attack2" => Some(damage_input.unwrap().attack),
                    _ => None,
                })
                .collect();
            assert_eq!(attacks.len(), 2);
            assert_eq!(s.report().contacts.len(), 2);
            inputs.push(attacks);
        }
        assert!(inputs[1][0] > inputs[0][0] && inputs[1][1] > inputs[0][1]);
        assert_eq!(inputs[1][1], [1146624, 1274038, 573262][v as usize]);
        for weapon in ["short", "heavy", "blunt", "katana"] {
            let mut scene = scene(v, 1);
            scene.options["weapon"] = weapon.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.play_to(11500.);
            let r = s.report();
            assert_eq!(r.contacts.len(), 1);
            assert!(r.states.iter().all(|state| state.1 != "shock"));
            assert!(r.hits.iter().all(|h| h.2 != "attack3"));
        }
    }
}
