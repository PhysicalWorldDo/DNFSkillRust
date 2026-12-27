//! Draw Sword in 7142, light sword, level 41. The bag stays at x=713
//! even when the actor turns around. No test injects a hit.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const DRAW: SkillKey = SkillKey::new(0, 1, 9);
const SLASH: u32 = 109133604;

fn scene(variant: u32, dir: i32) -> Scenario {
    let mut scene = Scenario::new(DRAW, variant).unwrap();
    scene.options["dir"] = dir.into();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock"}]);
    scene
}

#[test]
fn light_sword_creates_one_dummy_and_the_matching_arcs_on_slash_frame_one_even_on_whiff() {
    let media = crate::media();
    for v in 0..=2 {
        let mut empty = scene(v, 1);
        empty.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), empty).unwrap();
        s.play_to(if v == 1 { 273. } else { 351. });
        let w = s.world();
        let scale = if v == 1 { 1.45 } else { 1. };
        assert_eq!(w.objects().len(), 1);
        let object = &w.objects()[0].track;
        assert_eq!(object.object, Some(SLASH));
        assert_eq!(object.rate, w.active().unwrap().rate);
        assert_eq!(object.scale, scale);
        assert!(w.effects().iter().all(|e| e.track.scale == scale));
        s.play_to(1600.);
        let r = s.report();
        let frame_one = s
            .events()
            .iter()
            .find(|e| {
                e.entity == 0
                    && e.time >= r.motions[1].0
                    && matches!(e.kind, EventKind::Frame { frame: 1 })
            })
            .unwrap()
            .time;
        assert_eq!(r.objects, [(frame_one, SLASH)]);
        assert_eq!(r.effects.len(), if v == 2 { 6 } else { 4 });
        assert!(r.effects.iter().all(|(at, _)| *at == frame_one));
        let colors: Vec<_> = r
            .effects
            .iter()
            .filter_map(|(_, p)| p.strip_suffix("_ldodge_upper.ani")?.rsplit('_').next())
            .collect();
        if v == 2 {
            assert_eq!(colors, ["white", "blue"]);
        } else {
            assert_eq!(colors, ["blue"]);
        }
        assert_eq!(r.removals.len(), 1);
        assert!((175. ..=201.).contains(&(r.removals[0].0 - frame_one)));
        assert_eq!(r.effects.len(), r.releases.len());
        assert!(r.hits.is_empty() && r.states.is_empty() && r.buffs.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn deft_grip_owns_the_wave_once_and_uses_its_own_attack_table() {
    let media = crate::media();
    for dir in [-1, 1] {
        let mut s = Session::new(media.clone(), scene(1, dir)).unwrap();
        s.play_to(1200.);
        let r = s.report();
        assert_eq!(r.buffs.len(), 1);
        assert_eq!(r.buffs[0].1, "weaponSwitch");
        assert_eq!(r.objects.len(), 2);
        assert_eq!(r.objects[1].1, 25952);
        assert_eq!(r.objects[1].0, r.contacts[0].0);
        let wave = s
            .events()
            .iter()
            .find(|e| matches!(e.kind, EventKind::Register { object: 25952, .. }))
            .unwrap();
        assert_eq!(wave.skill, SkillKey::new(0, 1, 246));
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Write { damage_input, .. } => {
                    Some((e.skill.id, damage_input.unwrap().attack))
                }
                _ => None,
            })
            .collect();
        assert_eq!(writes[0].0, 9);
        if dir > 0 {
            assert_eq!(writes.len(), 2);
            assert_eq!(writes[1].0, 246);
            assert_ne!(writes[0].1, writes[1].1);
        } else {
            assert_eq!(writes.len(), 1);
        }
        assert_eq!(r.end[0].1, 9);
        assert!(r.missing.is_empty());
    }
    let mut off = scene(1, 1);
    off.options["passives"] = json!({"246":0});
    let mut s = Session::new(media, off).unwrap();
    s.replay();
    assert_eq!(s.report().objects.len(), 1);
    assert!(s.report().buffs.is_empty());
}

