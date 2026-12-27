//! 7142 used a single grounded 60 with Keiga, both facings and an empty room.
//! No air input, manual buff switch, cooldown retry or actual 111 link was captured.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::{REGISTRY, registered};
use serde_json::json;

const FLASH: SkillKey = SkillKey::new(0, 2, 60);
const KEIGA: SkillKey = SkillKey::new(0, 2, 18);
const KALLA: SkillKey = SkillKey::new(0, 2, 82);
const UPPER: SkillKey = SkillKey::new(0, 2, 46);

fn direct_preset(v: u32, dir: i32, empty: bool) -> Scenario {
    let mut sc = Scenario::new(FLASH, v).unwrap();
    assert!(sc.options.get("intension").is_none());
    // The VP1 demo starts with 'linked'. Exercise the single action instead.
    sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
    sc.options["prepared"] = true.into();
    sc.options["x"] = 613.into();
    sc.options["y"] = 255.into();
    sc.options["z"] = 0.into();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    sc
}

// Keep the original manual reinforcement fixture, including its 17 s cooldown.
fn direct(v: u32, dir: i32, empty: bool) -> Scenario {
    let mut sc = direct_preset(v, dir, empty);
    sc.options["intension"] = 2.into();
    sc
}

fn projectile_removals(s: &Session, source: SkillKey) -> Vec<f64> {
    s.events()
        .iter()
        .filter(|e| e.skill == source && matches!(e.kind, EventKind::Remove { object: 30582 }))
        .map(|e| e.time)
        .collect()
}

// Six single casts in 7142. The evolution selector changed with VP, while
// variation selector 2 left 388934.75 unchanged. After the 100 offset the
// script submitted 388834 to 30582. The bag's HP review restored its HP.
const NATIVE_ATTACK: i64 = 388_834;

#[test]
fn selected_flash_keeps_the_recorded_preset_separate_from_manual_reinforcement() {
    let media = crate::media();
    for v in 0..3 {
        let mut preset_flames = Vec::new();
        // Only the preset has a native comparison. Manual choices and
        // cooldowns are practice controls outside the 7 s capture window.
        for (manual, expected, cd) in [
            (None, NATIVE_ATTACK, 20000.),
            (Some(0_u32), NATIVE_ATTACK, 20000.),
            (Some(1), 602_748, 20000.),
            (Some(2), 536_629, 17000.),
        ] {
            let mut sc = direct_preset(v, 1, false);
            if let Some(choice) = manual {
                sc.options["intension"] = choice.into();
            }
            let mut s = Session::new(media.clone(), sc).unwrap();
            let request = s.world().selection();
            assert_eq!(
                (request.key, request.variant, request.level),
                (FLASH, v, 38)
            );
            assert_eq!(s.world().actor().passives[&244], 14);
            s.play_to(1150.5);
            assert!(s.report().hits.is_empty());
            let shot = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(30582))
                .unwrap();
            let origin = shot.track.origin;
            assert_eq!(origin.request.key, FLASH);
            assert_eq!(shot.anchor, Some(0));
            s.play_to(7000.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 60)]);
            assert_eq!(r.costs, [(0., 993, 1, Some(cd))]);
            assert_eq!(s.world().ready_at(60), Some(cd));
            assert_eq!(r.actor, [983., 255., 0., 10000., 9007., 99.]);
            assert!(r.missing.is_empty() && r.refused.is_empty());

            let mut attacks = Vec::new();
            let mut flames = Vec::new();
            for e in s.events() {
                if let EventKind::Write {
                    target,
                    key,
                    before,
                    after,
                    net,
                    damage_input,
                    ..
                } = &e.kind
                {
                    let input = damage_input.expect("missing attack input on the locked bag");
                    assert_eq!(target, "1");
                    assert_eq!((*before, *after, *net), (4_675_375_616, 4_675_375_616, 0));
                    if e.skill == FLASH {
                        assert_eq!((e.cast, e.entity), (origin.cast, origin.entity));
                        assert_eq!(key, "attack");
                        assert!(input.light && input.power.is_none());
                        attacks.push((e.time, input.attack));
                    } else {
                        assert_eq!(e.skill, KALLA);
                        assert_ne!(e.entity, origin.entity);
                        assert_eq!(key, "flame");
                        assert!(input.attack > 0);
                        flames.push((e.time, input.attack));
                    }
                }
            }
            assert_eq!(attacks, [(1170., expected)], "VP {v}, manual {manual:?}");
            assert_eq!(flames.len(), if v == 1 { 5 } else { 0 });
            if manual.is_none() {
                preset_flames = flames;
            } else {
                assert_eq!(flames, preset_flames, "VP {v}, manual {manual:?}");
            }
        }
    }
}

