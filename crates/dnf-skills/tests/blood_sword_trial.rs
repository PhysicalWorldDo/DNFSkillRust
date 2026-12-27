use dnf_core::Tick;
use dnf_script::{BlendMode, ScriptSet};
use dnf_sim::{Entity, SimEvent, SimEventKind, ticks_to_ms};
use dnf_skills::BloodSwordTrial;

fn scripts() -> ScriptSet {
    ScriptSet::embedded_scene().expect("embedded scene")
}

fn times(events: &[SimEvent], predicate: impl Fn(&SimEventKind) -> bool) -> Vec<f64> {
    events
        .iter()
        .filter(|event| predicate(&event.kind))
        .map(|event| ticks_to_ms(event.tick))
        .collect()
}

#[test]
fn normal_hit_timeline_matches_the_recorded_practice_milestones() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.run_until(Tick(4000));
    let events = trial.events();

    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::CastBegin { skill: 103 }
        )),
        vec![0.0]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Phase { path, .. } if path == "character/swordman/animation/bloodswordmake.ani"
        )),
        vec![0.0]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Phase { path, .. } if path == "character/swordman/animation/bloodswordcharge.ani"
        )),
        vec![195.0]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Phase { path, .. } if path == "character/swordman/animation/bloodswordexplosion.ani"
        )),
        vec![448.5]
    );

    assert_eq!(
        times(
            events,
            |kind| matches!(kind, SimEventKind::Sound { key, .. } if key == "BLOODSWORD_READY")
        ),
        vec![78.0]
    );
    assert_eq!(
        times(
            events,
            |kind| matches!(kind, SimEventKind::Sound { key, .. } if key == "SM_BOONGSAN")
        ),
        vec![390.0]
    );
    assert_eq!(
        times(
            events,
            |kind| matches!(kind, SimEventKind::Sound { key, .. } if key == "BLOODSWORD")
        ),
        vec![429.0]
    );
    assert_eq!(
        times(
            events,
            |kind| matches!(kind, SimEventKind::Sound { key, .. } if key == "P_BLOODR_FIRE")
        ),
        vec![468.0, 468.0]
    );

    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Hit { source: Entity::Actor, target: Entity::Target, key } if key == "attack"
        )),
        vec![429.0, 448.5]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::ObjectSpawn { object: 20066, .. }
        )),
        vec![429.0]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::ObjectFirstUpdate { object: 20066, .. }
        )),
        vec![468.0]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Hit {
                source: Entity::Object(20066),
                target: Entity::Target,
                ..
            }
        )),
        vec![468.0]
    );
    assert_eq!(
        times(events, |kind| matches!(kind, SimEventKind::CastEnd)),
        vec![858.0]
    );
    assert!(
        !trial.is_ended(),
        "the bleed ledger continues after the actor's CastEnd at 858ms"
    );
}

#[test]
fn normal_hit_writes_match_the_normalized_115us_practice_ledger() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.run_until(Tick(14_000)); // 7000 ms observation window
    let writes = times(trial.events(), |kind| {
        matches!(kind, SimEventKind::Write { .. })
    });
    assert_eq!(
        writes,
        vec![
            468.0, 507.0, 1014.0, 1501.5, 2008.5, 2515.5, 3003.0, 3510.0, 4017.0, 4504.5, 5011.5,
            5518.5, 6006.0, 6513.0
        ]
    );
    assert_eq!(trial.write_count(), 14);
    assert_eq!(trial.bleed_write_count(), 13);
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::Write { key, amount: 1, .. } if key == "attack"
        )),
        vec![468.0]
    );
    assert!(
        !trial.is_ended(),
        "the next 500ms due is still inside the 7429ms bleed lifetime"
    );

    trial.run_until(Tick(14_900));
    assert_eq!(trial.write_count(), 15);
    assert_eq!(trial.bleed_write_count(), 14);
    assert!(
        trial.is_ended(),
        "the bleed lifetime expires at 7429.5ms after the actor has ended"
    );
}

