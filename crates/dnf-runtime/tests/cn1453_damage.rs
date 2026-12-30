use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::sync::{Arc, LazyLock};

#[path = "cn1453_damage/armor.rs"]
mod armor;
#[path = "cn1453_damage/cannon.rs"]
mod cannon;
#[path = "cn1453_damage/entry.rs"]
mod entry;
#[path = "cn1453_damage/intensions.rs"]
mod intensions;
#[path = "cn1453_damage/panel.rs"]
mod panel;
#[path = "cn1453_damage/skasa.rs"]
mod skasa;

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn scene(id: u32, variant: u32) -> Scenario {
    Scenario::new(SkillKey::new(14, 5, id), variant).unwrap()
}

fn start(scene: Scenario) -> Session {
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

#[test]
fn cast_and_shortcut_keep_configured_levels_and_charge_their_actual_mp() {
    let mut scene = scene(304, 0);
    scene.options["level"] = 1.into();
    scene.options["passives"] = json!({"285":0, "303":70, "305":0});
    let mut s = start(scene);
    let k = s.scene().key;
    let mp = s.world().actor().mp;
    s.play_to(1600.);
    // Disabling Tension leaves the 7142 equipment rate in place.
    let first = 205 * 105 / 100;
    assert_eq!(s.world().actor().mp, mp - first);
    assert!(s.report().refused.is_empty());
    assert!(!s.press_skill(k.profession().skill(305), 0));
    assert_eq!(s.report().refused.last().unwrap().1, "level");
    assert_eq!(s.world().cooldown(305), 0.);
    s.input("A", false);
    assert!(s.press_skill(k.profession().skill(303), 2));
    assert_eq!(s.world().actor().mp, mp - first - 1317 * 105 / 100);
    let casts: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Begin { level, variant, .. } => Some((e.skill.id, level, variant)),
            _ => None,
        })
        .collect();
    assert_eq!(casts, [(304, 1, 0), (303, 70, 2)]);
    s.reset();
    assert!(s.select(k, 1));
    assert_eq!(s.world().selection().level, 1);
    assert_eq!(s.world().actor().mp, mp);
    assert_eq!(s.world().actor().passives[&303], 70);
}

#[test]
fn invalid_levels_cannot_start_a_cast_or_charge_resources() {
    for invalid in [-1, 4_294_967_307_i64] {
        let mut scene = scene(315, 0);
        scene.options["level"] = invalid.into();
        assert!(Session::new(Arc::clone(&MEDIA), scene.clone()).is_err());
        scene.options["level"] = 1.into();
        scene.options["passives"] = json!({"303": invalid});
        assert!(Session::new(Arc::clone(&MEDIA), scene).is_err());
    }
    for level in [0, 51] {
        let mut scene = scene(315, 0);
        scene.options["level"] = level.into();
        let mut s = start(scene);
        let actor = s.world().actor();
        let resources = (actor.mp, actor.cubes);
        s.play_to(1700.);
        let report = s.report();
        assert_eq!(report.refused, [(0., "level".to_string())]);
        assert!(report.begin.is_empty() && report.costs.is_empty() && report.objects.is_empty());
        let actor = s.world().actor();
        assert_eq!(resources, (actor.mp, actor.cubes));
        assert_eq!(s.world().cooldown(315), 0.);
    }
}

fn controlled(id: u32, variant: u32) -> Scenario {
    let mut s = scene(id, variant);
    // Isolate attack percentages from the 7142 opening buff.
    s.options["prepared"] = false.into();
    s.options["level"] = 1.into();
    s.options["passives"] = json!({"284":0, "285":0, "296":0, "306":0, "310":0, "314":0});
    s.options["criticalChance"] = 0.into();
    s.options["stats"] = json!({
        "base":0., "physical":100., "strength":0., "divisor":250.,
        "variation":0., "reduction":0., "targetFactor":1.,
        "secondary":0.25, "finalFactor":1.
    });
    s
}