#[test]
fn flash_level_and_mastery_change_the_input_before_target_hp_limits() {
    let media = crate::media();
    // Practice controls on the same sweep. The immune target creates no
    // bind, the fragile target loses one HP, and the locked bag loses none.
    for (level, mastery, preset, enhanced) in [
        (38_u32, 0_u32, 262_693, 362_555),
        (38, 13, 383_578, 529_376),
        (38, 14, NATIVE_ATTACK, 536_629),
        (37, 14, 380_534, 525_175),
    ] {
        for (mut sc, expected) in [
            (direct_preset(1, 1, false), preset),
            (direct(1, 1, false), enhanced),
        ] {
            sc.options["level"] = level.into();
            sc.options["passives"] = json!({"244":mastery,"82":0});
            sc.options["targets"] = json!([
                {"id":"fragile","x":713,"mode":"bag","hp":1},
                {"id":"immune","x":700,"mode":"immune"},
                {"id":"locked","x":690,"mode":"lock","hp":100}
            ]);
            let mut s = Session::new(media.clone(), sc).unwrap();
            assert_eq!(s.world().selection().level, level);
            assert_eq!(s.world().actor().passives[&244], mastery);
            assert!(!s.world().has("kalla"));
            s.play_to(7000.);
            let mut writes = Vec::new();
            for e in s.events() {
                if let EventKind::Write {
                    target,
                    key,
                    before,
                    after,
                    net,
                    damage_input,
                    ..
                } = &e.kind
                {
                    assert_eq!(e.skill, FLASH);
                    assert_eq!(key, "attack");
                    assert_eq!(damage_input.unwrap().attack, expected);
                    writes.push((target.as_str(), *before, *after, *net));
                }
            }
            writes.sort_unstable();
            assert_eq!(writes, [("fragile", 1, 0, 1), ("locked", 100, 100, 0)]);
            assert_eq!(projectile_removals(&s, FLASH).len(), 2);
        }
    }
}

#[test]
fn manual_choice_on_another_selection_does_not_enhance_flash_or_its_objects() {
    let media = crate::media();
    let mut s = Session::new(media, direct(0, 1, false)).unwrap();
    let flash = s.world().selection();
    // These are coefficient probes. Only the child writes HP in the cast.
    for (selection, expected) in [(FLASH, 536_629), (UPPER, NATIVE_ATTACK)] {
        assert!(s.select(selection, 0));
        for object in [None, Some(109117183), Some(30582)] {
            let input = REGISTRY
                .damage_input_from(s.world(), flash, "attack", 0., object)
                .unwrap();
            assert_eq!(input.attack, expected, "{selection:?} {object:?}");
        }
    }
}

#[test]
fn vp1_guide_offers_a_direct_cast_and_an_optional_whip_follow_up() {
    let controls = registered(FLASH).unwrap().controls();
    assert_eq!(controls.tags[1], "VP1");
    let note = &controls.notes[1];
    assert!(note.contains("凯贾") && note.contains("直接按 A"));
    // The HUD translates the catalog's Q to the linked action key.
    assert!(note.contains("也可按 Q 发动鬼影鞭") && note.contains("动作中按 A 追斩"));
}

