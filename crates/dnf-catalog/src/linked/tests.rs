//! Synthetic metadata for catalog validation only.
use super::*;
use crate::{CaseSchema, Controls, KindSource, Registration};
use serde_json::json;

mod controller_links;

fn active(skill: u32, level: u32, action: i32, motion: &str) -> SkillRecord {
    SkillRecord {
        job: 13,
        branch: 2,
        skill,
        level,
        action: Some(action),
        name: "fixture".into(),
        original: String::new(),
        kind: SkillKind::Active,
        kind_source: KindSource::ClientIndex,
        required: 1,
        maximum: 100,
        icon: Default::default(),
        path: "fixture.skl".into(),
        legacy_status: String::new(),
        window_ms: Some(500),
        cooldown: vec![],
        cost: vec![],
        objects: vec![],
        source_dir: String::new(),
        cases_schema: CaseSchema::Scenarios,
        hashes: None,
        registration: Some(Registration {
            source: "unit test".into(),
            level_known: true,
            controls: Some(Controls {
                tags: vec!["solo".into()],
                notes: vec!["test".into()],
                speed: 100.,
                ..Controls::default()
            }),
        }),
        manifest: json!({
            "route":"controller","preset":"learned",
            "live":{"key":format!("13:2:{skill}"),"level":level,"action":action,"stages":[{"motion":motion}]},
            "observation":{"op":"cast","sha256":"ab".repeat(32)}
        }),
        cases: json!({"scenarios":[{"type":"solo","options":{"variant":0,"level":level},
            "inputs":[[0,"A",true],[39,"A",false]],"until":500}]}),
    }
}

fn controls(s: &mut SkillRecord) -> &mut Controls {
    s.registration.as_mut().unwrap().controls.as_mut().unwrap()
}

fn fixture(leads: &[u32]) -> ProfessionCatalog {
    let mut primary = active(9, 1, 35, STAY);
    primary.manifest["live"]["stages"] = json!([{"motion":STAY},{"motion":BACKSWAY,"dx":-161}]);
    primary.manifest["observation"]["redirect"] = json!({
        "condition":"idle_backstep","source_action":35,"action":27,
        "controller_skill":9,"checked_skill":169,"notify_seq":71,"seq":76
    });
    let mut linked = primary.clone();
    linked.skill = 169;
    linked.action = None;
    linked.manifest = json!({"route":"no-cast-route","preset":"learned","index_action":null,
        "actor_seq":13,"live_linked":{"skill":169,"level":1,"primary":9,"kind":"backstep",
        "seq":71,"actor_seq":13,"sha256":"ab".repeat(32)}});
    controls(&mut linked).primary = Some(9);
    controls(&mut linked).demo = Some(vec![9]);
    let mut rules = vec![primary.manifest["live"].clone()];
    let mut receipts = vec![];
    let mut skills = vec![];
    for &id in leads {
        let (level, action, motion) = match id {
            12 => (
                46,
                38,
                "character/demoniclancer/animation/sturm_loop_body.ani",
            ),
            14 => (
                43,
                40,
                "character/demoniclancer/animation/chainlance_finish.ani",
            ),
            _ => unreachable!(),
        };
        skills.push(active(id, level, action, motion));
        let variant = rules.len();
        rules.push(json!({"key":"13:2:9","level":1,"action":35,
            "stages":[{"motion":motion},{"motion":COMBAT,"dx":-140}],
            "requires":{"method":"follow","lead":id,"level":level,"action":action,
                         "motion":motion,"at":120,"check_seq":102,"entry_seq":104}}));
        receipts.push(
            json!({"op":"follow","first":format!("13:2:{id}"),"request":3,"first_request":3,
            "queued_seq":101,"check_seq":102,"notify_seq":103,"entry_seq":104,
            "playback_seq":105,"body_sample_seq":106,"idle_seq":107,"follow_ms":120,
            "enter_ms":121,"idle_ms":250,"condition":"combat_mirage","motion_slot":72,
            "body_animation":"Animation/BackSwayMirage.ani","dx":-140,
            "sha256":format!("{id:02}").repeat(32)}),
        );
        primary.cases["scenarios"].as_array_mut().unwrap().push(json!({
            "type":"combat","options":{"variant":variant,"level":1},
            "inputs":[[0,"lead",true],[39,"lead",false],[120,"follow",true],[159,"follow",false]],
            "until":1000
        }));
        controls(&mut primary).tags.push(format!("after {id}"));
        controls(&mut primary).notes.push("combat".into());
    }
    if !leads.is_empty() {
        primary.window_ms = Some(1000);
        primary.manifest["live"] = json!(rules);
        primary.manifest["followups"] = json!(receipts);
    }
    skills.insert(0, primary);
    skills.insert(0, linked);
    ProfessionCatalog {
        job: 13,
        branch: 2,
        name: "test".into(),
        slug: "fixture".into(),
        skills,
    }
}