fn play(s: Scenario) -> Session {
    let until = s.until;
    let mut session = start(s);
    session.play_to(until);
    assert!(session.report().refused.is_empty());
    assert!(session.report().missing.is_empty());
    session
}

// Read the percentage at the boundary with shared physical settlement.
// Net HP alone hides mistakes in both the locked and the minimum-damage bag.
fn strikes(s: &Session) -> Vec<(f64, u64, &str, i64)> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                key, damage_input, ..
            } = &e.kind
            else {
                return None;
            };
            let input = damage_input.expect("accepted damage must have a formula");
            assert!(input.power.is_none() && !input.light);
            Some((e.time, e.entity, key.as_str(), input.attack + 100))
        })
        .collect()
}

#[test]
fn combination_uses_independent_physical_percentages_and_target_defence() {
    let mut s = controlled(304, 2);
    let mut base = s.options["targets"][0].clone();
    base["mode"] = "bag".into();
    base["id"] = "normal".into();
    let mut armoured = base.clone();
    armoured["id"] = "armoured".into();
    armoured["defence"] = 0.5.into();
    let mut immune = base.clone();
    immune["id"] = "immune".into();
    immune["mode"] = "immune".into();
    let mut locked = base.clone();
    locked["id"] = "lock".into();
    locked["mode"] = "lock".into();
    s.options["targets"] = json!([base, armoured, immune, locked]);
    let session = play(s);
    let mut rows = vec![];
    for e in session.events() {
        if let EventKind::Write {
            target,
            key,
            before,
            after,
            net,
            amount,
            damage_input,
            critical,
            ..
        } = &e.kind
        {
            // At 100 physical attack, 9083% lands just below 9083 in f32.
            // The normal and secondary lanes truncate independently.
            let (pct, normal, half) = match key.as_str() {
                "attack1" => (9083, 11352, 5676),
                "attack2" => (13625, 17031, 8515),
                "attack3" => (22709, 28386, 14192),
                _ => panic!("unexpected key {key}"),
            };
            assert_eq!(damage_input.unwrap().attack + 100, pct);
            assert!(!critical);
            assert_eq!(*amount, if target == "armoured" { half } else { normal });
            assert_eq!(*net, if target == "lock" { 0 } else { *amount });
            assert_eq!(before - after, *net);
            rows.push(target.as_str());
        }
    }
    assert_eq!(rows, ["normal", "armoured", "lock"].repeat(3));
    let hp: Vec<_> = session
        .world()
        .targets()
        .iter()
        .map(|t| t.start_hp - t.hp)
        .collect();
    assert_eq!(hp, [56769, 28383, 0, 0]);
}

#[test]
fn multi_hit_dash_damage_follows_the_target_after_one_contact() {
    for variant in 0..=2 {
        let session = play(controlled(303, variant));
        let hits = strikes(&session);
        assert_eq!(
            hits.len(),
            if variant == 1 { 4 } else { 5 },
            "{variant} {hits:?}"
        );
        assert_eq!(
            session.report().contacts.len(),
            if variant == 1 { 1 } else { 2 }
        );
        let dash: Vec<_> = hits.iter().filter(|h| h.2 == "attack1").collect();
        assert_eq!(dash.len(), 4);
        for (n, h) in dash.iter().enumerate() {
            assert_eq!(h.1, 0);
            assert_eq!(h.3, if variant == 1 { 11379 } else { 4551 });
            assert!((h.0 - dash[0].0 - n as f64 * 80.).abs() <= 10.);
        }
        if variant != 1 {
            assert!(hits.iter().any(|h| h.2 == "attack2" && h.3 == 27311));
        }
    }
}

