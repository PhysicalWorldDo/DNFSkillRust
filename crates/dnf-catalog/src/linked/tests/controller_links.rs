//! Fabricated sequence numbers for structural tests only.
use super::{ProfessionCatalog, SkillRecord, Value, active, controls, json};

fn add(row: &mut Value, fields: Value) {
    row.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
}

fn unit(id: u32, i: u32) -> Value {
    let t = 100 + i * 100;
    let object = match id {
        73 => 26566 + i,
        320 => 25223,
        360 => 30582,
        _ => unreachable!(),
    };
    let mut u = json!({
        "object":object,"entity":1+i,"unit":200+i,"target":99,
        "submit_seq":t,"submit_result_seq":t+1,"registration_seq":t+10,
        "birth_seq":t+11,"first_update_seq":t+15,"update_end_seq":t+16
    });
    if id == 320 {
        add(
            &mut u,
            json!({
                "parent_hit_seq":t-10,"parent_accepted_seq":t-9,
                "parent_resolution_seq":t - if i==0 {3} else {1},"parent_end_seq":t+4,
                "last_update_seq":2100+i
            }),
        );
        return u;
    }
    // Radar's script object hits before its first update. The lance
    // projectiles outlive the actor's return to idle.
    let hit = if id == 73 { t + 17 } else { t + 12 };
    let retire = if id == 73 { 2100 + 2 * i } else { t + 20 };
    add(
        &mut u,
        json!({
            "hit_seq":hit,"accepted_seq":hit+1,"resolution_seq":t+19,"summary_seq":t+21,
            "resolution_end_seq":t+22,"retire_seq":retire,"destructor_seq":retire+5
        }),
    );
    if id == 73 {
        add(
            &mut u,
            json!({"visual_seq": if i==0 {43} else {t-6}, "fx_seq":t-5,
                          "render_seq":t+2,"release_seq":2200+i}),
        );
    } else {
        add(
            &mut u,
            json!({
                "text_seq":t-20,"parent_submit_seq":t-19,"parent_birth_seq":t-15,"parent_unit":300+i,
                "parent_hit_seq":t-14,"parent_resolution_seq":t-10,"value_seq":t-4,"command_seq":t-3,
                "key_seq":t-2,"close_seq":t+3,"parent_end_seq":t+6
            }),
        );
    }
    u
}

fn fixture(id: u32) -> ProfessionCatalog {
    let (job, branch, lead, level, action, cl, slot, phase, motion, count) = match id {
        73 => (
            13,
            3,
            2,
            58,
            28,
            2,
            82,
            0,
            "character/demoniclancer/animation/quickpunto_body.ani",
            2,
        ),
        320 => (
            3,
            3,
            66,
            41,
            35,
            1,
            189,
            1,
            "character/mage/animation/randompiercestrikenewloopbody_body.ani",
            19,
        ),
        360 => (
            2,
            5,
            372,
            36,
            180,
            1,
            168,
            2,
            "character/gunner/animation/directfeedback_shotloop_body.ani",
            10,
        ),
        _ => unreachable!(),
    };
    let mut p = active(lead, level, action, motion);
    p.job = job;
    p.branch = branch;
    p.manifest["actor_seq"] = json!(56);
    p.manifest["index_action"] = json!(action);
    p.manifest["live"]["key"] = json!(p.key().to_string());
    let mut stages = vec![json!({"motion":"setup.ani"}); phase];
    stages.push(json!({"motion":motion}));
    p.manifest["live"]["stages"] = json!(stages);
    p.cases["scenarios"][0]["options"]["targets"] = json!([{"x":713,"y":255,"mode":"lock"}]);
    let mut s = p.clone();
    let (main_path, child_path) = match id {
        73 => (
            "skill/demoniclancer/quickpunto.skl",
            "skill/demoniclancer/serverntlance.skl",
        ),
        320 => ("skill/mage/randompiercestrike.skl", "skill/mage/chaser.skl"),
        360 => (
            "skill/gunner/directfeedback.skl",
            "skill/gunner/aimshoot.skl",
        ),
        _ => unreachable!(),
    };
    p.path = main_path.into();
    s.path = child_path.into();
    s.skill = id;
    s.action = Some(slot);
    s.level = cl;
    s.cases["scenarios"][0]["options"]["level"] = json!(cl);
    s.cases["scenarios"][0]["type"] = json!("observation");
    controls(&mut s).primary = Some(lead);
    controls(&mut s).demo = Some(vec![lead]);
    let (kind, seq) = if id == 73 {
        ("controller_notify", 40)
    } else {
        ("controller_object", 100)
    };
    s.manifest = json!({
        "route":"controller","index_action":slot,"preset":"learned","actor_seq":55,
        "live_linked":{"skill":id,"level":cl,"primary":lead,"actor_seq":55,
                       "kind":kind,"seq":seq,"sha256":"ab".repeat(32)}
    });
    let mut proof = json!({
        "active":p.key().to_string(),"linked":s.key().to_string(),"kind":kind,"condition":"primary only",
        "actor_seq":55,"linked_controller_seq":44,"level":cl,"linked_action":slot,"action":action,
        "origin":job*10000+id,"seq":seq,"anchor_seq":1,"listener_seq":2,"query_seq":3,
        "check_seq":4,"request_seq":5,"notify_seq":6,"marker_seq":7,"entry_seq":8,
        "controller_seq":9,"sample_seq":16,"idle_seq":2000,
        "phase_seq":20,"phase_controller_seq":19,"target":99,"count":count,
        "units": (0..count).map(|i|unit(id,i)).collect::<Vec<_>>(),
        "solo":{"state":"no-action","sha256":"cd".repeat(32),"request":3}
    });
    if id == 73 {
        add(
            &mut proof,
            json!({
                "phase_seq":16,"phase_controller_seq":9,"gate_seq":11,"refresh_seq":14,
                "eligibility_seq":21,"linked_begin_seq":22,"linked_check_seq":24,"linked_end_seq":25,
                "descriptor_seq":26,"linked_notify_seq":40,"linked_marker_seq":41,"linked_done_seq":42,
                "key_seq":99
            }),
        );
    } else if id == 320 {
        add(&mut proof, json!({"key_seq":99,"cutoff_seq":2500}));
    }
    p.manifest["observation"]["request"] = json!(3);
    p.manifest["observation"]["controller_links"] = json!([proof]);
    ProfessionCatalog {
        job,
        branch,
        name: "test".into(),
        slug: "test".into(),
        skills: vec![s, p],
    }
}