#[test]
fn draw_passive_changes_both_lightning_hits_but_not_deft_grips_wave() {
    let media = crate::media();
    // Compare the attack input before target mitigation. The bag locks its HP.
    for (enabled, main, follow) in [(true, 349715, 104844), (false, 233110, 69863)] {
        for v in [1, 2] {
            let mut scene = scene(v, 1);
            if !enabled {
                scene.options["passives"] = json!({"239":0});
            }
            let mut s = Session::new(media.clone(), scene).unwrap();
            s.play_to(1000.);
            let direct: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| match &e.kind {
                    EventKind::Write {
                        key, damage_input, ..
                    } if key != "attack3" => Some((e.skill.id, damage_input.unwrap().attack)),
                    _ => None,
                })
                .collect();
            let second = if v == 1 { (246, 12305) } else { (9, follow) };
            assert_eq!(direct, [(9, main), second]);
        }
    }
}

#[test]
fn deft_grip_cannot_change_the_owner_of_the_next_target_or_repeat_on_reentry() {
    let media = crate::media();
    let mut scene = scene(1, 1);
    scene.options["targets"] = json!([{"x":713,"mode":"lock"},{"x":763,"mode":"lock"}]);
    let mut s = Session::new(media, scene).unwrap();
    assert!(s.press_skill(DRAW, 1));
    s.advance(39.);
    s.input("A", false);
    s.advance(273.);
    assert!(s.press_skill(DRAW, 1));
    s.input("A", false);
    s.advance(1200.);
    let owners: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| matches!(e.kind, EventKind::Write { .. }).then_some(e.skill.id))
        .collect();
    assert_eq!(owners, [9, 9, 246, 246, 9, 9]);
    assert_eq!(
        s.report().objects.iter().map(|o| o.1).collect::<Vec<_>>(),
        [SLASH, 25952, SLASH]
    );
    assert_eq!(s.report().buffs.len(), 1);
    assert_eq!(s.report().costs.len(), 1);
}

#[test]
fn only_deft_grips_wave_changes_skill_even_with_weapon_specific_extras() {
    let media = crate::media();
    // The client preset has a light sword. The other weapons exercise
    // isolation of the shared VP1 trigger in the simulation.
    for weapon in ["light", "katana", "blunt", "heavy", "short"] {
        let mut scene = scene(1, 1);
        scene.options["weapon"] = weapon.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(1600.);
        let wave = s
            .events()
            .iter()
            .find(|e| matches!(e.kind, EventKind::Register { object: 25952, .. }))
            .unwrap();
        let mut waves = 0;
        for e in s.events() {
            match &e.kind {
                EventKind::Register { object, .. } | EventKind::Remove { object } => {
                    assert_eq!(e.skill.id, if *object == 25952 { 246 } else { 9 });
                }
                EventKind::Write { damage_input, .. } => {
                    assert_eq!(e.cast, wave.cast);
                    if e.entity == wave.entity {
                        waves += 1;
                        assert_eq!(e.skill.id, 246);
                    } else {
                        assert_eq!(e.skill, DRAW);
                    }
                    assert!(damage_input.is_some());
                }
                _ => {}
            }
        }
        assert_eq!(waves, 1);
        assert_eq!(s.report().buffs.len(), 1);
        assert_eq!(s.report().begin, [(0., 9)]);
    }
}

#[test]
fn lightning_follow_up_is_bound_to_the_target_of_the_first_contact() {
    let media = crate::media();
    let mut scene = scene(2, -1);
    scene.options["targets"] = json!([
        {"id":"near","x":713,"mode":"lock"},
        {"id":"far","x":1113,"mode":"lock"},
        {"id":"evaded","x":703,"mode":"lock","evasion":1}
    ]);
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(19000.);
    let r = s.report();
    assert_eq!(r.objects.len(), 2);
    assert_eq!(r.objects[0].1, SLASH);
    assert_eq!(r.objects[1].1, 30582);
    assert_eq!(r.objects[1].0, r.contacts[0].0);
    assert_eq!(r.contacts.len(), 2);
    assert!(r.contacts[0].0 < r.contacts[1].0);
    assert_eq!(r.hits[0].2, "attack1");
    assert_eq!(r.hits[1].2, "attack2");
    assert!(
        r.hits
            .iter()
            .all(|(_, id, _, net)| id == "near" && *net == 0)
    );
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert_eq!(r.states, [(r.contacts[1].0, "shock".to_string())]);
    // The two direct hits and the subsequent writes have distinct evidence.
    assert_eq!(r.hits.len() - 2, 34);
    assert!(r.hits[2..].iter().all(|h| h.2 == "attack3"));
    assert!(r.hits[2].0 > r.hits[1].0);
    assert!(
        r.hits[2..]
            .windows(2)
            .all(|p| (480. ..=522.).contains(&(p[1].0 - p[0].0)))
    );
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(!s.world().targets()[0].statuses.contains_key("shock"));
}