#[test]
fn direct_cast_sweeps_the_fixed_bag_in_both_directions_then_settles_once() {
    let media = crate::media();
    for v in 0..3 {
        for dir in [1, -1] {
            let mut sc = direct(v, dir, false);
            // Isolate 60. The captures show no 82 objects and do not establish
            // whether the native character had enabled Kalla.
            sc.options["passives"] = json!({"82":0});
            let mut s = Session::new(media.clone(), sc).unwrap();
            assert!(s.world().has("keiga") && !s.world().has("kalla"));
            assert_eq!(s.world().targets()[0].pose.x, 713.);
            s.play_to(195.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 60)], "{v}/{dir} {:?}", r.refused);
            assert!(
                r.motions[0]
                    .1
                    .ends_with("/newghoststepslashreadybody_body.ani")
            );
            assert!(
                r.motions[1]
                    .1
                    .ends_with("/newghoststepslashmovebody_body.ani")
            );
            assert!(
                r.effects[0]
                    .1
                    .ends_with("/newghoststepslashbodyeffectb_00.ani")
            );
            assert_eq!(r.releases.len(), 1);
            assert_eq!(r.releases[0].1, r.effects[0].1);
            assert_eq!(r.actor[0], 613. + 370. * f64::from(dir));
            assert!(s.world().active().unwrap().stage.invincible);
            let sweep = &s.world().objects()[0].track;
            assert_eq!(sweep.object, Some(20026));
            assert_eq!(sweep.scale, if v == 1 { 1.3 } else { 1. });
            let bind = &s.world().objects()[1].track;
            assert_eq!(bind.object, Some(109117183));
            assert_eq!((bind.pose.x, bind.pose.y, bind.pose.z), (713., 255., 50.));
            assert_eq!(bind.pose.dir, 1);
            assert_eq!(r.contacts.len(), 1);
            assert!(r.hits.is_empty());
            s.play_to(900.);
            assert!(s.world().active().is_none() && s.report().hits.is_empty());
            s.play_to(7000.);
            let r = s.report();
            assert_eq!(
                r.objects.iter().map(|o| o.1).collect::<Vec<_>>(),
                [20026, 109117183, 30582]
            );
            assert_eq!(r.contacts.len(), 2);
            let hit = r.contacts[1].0;
            assert!((hit - r.contacts[0].0 - 1020.).abs() < 50.);
            assert_eq!(r.hits, [(hit, "1".into(), "attack".into(), 0)]);
            assert_eq!(r.removals.len(), 3);
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
            assert!(r.missing.is_empty() && r.refused.is_empty());
        }
    }
}

#[test]
fn prepared_vp1_does_not_mix_any_kalla_writes_into_the_flash_attack() {
    let media = crate::media();
    for dir in [1, -1] {
        let mut s = Session::new(media.clone(), direct(1, dir, false)).unwrap();
        assert!(s.world().has("kalla"));
        s.play_to(7000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 60)], "{dir} {:?}", r.refused);
        let mut attacks = 0;
        let mut flames = 0;
        for e in s.events() {
            if let EventKind::Write { key, .. } = &e.kind {
                if e.skill == FLASH {
                    assert_eq!(key, "attack");
                    attacks += 1;
                } else {
                    assert_eq!(e.skill, KALLA);
                    assert_eq!(key, "flame");
                    flames += 1;
                }
            }
        }
        assert_eq!(attacks, 1);
        // This extra stack comes from the practice preset, outside the
        // single 60 settlement observed on the native bag.
        assert_eq!(r.objects.iter().filter(|o| o.1 == 109137648).count(), 1);
        assert_eq!(flames, 5);
        let ticks: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.2 == "flame")
            .map(|h| h.0)
            .collect();
        assert_eq!(ticks, [2223., 3217.5, 4212., 5226., 6220.5]);
        assert_eq!(
            projectile_removals(&s, KALLA),
            [2320.5, 3315., 4309.5, 5323.5, 6318.]
        );
        assert!(s.world().objects().is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn empty_cast_pays_once_and_cannot_repeat_on_cooldown() {
    let media = crate::media();
    for v in 0..3 {
        let mut s = Session::new(media.clone(), direct(v, 1, true)).unwrap();
        s.play_to(3900.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 60)], "v={v} {:?}", r.refused);
        assert_eq!(r.actor, [983., 255., 0., 10000., 9007., 99.]);
        assert_eq!(r.costs, [(0., 993, 1, Some(17000.))]);
        assert_eq!(s.world().ready_at(60), Some(17000.));
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.targets.is_empty());
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 20026);
        assert_eq!(r.removals, [(1345.5, 20026)]);
        assert!(s.world().objects().is_empty() && s.world().active().is_none());
        assert!(!s.press_skill(FLASH, v));
        let retry = s.report();
        assert_eq!(retry.refused, [(3900., "cooldown".into())]);
        assert_eq!(retry.costs, r.costs);
        assert_eq!(retry.actor, r.actor);
        s.reset();
        assert!(s.world().ready_at(60).is_none());
        assert!(s.world().objects().is_empty() && s.report().begin.is_empty());
    }
}

#[test]
fn keiga_is_required_even_for_vp1_and_manual_keiga_enables_direct_input() {
    let media = crate::media();
    for v in 0..3 {
        let mut sc = direct(v, 1, true);
        sc.options["prepared"] = false.into();
        let mut s = Session::new(media.clone(), sc).unwrap();
        assert!(!s.world().has("keiga"));
        assert!(!s.press_skill(FLASH, v));
        assert_eq!(s.report().refused, [(0., "需要残影之凯贾".into())]);
        assert!(s.report().costs.is_empty() && s.world().ready_at(60).is_none());
        assert!(s.press_skill(KEIGA, 0));
        s.input("A", false);
        s.advance(1950.);
        assert!(s.world().has("keiga") && !s.world().has("kalla"));
        assert!(s.press_skill(FLASH, v), "{:?}", s.report().refused);
        assert_eq!(s.world().active().unwrap().skill(), 60);
    }
}