#[test]
fn independent_objects_preserve_owner_and_hit_divisors() {
    for (id, variant, sequence) in [
        (312, 2, vec![("attack3", 1, 190597)]),
        (315, 0, vec![("attack", 3, 90538)]),
        (
            316,
            0,
            vec![
                ("attack1", 5, 1760),
                ("attack2", 1, 616268),
                ("attack3", 5, 51062),
            ],
        ),
    ] {
        let session = play(controlled(id, variant));
        let hits = strikes(&session);
        let mut offset = 0;
        let mut last = 0;
        for (key, n, percentage) in sequence {
            let entity = hits[offset].1;
            assert!(entity > 0 && entity != last, "{id} {hits:?}");
            for (_, owner, actual_key, actual_pct) in &hits[offset..offset + n] {
                assert_eq!(
                    (*owner, *actual_key, *actual_pct),
                    (entity, key, percentage)
                );
            }
            offset += n;
            last = entity;
        }
        assert_eq!(hits.len(), offset);
    }
}

#[test]
fn wind_and_punch_share_one_target_list_per_hurricane() {
    for (distance, keys) in [
        (100, ["attack1", "attack2", "attack3"]),
        (360, ["attack4", "attack5", "attack6"]),
    ] {
        let mut s = controlled(302, 2);
        s.options["targets"] = json!([{"dx":distance, "mode":"lock"}]);
        let session = play(s);
        let hits = strikes(&session);
        assert_eq!(session.report().contacts.len(), 3, "{distance}");
        assert_eq!(hits.len(), 9);
        for (index, train) in hits.chunks_exact(3).enumerate() {
            for (n, &(time, entity, key, pct)) in train.iter().enumerate() {
                assert_ne!(entity, 0);
                assert_eq!(entity, train[0].1);
                assert_eq!(key, keys[index], "{distance} {hits:?}");
                assert_eq!(pct, [2758, 2758, 3678][index]);
                assert!((time - train[0].0 - n as f64 * 10.).abs() <= 10.);
            }
        }
    }
    let mut s = controlled(302, 2);
    s.options["targets"] = json!([{"dx":600}]);
    let session = play(s);
    assert!(session.report().contacts.is_empty() && strikes(&session).is_empty());
}

#[test]
fn attacks_per_charge_and_aggregate_slam_use_only_the_selected_weights() {
    for (id, variant, expected) in [
        (302, 0, [vec![1379; 7], vec![17930]].concat()),
        (302, 1, vec![1379, 1379, 1379, 9654]),
        (304, 0, vec![9083, 13625, 22709]),
        (304, 1, vec![9083, 13625, 22709]),
        (305, 0, vec![118717]),
        (305, 1, vec![118717]),
        (308, 0, [vec![4891; 10], vec![32613]].concat()),
        (308, 1, [vec![4891; 10], vec![32613]].concat()),
        (309, 0, vec![63303, 94955]),
        (309, 1, vec![158259]),
        (309, 2, vec![79129]),
        (311, 0, vec![35759, 53639, 89398]),
        (311, 1, vec![53639, 125157]),
        (312, 0, vec![19059, 9529, 162007]),
    ] {
        let s = play(controlled(id, variant));
        let percentages: Vec<_> = strikes(&s).iter().map(|hit| hit.3).collect();
        assert_eq!(percentages, expected, "{id}/VP{variant}");
    }
}

#[test]
fn buffered_and_later_vp2_shortcuts_select_the_next_damage_key() {
    for (id, parts) in [(308, 2), (311, 3)] {
        for queued in [true, false] {
            let mut s = start(controlled(id, 2));
            s.play_to(if queued { 150. } else { 1200. });
            let key = s.scene().key;
            for _ in 1..parts {
                assert!(s.press_skill(key, 2));
                s.input("A", false);
                s.advance(if queued { 400. } else { 1200. });
            }
            s.advance(1800.);
            let parts: Vec<_> = strikes(&s).into_iter().map(|h| (h.2, h.3)).collect();
            let expected = if id == 308 {
                [vec![("vpAttack1", 8153); 5], vec![("vpAttack2", 8153); 5]].concat()
            } else {
                vec![("attack1", 35759), ("attack2", 53639), ("attack3", 89398)]
            };
            assert_eq!(parts, expected, "{id} queued={queued}");
        }
    }
}