#[track_caller]
fn reject(id: u32, change: impl FnOnce(&mut SkillRecord, &mut SkillRecord)) {
    let mut p = fixture(id);
    let [s, primary] = p.skills.as_mut_slice() else {
        unreachable!()
    };
    change(s, primary);
    assert!(s.check_linked_primary(primary).is_err());
    assert!(
        p.validate_registrations(0, &mut Default::default())
            .is_err()
    );
}

#[track_caller]
fn bad_proof(id: u32, change: impl FnOnce(&mut Value)) {
    reject(id, |_, p| {
        change(&mut p.manifest["observation"]["controller_links"][0])
    })
}

#[test]
fn three_controller_links_require_both_records_and_one_primary_input() {
    for id in [73, 320, 360] {
        let mut p = fixture(id);
        p.validate_registrations(0, &mut Default::default())
            .unwrap();
        let s = &p.skills[0];
        assert!(s.is_linked_active());
        s.check_linked_primary(&p.skills[1]).unwrap();
        p.skills.remove(0);
        assert!(
            p.validate_registrations(0, &mut Default::default())
                .is_err()
        );
        reject(id, |s, p| s.path = p.path.clone());
        reject(id, |s, p| {
            p.manifest["actor_seq"] = s.manifest["actor_seq"].clone()
        });
        reject(id, |s, p| {
            for row in [s, p] {
                row.cases["scenarios"][0]["options"]["targets"] = json!([]);
            }
        });
        reject(id, |s, _| s.manifest["trial_state"] = json!("no-action"));
        reject(id, |s, _| s.manifest["live"] = json!({}));
        reject(id, |s, _| {
            s.manifest["live_linked"]["kind"] = json!("attack")
        });
        reject(id, |s, _| {
            s.manifest["route"] = json!("no-cast-route");
            s.manifest["live_linked"]["kind"] = json!("modifier");
        });
        reject(id, |s, _| {
            s.manifest["live_linked"]["sha256"] = json!("cd".repeat(32))
        });
        reject(id, |_, p| {
            p.manifest["observation"]["controller_links"] = Value::Null
        });
        reject(id, |_, p| {
            let links = &mut p.manifest["observation"]["controller_links"];
            *links = json!([links[0], links[0]]);
        });
        reject(id, |s, p| {
            for row in [s, p] {
                row.cases["scenarios"][0]["inputs"] = json!([
                    [0, "lead", true],
                    [39, "lead", false],
                    [80, "follow", true],
                    [119, "follow", false]
                ]);
            }
        });
        reject(id, |_, p| {
            p.manifest["live"]["stages"] = json!([{"motion":"idle.ani"}])
        });
    }
}