#[test]
fn only_vp2_accepts_airborne_input_and_returns_to_the_ground() {
    let media = crate::media();
    for v in 0..3 {
        let mut sc = direct(v, 1, true);
        sc.options["z"] = 100.into();
        let mut s = Session::new(media.clone(), sc).unwrap();
        assert_eq!(s.world().actor().pose.z, 100.);
        s.play_to(195.);
        let r = s.report();
        if v == 2 {
            assert_eq!(r.begin, [(0., 60)]);
            assert_eq!((r.actor[0], r.actor[2]), (983., 0.));
            assert_eq!(r.objects[0].1, 20026);
            assert!(r.refused.is_empty() && r.missing.is_empty());
        } else {
            assert_eq!(r.refused, [(0., "仅 VP2 可在空中使用".into())]);
            assert!(r.begin.is_empty() && r.costs.is_empty() && r.objects.is_empty());
        }
    }
}

#[test]
fn vp1_whip_demo_still_casts_in_parallel_without_a_second_body_motion() {
    let media = crate::media();
    let mut s = Session::new(media, Scenario::new(FLASH, 1).unwrap()).unwrap();
    s.replay();
    let r = s.report();
    assert_eq!(r.begin, [(0., 111), (136.5, 60)]);
    assert!(r.end.contains(&(136.5, 60, "parallel".into())));
    assert!(r.refused.is_empty() && r.missing.is_empty());
    assert!(!r.motions.iter().any(|m| m.1.contains("ghoststepslash")));
    let writes: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write { key, .. } if e.skill == FLASH => Some((e.time, key.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(writes, [(1189.5, "attack")]);
    assert_eq!(projectile_removals(&s, FLASH), [1189.5]);
}

#[test]
fn a_locked_detonation_finishes_after_settlement_and_any_kalla_spawn_in_the_same_update() {
    let media = crate::media();
    // The native 30582 lives 9.571..14.437 ms. Keep the existing practice
    // contact tick and the target's hit stop, not an extra lifetime after it.
    for v in 0..3 {
        for dir in [1, -1] {
            let mut s = Session::new(media.clone(), direct(v, dir, false)).unwrap();
            s.play_to(1150.5);
            let shot = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(30582))
                .unwrap();
            assert!(shot.hidden);
            assert_eq!(shot.anchor, Some(0));
            let origin = shot.track.origin;
            assert_eq!(origin.request.key, FLASH);
            assert_eq!(s.report().objects.last(), Some(&(1150.5, 30582)));
            assert!(s.report().hits.is_empty());
            s.play_to(1170.);
            let target = &s.world().targets()[0];
            let (at, source) = target.last_contact.unwrap();
            assert_eq!((at, source.key, source.variant), (1170., FLASH, v));
            assert_eq!(
                (target.state, target.since, target.freeze),
                ("impact", at, 10.)
            );
            assert!(target.statuses.contains_key("immobile"));
            let order: Vec<_> = s
                .events()
                .iter()
                .filter(|e| e.cast == origin.cast && e.time == at)
                .filter_map(|e| match &e.kind {
                    EventKind::Accept { target } if e.entity == origin.entity && target == "1" => {
                        Some("accept")
                    }
                    EventKind::Write { key, target, .. }
                        if e.entity == origin.entity && key == "attack" && target == "1" =>
                    {
                        Some("write")
                    }
                    EventKind::Voice { .. } if e.entity == origin.entity => Some("voice"),
                    EventKind::Status {
                        name: "darkFlame", ..
                    } if e.entity == origin.entity => Some("mark"),
                    EventKind::Register {
                        object: 109137648, ..
                    } if e.skill == KALLA => Some("kalla"),
                    EventKind::Remove { object: 30582 } if e.entity == origin.entity => {
                        Some("remove")
                    }
                    _ => None,
                })
                .collect();
            let mut expected = vec!["accept", "write", "voice"];
            if v == 1 {
                expected.extend(["mark", "kalla"]);
            }
            expected.push("remove");
            assert_eq!(order, expected, "{v}/{dir}");
            assert!(
                !s.world()
                    .objects()
                    .iter()
                    .any(|o| o.track.origin.entity == origin.entity)
            );
            s.play_to(7000.);
            assert_eq!(projectile_removals(&s, FLASH), [at]);
            assert_eq!(
                s.report().hits.iter().filter(|h| h.2 == "attack").count(),
                1
            );
            assert!(s.report().removals.contains(&(1345.5, 20026)));
            assert!(s.report().removals.contains(&(3549., 109117183)));
        }
    }
}

#[test]
fn simultaneous_binds_keep_distinct_victims_and_only_the_survivor_gets_flame() {
    let media = crate::media();
    let mut sc = direct(1, 1, false);
    sc.options["targets"] = json!([
        {"id":"fragile","x":713,"mode":"bag","hp":1},
        {"id":"immune","x":700,"mode":"immune"},
        {"id":"live","x":690,"mode":"lock"}
    ]);
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(1150.5);
    let shots: Vec<_> = s
        .world()
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(30582))
        .map(|o| (o.track.origin.entity, o.anchor.unwrap()))
        .collect();
    assert_eq!(shots.len(), 2);
    assert_ne!(shots[0].0, shots[1].0);
    assert_eq!((shots[0].1, shots[1].1), (0, 2));
    s.play_to(1170.);
    assert_eq!(s.world().targets()[0].state, "dead");
    assert!(s.world().targets()[1].last_contact.is_none());
    assert!(s.world().targets()[2].statuses.contains_key("darkFlame"));
    let fire: Vec<_> = s
        .world()
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(109137648))
        .map(|o| o.anchor)
        .collect();
    assert_eq!(fire, [Some(2)]);
    s.play_to(7000.);
    for (entity, target) in shots {
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter(|e| e.entity == entity)
            .filter_map(|e| match &e.kind {
                EventKind::Write { target, .. } => Some(target.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(writes, [s.world().targets()[target].id.as_str()]);
    }
    assert_eq!(s.report().hits.len(), 7);
    assert_eq!(projectile_removals(&s, FLASH), [1170., 1170.]);
    assert_eq!(projectile_removals(&s, KALLA).len(), 5);
    assert!(s.world().objects().is_empty());
}

#[test]
fn a_target_killed_before_the_explosion_does_not_trigger_a_hit_or_transfer_the_lock() {
    let media = crate::media();
    let mut sc = direct(1, 1, false);
    sc.options["targets"] = json!([
        {"id":"bound","x":713,"mode":"bag","hp":1},
        {"id":"other","x":1400,"mode":"lock"}
    ]);
    // Practice only: move the bound bag to the new facing after the dash.
    let mut moved = Input::new(682.5, "target", true);
    moved.params = json!({"id":"bound","x":1083,"y":255});
    sc.inputs.push(moved);
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(682.5);
    assert_eq!(s.report().contacts, [(126.75, "bound".into())]);
    assert!(s.press_skill(UPPER, 0));
    s.input("A", false);
    s.play_to(1131.);
    assert_eq!(s.world().targets()[0].hp, 0);
    s.play_to(1170.);
    assert!(
        s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(30582)
                && o.track.request().key == FLASH
                && o.anchor == Some(0)
                && o.track.count == 0)
    );
    s.play_to(3900.);
    let r = s.report();
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.hits[0].1, "bound");
    assert!(s.world().targets()[1].last_contact.is_none());
    assert!(!r.objects.iter().any(|o| o.1 == 109137648));
    assert_eq!(projectile_removals(&s, FLASH).len(), 1);
    assert!(s.world().objects().is_empty());
}