#[test]
fn skill_level_passives_and_body_spirit_apply_once_and_reset_cleanly() {
    let first = |s: &Session| strikes(s).first().unwrap().3;
    let mut s = controlled(305, 0);
    s.options["level"] = 70.into();
    assert_eq!(first(&play(s)), 118717 * 8);
    let mut s = controlled(305, 0);
    for (id, level, increase) in [(284, 10, 15), (306, 23, 48), (310, 14, 50), (314, 7, 32)] {
        let mut single = controlled(305, 0);
        single.options["passives"][id.to_string()] = level.into();
        assert_eq!(first(&play(single)), 118717 * (100 + increase) / 100);
        s.options["passives"][id.to_string()] = level.into();
    }
    let base = 118717.0_f32 * (1.15_f64 * 1.48 * 1.50 * 1.32) as f32;
    assert_eq!(first(&play(s)), base as i64);

    let mut buff = controlled(299, 0);
    buff.options["level"] = 10.into();
    buff.options["passives"]["305"] = 1.into();
    let mut s = play(buff);
    assert!(strikes(&s).is_empty());
    assert!(s.world().has("bodySpiritBecomeOne"));
    assert!(s.press_skill(SkillKey::new(14, 5, 305), 0));
    s.advance(2000.);
    assert_eq!(first(&s), 118717 * 140 / 100);
    s.reset();
    assert!(!s.world().has("bodySpiritBecomeOne"));
    assert!(strikes(&s).is_empty());
}

#[test]
fn intensions_affect_the_equipped_skill_independently_of_vp_and_selection() {
    for (option, pct, ms) in [
        (0, 118717, 50000.),
        (1, 184011, 50000.),
        (2, 163829, 42500.),
        (3, 197070, 55000.),
    ] {
        let mut scene = controlled(305, 1);
        scene.options["intension"] = option.into();
        let s = play(scene);
        assert_eq!(strikes(&s)[0].3, pct);
        assert!((s.world().cooldown(305) + s.world().now() - ms).abs() <= 10.);
    }
    // The last two dash ticks outlive the current selection. The new
    // shortcut must use its own ordinary damage and cooldown.
    let mut scene = controlled(303, 1);
    scene.options["intension"] = 2.into();
    scene.options["passives"]["305"] = 1.into();
    // The dash goes past the target without turning. Put it back in front
    // before using the forward-only tracking shortcut.
    let mut position = dnf_runtime::Input::new(600., "target", true);
    position.params = json!({"id":"1", "x":1050., "y":255.});
    scene.inputs.push(position);
    let mut s = start(scene);
    s.play_to(300.);
    let cannon = SkillKey::new(14, 5, 305);
    assert!(s.select(cannon, 1));
    s.play_to(800.);
    assert_eq!(
        strikes(&s).iter().map(|h| h.3).collect::<Vec<_>>(),
        [15704; 4]
    );
    assert!(s.press_skill(cannon, 1));
    s.advance(1700.);
    assert_eq!(strikes(&s).last().unwrap().3, 118717);
    assert_eq!(s.world().cooldown(305), 48300.);

    for (id, option) in [(316, 1), (305, 4), (305, -1)] {
        let mut scene = controlled(id, 0);
        scene.options["intension"] = option.into();
        assert!(Session::new(Arc::clone(&MEDIA), scene).is_err());
    }
}