#[test]
fn controller_evidence_cannot_be_reassigned_or_claim_a_solo_cast() {
    for id in [73, 320, 360] {
        for (field, bad) in [
            ("active", json!("13:1:2")),
            ("linked", json!("3:3:123")),
            ("level", json!(43)),
            ("kind", json!("attack")),
            ("origin", json!(20372)),
            ("actor_seq", json!(54)),
            ("seq", json!(3)),
            ("listener_seq", json!(8)),
            ("linked_action", json!(190)),
            ("linked_controller_seq", json!(0)),
            ("phase_seq", json!(2001)),
            ("target", json!(21)),
            ("count", json!(1)),
        ] {
            bad_proof(id, |v| v[field] = bad);
        }
        for (field, bad) in [
            ("request", json!(0)),
            ("state", json!("observed")),
            ("sha256", json!("ab".repeat(32))),
            ("sha256", json!("INVALID")),
        ] {
            bad_proof(id, |v| v["solo"][field] = bad);
        }
        for field in [
            "entity",
            "unit",
            "birth_seq",
            "submit_seq",
            "first_update_seq",
        ] {
            bad_proof(id, |v| v["units"][1][field] = v["units"][0][field].clone());
        }
        bad_proof(id, |v| v["units"][0]["submit_result_seq"] = json!(102));
        bad_proof(id, |v| v["units"][0]["registration_seq"] = json!(2001));
        bad_proof(id, |v| v["units"][0]["target"] = json!(0));
        bad_proof(id, |v| v["units"].as_array_mut().unwrap().reverse());
        bad_proof(id, |v| {
            v["units"].as_array_mut().unwrap().pop();
        });
    }
}

#[test]
fn lance_needs_notification_and_two_rendered_projectiles() {
    for field in [
        "linked_begin_seq",
        "linked_check_seq",
        "linked_notify_seq",
        "linked_marker_seq",
        "refresh_seq",
        "eligibility_seq",
        "descriptor_seq",
        "key_seq",
    ] {
        bad_proof(73, |v| v[field] = json!(0));
    }
    for field in [
        "release_seq",
        "visual_seq",
        "render_seq",
        "retire_seq",
        "accepted_seq",
        "destructor_seq",
    ] {
        bad_proof(73, |v| v["units"][1][field] = json!(0));
    }
    bad_proof(73, |v| v["units"][1]["object"] = json!(26561));
    bad_proof(73, |v| {
        v["units"][1]["release_seq"] = v["units"][0]["release_seq"].clone()
    });
    reject(73, |s, p| {
        s.branch = 1;
        p.branch = 1;
        p.manifest["live"]["key"] = json!("13:1:2");
        let proof = &mut p.manifest["observation"]["controller_links"][0];
        proof["active"] = json!("13:1:2");
        proof["linked"] = json!("13:1:73");
    });
}

#[test]
fn chasers_persist_through_cutoff_without_a_child_hit_or_notification() {
    bad_proof(320, |v| v["key_seq"] = json!(u64::MAX));
    bad_proof(320, |v| v["cutoff_seq"] = json!(2118));
    bad_proof(320, |v| v["units"][0]["last_update_seq"] = json!(1900));
    bad_proof(320, |v| v["units"][18]["parent_end_seq"] = json!(2000));
    bad_proof(320, |v| v["units"][0]["parent_resolution_seq"] = json!(99));
    bad_proof(320, |v| v["units"][0]["hit_seq"] = json!(120));
    bad_proof(320, |v| v["linked_notify_seq"] = json!(80));
    reject(320, |s, p| {
        s.skill = 123;
        s.manifest["live_linked"]["skill"] = json!(123);
        s.manifest["live_linked"]["primary"] = json!(117);
        controls(s).demo = Some(vec![117]);
        controls(s).primary = Some(117);
        p.skill = 117;
        p.manifest["live"]["key"] = json!("3:3:117");
        p.manifest["observation"]["controller_links"][0]["linked"] = json!("3:3:123");
    });
}

#[test]
fn radar_binds_distinct_parent_and_child_scripts_within_each_resolution() {
    bad_proof(360, |v| v["linked_check_seq"] = json!(28));
    bad_proof(360, |v| v["units"][0]["parent_unit"] = json!(201));
    bad_proof(360, |v| v["units"][1]["parent_unit"] = json!(300));
    bad_proof(360, |v| v["units"][1]["parent_hit_seq"] = json!(86));
    bad_proof(360, |v| v["units"][0]["command_seq"] = json!(96));
    bad_proof(360, |v| v["units"][0]["parent_end_seq"] = json!(101));
    bad_proof(360, |v| v["units"][9]["object"] = json!(25223));
    bad_proof(360, |v| v["units"][0]["destructor_seq"] = json!(121));
    bad_proof(360, |v| v["units"][0]["render_seq"] = json!(118));
}