#[test]
fn lightning_respects_status_immunity_and_reset_clears_pending_writes() {
    let media = crate::media();
    let mut scene = scene(2, 1);
    scene.options["targets"] = json!([
        {"x":713,"mode":"lock","controlImmune":true},
        {"x":763,"mode":"lock"}
    ]);
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(1200.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 4);
    assert_eq!(r.hits.iter().filter(|h| h.1 == "1").count(), 2);
    assert_eq!(
        r.hits
            .iter()
            .filter(|h| h.1 == "2" && h.2 == "attack3")
            .count(),
        2
    );
    assert_eq!(r.states.len(), 1);
    s.reset();
    s.advance(19000.);
    assert!(s.report().hits.is_empty());
    assert!(!s.world().has("weaponSwitch"));
    assert!(s.world().targets().iter().all(|t| t.statuses.is_empty()));
}

#[test]
fn lightning_recast_keeps_the_new_follow_up_and_its_writes_on_the_new_cast() {
    let media = crate::media();
    let mut s = Session::new(media, scene(2, 1)).unwrap();
    s.play_to(13650.);
    assert!(s.world().targets()[0].statuses.contains_key("shock"));
    assert!(s.press_skill(DRAW, 2));
    s.advance(39.);
    s.input("A", false);
    s.advance(1000.);
    let follow_ups: Vec<_> = s
        .events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Register { object: 30582, .. }))
        .collect();
    assert_eq!(follow_ups.len(), 2);
    assert_ne!(follow_ups[0].cast, follow_ups[1].cast);
    for follow in follow_ups {
        let keys: Vec<_> = s
            .events()
            .iter()
            .filter(|e| e.entity == follow.entity && e.cast == follow.cast)
            .filter_map(|e| match &e.kind {
                EventKind::Write { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();
        assert!(keys.starts_with(&["attack2", "attack3"]));
    }
    let r = s.report();
    assert_eq!(r.contacts.len(), 4);
    assert_eq!(r.costs.len(), 2);
    assert!(r.refused.is_empty());
}

#[test]
fn unaffordable_draw_has_no_objects_costs_or_cooldown_in_any_form() {
    let media = crate::media();
    for v in 0..=2 {
        for (field, amount) in [("mp", 580), ("cubes", 0)] {
            let mut scene = scene(v, 1);
            scene.options[field] = amount.into();
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(!s.press_skill(DRAW, v));
            s.advance(1000.);
            let r = s.report();
            assert_eq!(r.refused, [(0., field.to_string())]);
            assert!(r.costs.is_empty() && r.objects.is_empty() && r.hits.is_empty());
            assert_eq!(s.world().cooldown(9), 0.);
        }
    }
}

#[test]
fn light_sword_reentry_requires_mastery_and_does_not_buy_another_cast() {
    let media = crate::media();
    for v in 0..=2 {
        for rank in [6, 7] {
            let mut scene = scene(v, 1);
            scene.options["passives"] = json!({"4":rank,"246":0});
            let mut s = Session::new(media.clone(), scene).unwrap();
            assert!(s.press_skill(DRAW, v));
            s.advance(39.);
            s.input("A", false);
            s.advance(351.);
            assert!(s.press_skill(DRAW, v));
            s.input("A", false);
            s.advance(1200.);
            let r = s.report();
            assert_eq!(r.costs, [(0., 581, 1, Some(13500.))]);
            assert_eq!(r.contacts.len(), if rank == 7 { 2 } else { 1 });
            assert_eq!(r.motions.len(), if rank == 7 && v != 2 { 3 } else { 2 });
            assert!(!s.press_skill(DRAW, v));
            s.advance(13000.);
            assert!(s.press_skill(DRAW, v));
            s.reset();
            s.advance(1000.);
            assert!(s.report().hits.is_empty() && s.world().objects().is_empty());
            assert_eq!(s.world().cooldown(9), 0.);
        }
    }
}