#[test]
fn cannon_charges_an_available_mass_pistol_and_settles_it_once_per_target() {
    for (rank, extra) in [(0, 0), (1, 87766), (70, 702128)] {
        let mut s = controlled(305, 2);
        s.options["passives"]["300"] = rank.into();
        s.options["targets"] = json!([
            {"dx":100, "mode":"lock"}, {"dx":100, "mode":"lock"}, {"dx":100, "mode":"immune"}
        ]);
        let session = play(s);
        let hits: Vec<_> = session
            .events()
            .iter()
            .filter_map(|event| {
                if let EventKind::Write {
                    target,
                    damage_input,
                    ..
                } = &event.kind
                {
                    Some((
                        event.time,
                        event.cast,
                        event.skill.id,
                        target.as_str(),
                        damage_input.unwrap().attack + 100,
                    ))
                } else {
                    None
                }
            })
            .collect();
        // One dash acquires the target. The single shockwave hits both.
        assert_eq!(session.report().objects.len(), 1);
        assert_eq!(session.report().contacts.len(), 3);
        assert_eq!(hits.len(), if rank == 0 { 2 } else { 4 });
        for (i, target) in ["1", "2"].into_iter().enumerate() {
            let cannon = hits[i];
            assert_eq!((cannon.2, cannon.3, cannon.4), (305, target, 118717));
            if rank != 0 {
                let pistol = hits[i + 2];
                assert_eq!(
                    (pistol.1, pistol.2, pistol.3, pistol.4),
                    (cannon.1, 300, target, extra)
                );
                assert!(pistol.0 > cannon.0);
                assert!((pistol.0 - cannon.0 - 12.5).abs() <= 10.);
            }
        }
        let cooldown = session.world().cooldown(300);
        if rank == 0 {
            assert_eq!(cooldown, 0.);
        } else {
            assert_eq!(cooldown + session.world().now(), 50000.);
        }
    }
    let mut scene = controlled(305, 2);
    scene.options["passives"]["285"] = 1.into();
    let s = play(scene);
    assert_eq!(s.world().var("infighterTension"), 714. + 595.);
}

#[test]
fn vp_loadout_is_profession_scoped_and_does_not_restart_the_cast() {
    let mut scene = controlled(304, 2);
    scene.options["variants"] = json!({"304":1, "309":2});
    let mut s = start(scene.clone());
    let current = |s: &Session| {
        let map = &s.world().actor().variants;
        assert_eq!(map.len(), 8);
        (map[&304], map[&309])
    };
    assert_eq!(current(&s), (2, 2));
    s.play_to(100.);
    let (now, cd) = (s.world().now(), s.world().cooldown(304));
    let crush = SkillKey::new(14, 5, 309);
    assert!(
        s.configure_variants([(crush, 1), (SkillKey::new(0, 5, 304), 2)])
            .is_err()
    );
    assert_eq!(current(&s), (2, 2));
    s.configure_variants([(crush, 1)]).unwrap();
    assert_eq!(current(&s), (0, 1));
    assert_eq!(s.world().active().unwrap().variant(), 2);
    assert_eq!((s.world().now(), s.world().cooldown(304)), (now, cd));
    s.reset();
    assert_eq!(current(&s), (2, 2));
    assert!(s.select(crush, 0));
    assert_eq!(current(&s), (2, 0));
    for variants in [
        json!({"309":3}),
        json!({"299":1}),
        json!({"289":1}),
        json!({"304":-1}),
    ] {
        scene.options["variants"] = variants;
        assert!(Session::new(Arc::clone(&MEDIA), scene.clone()).is_err());
    }
}

#[test]
fn uppercut_uses_basic_training_on_real_attack_contacts() {
    for (level, pct) in [(1, 282), (20, 1136)] {
        let mut s = controlled(287, 0);
        s.options["level"] = level.into();
        s.options["passives"]["174"] = 1.into();
        let session = play(s);
        let hits = strikes(&session);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].2, hits[0].3), ("attack", pct));
    }
}

#[test]
fn equipped_vp_bonuses_are_scoped_to_the_related_skill_even_on_an_independent_cast() {
    for (id, owner, normal, reduced) in [(294, 304, 12628, 10519), (297, 309, 21909, 15643)] {
        let mut scene = controlled(id, 0);
        for variant in 0..=2 {
            scene.options["variants"] = json!({(owner.to_string()):variant});
            let s = play(scene.clone());
            let actual = strikes(&s);
            assert_eq!(actual.len(), 1, "{id}/{variant}");
            assert_eq!(actual[0].3, if variant == 2 { reduced } else { normal });
        }
        scene.options["variants"] = json!({"305":2});
        assert_eq!(strikes(&play(scene))[0].3, normal);
    }
}