#[track_caller]
fn reject(change: impl FnOnce(&mut SkillRecord, &mut SkillRecord)) {
    let mut p = fixture(&[12, 14]);
    let [linked, primary, ..] = p.skills.as_mut_slice() else {
        unreachable!()
    };
    change(linked, primary);
    assert!(linked.check_linked_primary(primary).is_err());
    assert!(
        p.validate_registrations(0, &mut Default::default())
            .is_err()
    );
}

#[test]
fn only_standing_replays_backstep_with_zero_one_or_two_combat_routes() {
    for leads in [&[][..], &[12], &[14], &[12, 14]] {
        let mut p = fixture(leads);
        p.validate_registrations(0, &mut Default::default())
            .unwrap();
        let [linked, primary, ..] = p.skills.as_mut_slice() else {
            unreachable!()
        };
        let live = independent(primary).unwrap();
        assert_eq!(live["stages"][1]["motion"], BACKSWAY);
        linked.check_linked_primary(primary).unwrap();
        if !leads.is_empty() {
            linked.window_ms = primary.window_ms;
            assert!(linked.check_linked_primary(primary).is_err());
        }
    }
}

#[test]
fn combat_cannot_claim_an_independent_notification_or_input() {
    reject(|_, s| s.manifest["live"].as_array_mut().unwrap().swap(0, 1));
    reject(|_, s| s.manifest["live"][0]["requires"] = json!({}));
    reject(|_, s| s.manifest["live"][0]["stages"][1]["motion"] = json!(COMBAT));
    reject(|_, s| s.manifest["live"][0]["stages"][1]["dx"] = json!(-140));
    reject(|_, s| s.manifest["observation"]["redirect"]["checked_skill"] = json!(9));
    reject(|_, s| s.manifest["observation"]["redirect"]["seq"] = json!(71));
    reject(|_, s| s.manifest["observation"]["pairs"] = json!([]));
    reject(|_, s| controls(s).selected = 1);
    reject(|s, _| s.window_ms = Some(600));
    reject(|s, _| s.manifest["followups"] = json!([]));
    reject(|s, p| s.cases["scenarios"][0] = p.cases["scenarios"][1].clone());
    reject(|s, p| {
        s.manifest["live_linked"]["seq"] = p.manifest["followups"][0]["notify_seq"].clone();
        s.manifest["live_linked"]["sha256"] = p.manifest["followups"][0]["sha256"].clone();
    });
    reject(|s, _| {
        s.skill = 170;
        s.manifest["live_linked"]["skill"] = json!(170);
        s.manifest["live_linked"]["kind"] = json!("modifier");
    });
    reject(|_, s| s.manifest["live"] = s.manifest["live"][0].clone());
    reject(|_, s| {
        s.manifest["live"] = s.manifest["live"][0].clone();
        s.manifest.as_object_mut().unwrap().remove("followups");
        s.window_ms = Some(500);
    });
    reject(|_, s| s.manifest["followups"] = json!([]));
    reject(|_, s| s.cases["scenarios"][1]["inputs"][2][1] = json!("A"));
    reject(|_, s| s.cases["scenarios"][1]["inputs"][2][0] = json!(119));
    reject(|s, p| {
        p.cases["scenarios"][0]["inputs"][0][1] = json!("lead");
        s.cases = json!({"scenarios":[p.cases["scenarios"][0]]});
    });
    reject(|_, s| s.manifest["live"][1]["stages"][1]["dx"] = json!(-161));
}