#[test]
fn normal_hit_glide_matches_the_115us_actor_and_object_positions() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.run_until(Tick(819)); // 409.5ms: first moved sample
    assert_eq!(trial.actor_x(), 13.0);
    trial.run_until(Tick(858)); // 429ms: contact, actor has moved 25px
    assert_eq!(trial.actor_x(), 25.0);
    assert_eq!(trial.object_origin_x(), Some(195.0));
    trial.run_until(Tick(936)); // 468ms: ExplosionPose slide has begun
    assert_eq!(trial.actor_x(), 33.0);
    trial.run_until(Tick(1716)); // 858ms: actor's final displacement
    assert_eq!(trial.actor_x(), 127.0);
    assert_eq!(trial.object_origin_x(), Some(195.0));
}

#[test]
fn far_target_does_not_contact_or_spawn_the_explosion_object() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 1000.0, 1).unwrap();
    // Stop before the no-hit F13 branch is implemented; this asserts the
    // geometry gate at the F6 contact opportunity.
    trial.run_until(Tick(900));
    let events = trial.events();
    assert!(times(events, |kind| matches!(kind, SimEventKind::Hit { .. })).is_empty());
    assert!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::ObjectSpawn { .. }
        ))
        .is_empty()
    );
}

#[test]
fn empty_f13_spawns_at_tick_origin_and_ends_after_the_object() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 2000.0, 1).unwrap();
    trial.run_until(Tick(1170)); // 585ms
    assert_eq!(trial.actor_x(), 100.0);
    assert_eq!(trial.object_origin_x(), Some(263.0));
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::ObjectSpawn { object: 20066, .. }
        )),
        vec![585.0]
    );
    trial.run_until(Tick(1209)); // 604.5ms
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::ObjectFirstUpdate { object: 20066, .. }
        )),
        vec![604.5]
    );
    trial.run_until(Tick(1521)); // 760.5ms
    assert_eq!(trial.actor_x(), 135.0);
    assert_eq!(
        times(trial.events(), |kind| matches!(kind, SimEventKind::CastEnd)),
        vec![760.5]
    );
    assert!(!trial.is_ended(), "the object still animates after CastEnd");
    trial.run_until(Tick(3237)); // 1618.5ms
    assert!(trial.is_ended());
    assert_eq!(trial.write_count(), 0);
    assert_eq!(trial.hit_count(), 0);
}

#[test]
fn fx_timeline_has_dust_on_both_paths_and_sword_explosion_only_on_contact() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.run_until(Tick(897)); // 448.5ms
    let effects: Vec<_> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            SimEventKind::EffectSpawn { path, .. } => Some((ticks_to_ms(event.tick), path.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].0, 195.0);
    assert!(effects[0].1.ends_with("/dust.ani"));
    assert_eq!(effects[1].0, 448.5);
    assert!(effects[1].1.ends_with("/bloodsword_swordexplosion01.ani"));
    assert!(trial.dust_view().is_some());
    assert!(trial.sword_fx_view().is_some());
    assert_eq!(trial.contact_actor_x(), Some(25.0));

    let mut empty = BloodSwordTrial::from_scripts(&scripts, 2000.0, 1).unwrap();
    empty.run_until(Tick(1200));
    assert_eq!(
        times(empty.events(), |kind| matches!(
            kind,
            SimEventKind::EffectSpawn { .. }
        )),
        vec![195.0]
    );
    assert!(empty.sword_fx_view().is_none());
    assert!(empty.dust_view().is_some());
}

#[test]
fn sound_cues_match_the_115us_voice_ledgers() {
    let scripts = scripts();
    let voices = |trial: &BloodSwordTrial| -> Vec<(f64, String)> {
        trial
            .events()
            .iter()
            .filter_map(|event| match &event.kind {
                SimEventKind::Sound { key, .. } => Some((ticks_to_ms(event.tick), key.clone())),
                _ => None,
            })
            .collect()
    };
    let mut normal = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    normal.run_until(Tick(4000));
    let normal_voices = voices(&normal);
    assert_eq!(normal_voices.len(), 9);
    assert_eq!(
        normal_voices.iter().map(|(ms, _)| *ms).collect::<Vec<_>>(),
        vec![78.0, 390.0, 429.0, 429.0, 429.0, 448.5, 468.0, 468.0, 468.0]
    );
    assert_eq!(
        normal_voices
            .iter()
            .map(|(_, key)| key.as_str())
            .collect::<Vec<_>>(),
        vec![
            "BLOODSWORD_READY",
            "SM_BOONGSAN",
            "BLOODSWORD",
            "SQUARESWDB",
            "SQUARESWDB_HIT",
            "SQUARESWDB_HIT",
            "P_BLOODR_FIRE",
            "P_BLOODR_FIRE",
            "FIRE_PILLAR_HIT",
        ]
    );

    let mut empty = BloodSwordTrial::from_scripts(&scripts, 2000.0, 1).unwrap();
    empty.run_until(Tick(3237));
    assert_eq!(
        voices(&empty),
        vec![
            (78.0, "BLOODSWORD_READY".to_string()),
            (390.0, "SM_BOONGSAN".to_string()),
            (429.0, "BLOODSWORD".to_string()),
            (429.0, "SQUARESWDB".to_string()),
            (604.5, "P_BLOODR_FIRE".to_string()),
            (604.5, "P_BLOODR_FIRE".to_string()),
        ]
    );
}