#[test]
fn buffered_combination_pays_one_separate_straight_at_the_follow_up_contact() {
    for (id, own, at) in [
        (294, vec![10519], 0),
        (298, vec![3614; 4], 0),
        (301, vec![3806, 5709, 9516], 2),
    ] {
        let mut scene = controlled(304, 2);
        scene.options["passives"][id.to_string()] = 1.into();
        let mut s = start(scene);
        s.play_to(100.);
        assert!(s.press_skill(SkillKey::new(14, 5, id), 0));
        s.input("A", false);
        s.play_to(2500.);
        let impacts: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| {
                if let EventKind::Write { damage_input, .. } = e.kind {
                    Some((e.skill.id, damage_input.unwrap().attack + 100, e.time))
                } else {
                    None
                }
            })
            .collect();
        let mut expected = vec![(304, 9083), (304, 13625)];
        expected.extend(own.into_iter().map(|pct| (id, pct)));
        expected.insert(3 + at, (304, 22709));
        assert!(
            impacts
                .iter()
                .map(|&(owner, pct, _)| (owner, pct))
                .eq(expected),
            "{id} {impacts:?}"
        );
        let delta = impacts[3 + at].2 - impacts[2 + at].2;
        assert!((0.0..=10.0).contains(&delta), "{id} {impacts:?}");
    }
    // No learned follow-up: retain the normal third punch.
    let mut scene = controlled(304, 2);
    scene.options["passives"]["294"] = 0.into();
    let mut s = start(scene);
    s.play_to(100.);
    assert!(!s.press_skill(SkillKey::new(14, 5, 294), 0));
    s.play_to(2300.);
    assert_eq!(
        strikes(&s).iter().map(|h| h.3).collect::<Vec<_>>(),
        [9083, 13625, 22709]
    );
}