#[test]
fn a_following_cast_survives_and_reset_clears_pending_binds_and_flames() {
    let media = crate::media();
    for reset_before_hit in [true, false] {
        let mut s = Session::new(media.clone(), direct(1, 1, false)).unwrap();
        s.play_to(1150.5);
        assert!(
            s.world()
                .objects()
                .iter()
                .any(|o| o.track.object == Some(30582))
        );
        if !reset_before_hit {
            s.play_to(1170.);
            assert!(s.press_skill(UPPER, 0));
            s.input("A", false);
            s.advance(156.);
            assert_eq!(s.world().active().unwrap().skill(), UPPER.id);
            let r = s.report();
            assert_eq!(r.begin, [(0., 60), (1170., UPPER.id)]);
            assert_eq!(r.costs.len(), 2);
            assert_eq!(r.hits, [(1170., "1".into(), "attack".into(), 0)]);
            assert!(
                s.world()
                    .objects()
                    .iter()
                    .any(|o| o.track.object == Some(109137648))
            );
        }
        s.reset();
        s.advance(7000.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(s.world().active().is_none() && s.world().ready_at(FLASH.id).is_none());
        let r = s.report();
        assert!(r.hits.is_empty() && r.contacts.is_empty() && r.removals.is_empty());
    }
}