#[test]
fn als_add_layers_follow_the_actor_clock_and_lineardodge_is_additive() {
    let scripts = scripts();
    let dodge = scripts
        .motion("character/swordman/effect/animation/bloodsword/charge_dodge.ani")
        .expect("charge_dodge motion");
    assert_eq!(dodge.frames[0].blend, BlendMode::Additive);
    let names = |trial: &BloodSwordTrial| -> Vec<String> {
        trial
            .actor_layer_views()
            .into_iter()
            .map(|view| view.motion_id.rsplit('/').next().unwrap().to_string())
            .collect()
    };
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.run_until(Tick(380)); // 190ms, still Make
    assert_eq!(names(&trial), vec!["make.ani", "make_dodge.ani"]);
    trial.run_until(Tick(429)); // 214.5ms, Charge local 19.5ms
    assert_eq!(
        names(&trial),
        vec!["charge_body.ani", "charge.ani", "charge_dodge.ani"]
    );
    trial.run_until(Tick(897)); // 448.5ms, ExplosionPose local 0
    assert_eq!(names(&trial), vec!["charge_body.ani"]);
}

#[test]
fn explosion_object_has_29_als_layers_split_around_the_main_sprite() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.run_until(Tick(897)); // 448.5ms, object not updated yet
    assert!(trial.object_layer_views().is_empty());
    trial.run_until(Tick(936)); // 468ms, firstUpdate, local 0
    let views = trial.object_layer_views();
    assert_eq!(views.len(), 29);
    assert_eq!(views[0].0, -10001);
    assert!(views[1..].iter().all(|(layer_id, _)| *layer_id > 0));
    assert!(views[0].1.motion_id.ends_with("explosion_29.ani"));
    assert!(views[1].1.motion_id.ends_with("explosion_27.ani"));
}

#[test]
fn vp1_hit_explodes_at_f6_and_matches_the_115us_variant1_trace() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts_with_variant(&scripts, 100.0, 1, 1).unwrap();
    assert_eq!(trial.variant(), 1);
    assert_eq!(trial.object_scale(), 1.5);
    trial.run_until(Tick(897)); // 448.5ms
    assert_eq!(trial.actor_x(), 33.0);
    assert_eq!(trial.object_origin_x(), Some(195.0));
    assert_eq!(trial.cooldown_ready_at(), Tick(36_000));
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::Hit {
                source: Entity::Actor,
                ..
            }
        )),
        vec![429.0]
    );
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::Hit {
                source: Entity::Object(20066),
                ..
            }
        )),
        vec![448.5]
    );
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::Write {
                key,
                amount: 1,
                ..
            } if key == "attack"
        )),
        vec![448.5]
    );
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::EffectSpawn { .. }
        )),
        vec![195.0, 429.0]
    );
    let voices: Vec<_> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            SimEventKind::Sound { key, .. } => Some((ticks_to_ms(event.tick), key.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        voices,
        vec![
            (78.0, "BLOODSWORD_READY"),
            (390.0, "SM_BOONGSAN"),
            (429.0, "BLOODSWORD"),
            (448.5, "P_BLOODR_FIRE"),
            (448.5, "P_BLOODR_FIRE"),
            (448.5, "FIRE_PILLAR_HIT"),
        ]
    );
    trial.run_until(Tick(1677)); // 838.5ms
    assert_eq!(
        times(trial.events(), |kind| matches!(kind, SimEventKind::CastEnd)),
        vec![838.5]
    );
    assert_eq!(trial.actor_x(), 127.0);
    trial.run_until(Tick(14_900));
    assert_eq!(trial.write_count(), 15);
    assert_eq!(trial.bleed_write_count(), 14);
    assert!(trial.is_ended());
    assert_eq!(trial.cooldown_ready_at(), Tick(36_000));
}