#[test]
fn brutal_combination_checks_release_on_entry_and_grabbability_per_target() {
    let key = SkillKey::new(14, 5, 311);
    // 310 starts at 30 and recovers 2 per second. The first +2.38 of
    // 311 VP1 can cap the gauge on hit. It cannot convert its own opening.
    for (delay, initial, hold) in [(34010., 9800., false), (35010., 10000., true)] {
        let mut scene = controlled(311, 1);
        scene.inputs.clear();
        scene.options["passives"]["285"] = 1.into();
        scene.options["passives"]["310"] = 1.into();
        scene.options["targets"] = json!([
            {"id":"mobile", "dx":100, "mode":"mobile"},
            {"id":"armor", "dx":100, "mode":"armor"},
            {"id":"fixed", "dx":100, "mode":"lock"},
            {"id":"immune", "dx":100, "mode":"immune"},
            {"id":"rigid", "dx":100, "mode":"ungrabbable"},
            {"id":"control", "dx":100, "mode":"mobile", "controlImmune":true}
        ]);
        let mut s = start(scene);
        s.advance(delay);
        assert_eq!(s.world().var("infighterTension"), initial);
        assert_eq!(s.world().flag("infighterAggressive"), hold);
        assert!(s.press_skill(key, 1));
        s.advance(350.);
        assert!(s.world().flag("infighterAggressive"));
        let contacts: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write { target, key, .. } => {
                    assert_eq!(key, "attack2");
                    Some(target.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(contacts, ["mobile", "armor", "fixed", "rigid", "control"]);
        let holds: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Status {
                    target,
                    name: "overpower",
                    ..
                } => Some(target.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            holds,
            if hold {
                vec!["mobile", "armor"]
            } else {
                vec![]
            },
            "delay {delay}"
        );
    }
}

#[test]
fn strength_training_crit_and_defence_reach_the_same_hp_write_and_do_not_reduce_locked_hp() {
    // 305 rank 1 supplies 118717%. The trial has separate main and 25%
    // secondary lanes. Each truncates before summation, including odd
    // defence splits: 47486 + 11871 = 59357, not 118716 / 2.
    for (training, strength, crit, normal, reduced) in [
        (0, 0, false, 118716, 59357),
        (10, 0, false, 148395, 74197),
        (0, 250, false, 237433, 118716),
        (0, 0, true, 178075, 89037),
        (10, 250, true, 445187, 222593),
    ] {
        let mut sc = controlled(305, 0);
        sc.options["passives"]["296"] = training.into();
        sc.options["stats"]["base"] = 20.into();
        sc.options["stats"]["physical"] = 60.into();
        sc.options["stats"]["strength"] = strength.into();
        sc.options["stats"]["critMultiplier"] = 1.into();
        sc.options["criticalChance"] = u32::from(crit).into();
        sc.options["targets"] = json!([
            {"id":"base", "dx":100, "hp":500000},
            {"id":"protected", "dx":100, "hp":500000, "defence":0.5},
            {"id":"lock", "dx":100, "hp":500000, "mode":"lock"},
            {"id":"lethal", "dx":100, "hp":5},
            {"id":"immune", "dx":100, "hp":500000, "mode":"immune"}
        ]);
        let s = play(sc);
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| {
                let EventKind::Write {
                    target,
                    before,
                    after,
                    amount,
                    net,
                    critical,
                    ..
                } = &e.kind
                else {
                    return None;
                };
                assert_eq!(*critical, crit);
                assert_eq!(before - after, *net);
                Some((target.as_str(), *amount, *net))
            })
            .collect();
        assert_eq!(
            writes,
            [
                ("base", normal, normal),
                ("protected", reduced, reduced),
                ("lock", normal, 0),
                ("lethal", normal, 5)
            ]
        );
        let targets = s.world().targets();
        assert_eq!(
            targets.iter().map(|t| t.hp).collect::<Vec<_>>(),
            [500000 - normal, 500000 - reduced, 500000, 0, 500000]
        );
        assert_eq!(targets[3].state, "dead");
    }
}

fn brutal_hits(vp: u32, charged: bool, dx: i32, dy: i32) -> Vec<i64> {
    impact_weights(311, vp, charged, dx, dy)
}

fn impact_weights(id: u32, vp: u32, charged: bool, dx: i32, dy: i32) -> Vec<i64> {
    let mut scene = controlled(id, vp);
    scene.inputs.clear();
    scene.options["passives"]["285"] = 1.into();
    scene.options["passives"]["315"] = 1.into();
    scene.options["targets"] = json!([{"dx": dx,"dy": dy,"mode":"lock"}]);
    let key = scene.key;
    let mut s = start(scene);
    if charged {
        assert!(s.press_skill(key.profession().skill(315), 0));
        s.advance(4100.);
        assert!(s.world().flag("infighterAggressive"));
        assert!(s.world().active().is_none());
    }
    assert!(s.press_skill(key, vp));
    s.advance(1800.);
    assert!(s.report().refused.is_empty());
    assert!(s.report().missing.is_empty());
    s.events()
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Write {
                damage_input: Some(d),
                ..
            } if e.skill == key => Some(d.attack + 100),
            _ => None,
        })
        .collect()
}