#[test]
fn a_followup_tap_waits_for_the_next_simulation_tick() {
    let mut p = fixture(&[14]);
    let s = &mut p.skills[1];
    let scene = &mut s.cases["scenarios"][1];
    scene["options"]["stepMs"] = json!(4.1631);
    scene["inputs"][2][0] = json!(208.155);
    scene["inputs"][3][0] = json!(247.155);
    s.manifest["live"][1]["requires"]["at"] = json!(204.437);
    s.manifest["followups"][0]["follow_ms"] = json!(204.437);
    s.manifest["followups"][0]["enter_ms"] = json!(205.352);
    assert!(independent(s).is_some());
    s.cases["scenarios"][1]["inputs"][2][0] = json!(204.437);
    assert!(independent(s).is_none());
}

#[test]
fn exact_lead_and_receipt_must_agree_in_same_order() {
    for (field, value) in [
        ("method", json!("consecutive")),
        ("lead", json!(13)),
        ("level", json!(45)),
        ("action", json!(40)),
        ("motion", json!(STAY)),
        ("at", json!(121)),
        ("check_seq", json!(101)),
        ("entry_seq", json!(103)),
        ("extra", json!(true)),
    ] {
        reject(|_, s| s.manifest["live"][1]["requires"][field] = value);
    }
    for (field, value) in [
        ("op", json!("cast")),
        ("first", json!("13:1:12")),
        ("request", json!(4)),
        ("queued_seq", json!(102)),
        ("notify_seq", json!(104)),
        ("playback_seq", json!(104)),
        ("body_sample_seq", json!(107)),
        ("idle_seq", json!(105)),
        ("enter_ms", json!(119)),
        ("follow_ms", json!(121)),
        ("idle_ms", json!(120)),
        ("condition", json!("idle_backstep")),
        ("motion_slot", json!(20)),
        ("body_animation", json!("Animation/BackSway.ani")),
        ("dx", json!(-161)),
        ("sha256", json!("ab".repeat(32))),
        ("sha256", json!("bad")),
    ] {
        reject(|_, s| s.manifest["followups"][0][field] = value);
    }
    reject(|_, s| s.manifest["followups"].as_array_mut().unwrap().swap(0, 1));
    reject(|_, s| {
        s.manifest["followups"][1]["sha256"] = s.manifest["followups"][0]["sha256"].clone()
    });
    reject(|_, s| {
        s.manifest["live"][2] = s.manifest["live"][1].clone();
        s.manifest["followups"][1] = s.manifest["followups"][0].clone();
        s.manifest["followups"][1]["sha256"] = json!("de".repeat(32));
    });
    assert!(
        fixture(&[14, 12])
            .validate_registrations(0, &mut Default::default())
            .is_err()
    );
}

#[test]
fn catalog_requires_the_observed_lead_even_without_a_linked_copy() {
    let mut p = fixture(&[12, 14]);
    p.skills.remove(0);
    p.validate_registrations(0, &mut Default::default())
        .unwrap();
    let mut wrong = p.clone();
    wrong.skills[1].manifest["observation"]["sha256"] = json!("bad");
    assert!(
        wrong
            .validate_registrations(0, &mut Default::default())
            .is_err()
    );
    let mut wrong = p.clone();
    wrong.skills[0].manifest["observation"]["redirect"]["checked_skill"] = json!(9);
    assert!(
        wrong
            .validate_registrations(0, &mut Default::default())
            .is_err()
    );
    let mut wrong = p.clone();
    wrong.skills[1].manifest["live"]["stages"][0]["motion"] = json!(STAY);
    assert!(
        wrong
            .validate_registrations(0, &mut Default::default())
            .is_err()
    );
    p.skills.pop();
    assert!(
        p.validate_registrations(0, &mut Default::default())
            .is_err()
    );
}