#[test]
fn vp1_whiff_still_explodes_at_f6_without_hits_or_bleed() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts_with_variant(&scripts, 2000.0, 1, 1).unwrap();
    trial.run_until(Tick(858)); // 429ms
    assert_eq!(trial.actor_x(), 25.0);
    assert_eq!(trial.object_origin_x(), Some(195.0));
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::EffectSpawn { .. }
        )),
        vec![195.0, 429.0]
    );
    trial.run_until(Tick(897)); // 448.5ms
    assert_eq!(trial.actor_x(), 33.0);
    assert_eq!(trial.cooldown_ready_at(), Tick(36_000));
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::ObjectFirstUpdate { object: 20066, .. }
        )),
        vec![448.5]
    );
    assert_eq!(trial.hit_count(), 0);
    assert_eq!(trial.write_count(), 0);
    let voices: Vec<_> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            SimEventKind::Sound { key, .. } => Some((ticks_to_ms(event.tick), key.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        voices,
        vec![
            (78.0, "BLOODSWORD_READY"),
            (390.0, "SM_BOONGSAN"),
            (429.0, "BLOODSWORD"),
            (448.5, "P_BLOODR_FIRE"),
            (448.5, "P_BLOODR_FIRE"),
        ]
    );
    trial.run_until(Tick(1677)); // 838.5ms
    assert_eq!(trial.actor_x(), 127.0);
    assert_eq!(
        times(trial.events(), |kind| matches!(kind, SimEventKind::CastEnd)),
        vec![838.5]
    );
    trial.run_until(Tick(2925)); // 1462.5ms, object ended
    assert!(trial.is_ended());
    assert_eq!(trial.cooldown_ready_at(), Tick(8_925)); // 4462.5ms
    assert_eq!(trial.cooldown_remaining_ms(), 3000.0);
}

#[test]
fn vp2_hit_uses_enhanced_explosion_and_heals_on_object_contact() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts_with_variant(&scripts, 100.0, 1, 2).unwrap();
    assert_eq!(trial.variant(), 2);
    assert_eq!(trial.object_scale(), 1.2);
    assert_eq!(trial.actor_hp(), 9700.0);
    trial.run_until(Tick(897)); // 448.5ms
    assert_eq!(trial.actor_x(), 25.0);
    assert_eq!(trial.object_origin_x(), Some(195.0));
    trial.run_until(Tick(936)); // 468ms firstUpdate
    assert_eq!(trial.actor_x(), 33.0);
    let object = trial.object_view().expect("object view at 468ms");
    assert!(object.motion_id.ends_with("bsenhancedexplosion_16.ani"));
    assert_eq!(trial.actor_hp(), 9700.0);
    trial.run_until(Tick(1131)); // 565.5ms object contact
    assert_eq!(trial.actor_hp(), 10000.0);
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::Write { key, amount: 1, .. } if key == "attack"
        )),
        vec![565.5]
    );
    let voices: Vec<_> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            SimEventKind::Sound { key, .. } => Some((ticks_to_ms(event.tick), key.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        voices,
        vec![
            (78.0, "BLOODSWORD_READY"),
            (390.0, "SM_BOONGSAN"),
            (429.0, "BLOODSWORD"),
            (429.0, "SQUARESWDB"),
            (429.0, "SQUARESWDB_HIT"),
            (448.5, "SQUARESWDB_HIT"),
            (468.0, "BLOODSWORD_EXP_ITEM"),
            (565.5, "FIRE_PILLAR_HIT"),
        ]
    );
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::EffectSpawn { .. }
        )),
        vec![195.0, 448.5]
    );
    trial.run_until(Tick(14_900));
    assert_eq!(trial.write_count(), 15);
    assert_eq!(trial.bleed_write_count(), 14);
    assert_eq!(trial.actor_hp(), 10000.0);
    assert_eq!(
        times(trial.events(), |kind| matches!(kind, SimEventKind::CastEnd)),
        vec![858.0]
    );
    assert!(trial.is_ended());
}