#[test]
fn released_and_ordinary_brutal_combination_preserve_weights_and_opening_ranges() {
    // Static range 100 + 30 on VP1 applies once. The default bag begins
    // 53 units before its centre in X and 18 in Y. Check both sides of
    // the resulting reach on each branch, not merely the point at dx=100.
    let regular = [35759, 53639, 89398];
    let skip = [53639, 125157];
    assert_eq!(brutal_hits(0, false, 292, 0), regular);
    // syncBodyX advances only the second punch by 60. Its first
    // contact can occur on that later frame, never twice on one bag.
    assert_eq!(brutal_hits(0, false, 294, 0), [53639]);
    assert_eq!(brutal_hits(0, false, 352, 0), [53639]);
    assert!(brutal_hits(0, false, 354, 0).is_empty());
    assert_eq!(brutal_hits(0, true, 400, 0), regular);
    assert_eq!(brutal_hits(0, true, 514, 0), [53639, 89398]);
    assert_eq!(brutal_hits(0, true, 584, 0), [53639, 89398]);
    assert_eq!(brutal_hits(0, true, 624, 0), [53639]);
    assert!(brutal_hits(0, true, 644, 0).is_empty());
    assert_eq!(brutal_hits(1, false, 364, 0), skip);
    assert_eq!(brutal_hits(1, false, 366, 0), [53639]);
    assert_eq!(brutal_hits(1, false, 424, 0), [53639]);
    assert!(brutal_hits(1, false, 426, 0).is_empty());
    assert_eq!(brutal_hits(1, false, 100, 69), skip);
    assert!(brutal_hits(1, false, 100, 71).is_empty());
    assert_eq!(brutal_hits(1, true, 455, 0), skip);
    assert_eq!(brutal_hits(1, true, 457, 0), skip);
    assert_eq!(brutal_hits(1, true, 515, 0), skip);
    assert_eq!(brutal_hits(1, true, 517, 0), [125157]);
    assert_eq!(brutal_hits(2, true, 100, 0), [35759]);
}

#[test]
fn fatal_impact_uses_three_physical_writes_on_the_first_two_selectors() {
    for (vp, times) in [
        (0, [114.760, 260.481, 607.148]),
        (1, [111.556, 263.266, 613.081]),
    ] {
        let bare = play(controlled(312, vp));
        let mut preset = controlled(312, vp);
        preset.options["prepared"] = true.into();
        let prepared = play(preset);
        let parts = [
            ("attack1", 19059, 0.10_f32),
            ("attack2", 9529, 0.05),
            ("attack3", 162007, 0.85),
        ];
        for (active, session) in [(false, &bare), (true, &prepared)] {
            let hits = strikes(session);
            assert_eq!(hits.len(), 3, "VP{vp} {hits:?}");
            for ((time, entity, key, value), (at, (name, weight, share))) in
                hits.into_iter().zip(times.into_iter().zip(parts))
            {
                if active {
                    // 7142 has 299 and the first-column 312 breakthrough.
                    let scaled = (190597.0_f32 * share * 1.4 * 1.55) as i64;
                    assert_eq!((entity, key, value), (0, name, scaled));
                    assert!((time - at).abs() <= 10., "VP{vp} {key} at {time} vs {at}");
                } else {
                    assert_eq!((entity, key, value), (0, name, weight));
                }
            }
        }
        assert_eq!(impact_weights(312, vp, true, 100, 0), [19059, 9529, 162007]);
    }
}

#[test]
fn fatal_impact_vp2_never_borrows_a_dummy_or_unrelated_object_to_deal_damage() {
    use dnf_sim::rule::Rules;
    use dnf_skills::registry::REGISTRY;
    let session = start(controlled(312, 2));
    let w = session.world();
    let r = w.selection();
    for (id, accepted) in [
        (None, false),
        (Some(109137636), true),
        (Some(109137637), true),
        (Some(109137635), false),
        (Some(109128449), false),
    ] {
        let resolved = REGISTRY.damage_input_from(w, r, "attack3", 0., id);
        assert_eq!(resolved.map(|d| d.attack + 100), accepted.then_some(190597));
        assert!(
            REGISTRY
                .damage_input_from(w, r, "attack1", 0., id)
                .is_none()
        );
    }
}

#[test]
fn crush_and_fatal_impact_apply_the_vp2_range_increase_only_once() {
    // Violent Crush ends at local X=235*1.30. Fatal Impact's object
    // originates 24 ahead and extends 270 or 300 before the 30% bonus.
    // Edge contact is inclusive; the bag projects 53 units towards us.
    assert_eq!(impact_weights(309, 2, false, 358, 0), [79129]);
    assert!(impact_weights(309, 2, false, 359, 0).is_empty());
    for (released, edge) in [(false, 428), (true, 467)] {
        assert_eq!(impact_weights(312, 2, released, edge, 0), [190597]);
        assert!(impact_weights(312, 2, released, edge + 1, 0).is_empty());
    }
}