#[test]
fn vp2_whiff_uses_the_enhanced_animation_and_keeps_the_hp_drain() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts_with_variant(&scripts, 2000.0, 1, 2).unwrap();
    assert_eq!(trial.actor_hp(), 9700.0);
    trial.run_until(Tick(1209)); // 604.5ms firstUpdate
    let object = trial.object_view().expect("object view at 604.5ms");
    assert!(object.motion_id.ends_with("bsenhancedexplosion_16.ani"));
    let voices: Vec<_> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            SimEventKind::Sound { key, .. } => Some((ticks_to_ms(event.tick), key.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        voices,
        vec![
            (78.0, "BLOODSWORD_READY"),
            (390.0, "SM_BOONGSAN"),
            (429.0, "BLOODSWORD"),
            (429.0, "SQUARESWDB"),
            (604.5, "BLOODSWORD_EXP_ITEM"),
        ]
    );
    assert_eq!(trial.hit_count(), 0);
    assert_eq!(trial.write_count(), 0);
    assert_eq!(trial.actor_hp(), 9700.0);
    trial.run_until(Tick(2613)); // 1306.5ms object ended
    assert!(trial.is_ended());
    assert_eq!(trial.actor_hp(), 9700.0);
}

#[test]
fn vp2_initial_hp_5000_matches_the_old_drain_and_heal_case() {
    let scripts = scripts();
    let mut hit =
        BloodSwordTrial::from_scripts_with_variant_hp(&scripts, 100.0, 1, 2, 5000.0).unwrap();
    assert_eq!(hit.actor_hp(), 4850.0);
    hit.run_until(Tick(1131)); // 565.5ms heal
    assert_eq!(hit.actor_hp(), 5850.0);

    let mut empty =
        BloodSwordTrial::from_scripts_with_variant_hp(&scripts, 2000.0, 1, 2, 5000.0).unwrap();
    assert_eq!(empty.actor_hp(), 4850.0);
    empty.run_until(Tick(2613));
    assert_eq!(empty.actor_hp(), 4850.0);
}

#[test]
fn left_facing_mirrors_both_thrust_and_object_attack_boxes() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, -100.0, -1).unwrap();
    trial.run_until(Tick(4000));
    let events = trial.events();
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Hit {
                source: Entity::Actor,
                ..
            }
        )),
        vec![429.0, 448.5]
    );
    assert_eq!(
        times(events, |kind| matches!(
            kind,
            SimEventKind::Hit {
                source: Entity::Object(20066),
                ..
            }
        )),
        vec![468.0]
    );
    assert_eq!(trial.actor_x(), -127.0);
    assert_eq!(trial.object_origin_x(), Some(-195.0));
}

#[test]
fn still_thrust_keeps_origin_but_still_contacts_and_explodes() {
    let scripts = scripts();
    let mut trial = BloodSwordTrial::from_scripts(&scripts, 100.0, 1).unwrap();
    trial.set_still(true);
    trial.run_until(Tick(858)); // 429ms contact
    assert_eq!(trial.actor_x(), 0.0);
    assert_eq!(trial.object_origin_x(), Some(170.0));
    trial.run_until(Tick(1716)); // 858ms CastEnd
    assert_eq!(trial.actor_x(), 0.0);
    assert_eq!(
        times(trial.events(), |kind| matches!(kind, SimEventKind::CastEnd)),
        vec![858.0]
    );
    assert_eq!(
        times(trial.events(), |kind| matches!(
            kind,
            SimEventKind::Write { key, amount: 1, .. } if key == "attack"
        )),
        vec![468.0]
    );
}

#[test]
fn invalid_initial_hp_and_unknown_variants_are_rejected() {
    let scripts = scripts();
    assert!(BloodSwordTrial::from_scripts_with_variant_hp(&scripts, 100.0, 1, 0, -1.0).is_err());
    assert!(
        BloodSwordTrial::from_scripts_with_variant_hp(&scripts, 100.0, 1, 2, 10_001.0).is_err()
    );
    assert!(BloodSwordTrial::from_scripts_with_variant(&scripts, 100.0, 1, 3).is_err());
}
