//! Synthetic in-memory batches only. No fixture is a client observation.
use super::*;
use serde_json::{Value, json};

fn skill(id: u32) -> Value {
    json!({
        "skill": id, "name": "fixture", "kind": "active", "action": null,
        "level": 0, "required": 1, "maximum": 10, "path": "test/fixture.skl"
    })
}

fn batch(job: u32, branch: u32, row: Value) -> Value {
    json!({"schema": 1, "source": "unit test", "professions": [{
        "job": job, "branch": branch, "slug": format!("test-{job}-{branch}"),
        "name": "fixture", "skills": [row]
    }]})
}

fn load(value: &Value) -> Result<SkillCatalog, CatalogError> {
    legacy_catalog()
        .clone()
        .with_extensions(&[("fixture", &value.to_string())])
}

#[test]
fn legacy_serialization_and_provenance_are_preserved() {
    let text = serde_json::to_string_pretty(legacy_catalog()).unwrap() + "\n";
    let legacy = include_str!("../data/six_profession_catalog.json");
    assert!(
        text == legacy.replace("\r\n", "\n"),
        "legacy serialization changed"
    );
    let merged = six_profession_catalog();
    assert_eq!(merged.validate().unwrap(), merged.stats());
    for old in legacy_catalog().skills() {
        assert_eq!(merged.find(old.key()), Some(old));
        assert!(old.is_legacy() && old.hashes.is_some());
        assert!(!old.controls().tags.is_empty());
    }
}

#[test]
fn all_68_professions_can_share_a_skill_number_without_inventing_inputs() {
    let mut groups = Vec::new();
    let limits = [5, 4, 5, 5, 4, 5, 4, 4, 5, 0, 0, 5, 4, 4, 4, 4, 5];
    for (job, last) in limits.into_iter().enumerate() {
        let job = job as u32;
        for branch in u32::from(job != 9)..=last {
            if legacy_catalog().profession(job, branch).is_some() {
                continue;
            }
            let mut row = skill(5);
            if (job, branch) == (5, 5) {
                row["level"] = Value::Null;
            }
            groups.push(batch(job, branch, row)["professions"][0].take());
        }
    }
    let c = load(&json!({"schema":1, "source":"unit test", "professions":groups})).unwrap();
    assert_eq!(c.stats().professions, 68);
    assert_eq!(c.stats().skills, SKILL_COUNT + 62);
    assert_eq!(c.stats().active, ACTIVE_SKILL_COUNT + 62);
    assert_eq!(c.stats().scenarios, legacy_catalog().stats().scenarios);
    assert!(!c.professions.iter().any(|p| p.job == 10));
    assert_eq!(c.find_text("5:5:5").unwrap().learned_level(), None);
    assert_eq!(c.find_text("9:0:5").unwrap().learned_level(), Some(0));
    assert!(c.find_text("0:1:5").unwrap().is_legacy());
    for s in c.skills().filter(|s| !s.is_legacy()) {
        assert_eq!(s.source(), "unit test");
        assert_eq!(s.kind_source, KindSource::ClientIndex);
        assert!(s.hashes.is_none() && s.action.is_none());
        assert_eq!(s.cases_schema, CaseSchema::Unrecorded);
        assert!(s.cases.is_null() && s.controls().tags.is_empty());
        assert_eq!(s.controls().demonstration(0), None);
    }
}

#[test]
fn separate_batches_resolve_controls_only_in_their_own_profession() {
    let mut passive = skill(1);
    passive["kind"] = json!("passive");
    passive["action"] = json!(-1);
    passive["controls"] = json!({
        "tags":["test"], "notes":["fixture"], "selected":0, "speed":100,
        "demo":[2], "related":2
    });
    let mut active = skill(2);
    active["source"] = json!("individual fixture");
    active["action"] = json!(42);
    active["level"] = json!(2);
    active["manifest"] = json!({"index_action": 17});
    active["controls"] = json!({"tags":["test"],"notes":["fixture"],"selected":0,"speed":125.5});
    active["scenarios"] = json!([{"type":"test","options":{"variant":0},"until":25,
        "inputs":[[0,"A",true],{"time":20,"key":"A","down":false}]}]);
    let first = batch(9, 0, passive);
    assert!(matches!(load(&first), Err(CatalogError::SkillField { .. })));
    let c = legacy_catalog()
        .clone()
        .with_extensions(&[
            ("first", &first.to_string()),
            ("second", &batch(9, 0, active).to_string()),
        ])
        .unwrap();
    let s = c.find_text("9:0:1").unwrap();
    assert_eq!(s.action, Some(-1));
    assert_eq!(s.controls().demonstration(0), Some(2));
    assert_eq!(s.controls().linked(0), Some(2));
    assert!(s.cases.is_null());
    let s = c.find_text("9:0:2").unwrap();
    assert_eq!(s.source(), "individual fixture");
    assert_eq!(s.action, Some(42));
    assert_eq!(s.manifest["index_action"], 17);
    assert_eq!(s.scenario_names(), ["test"]);
    assert_eq!(s.controls().speed, 125.5);
    assert_eq!(c.stats().passive, PASSIVE_SKILL_COUNT + 1);
    assert_eq!(c.stats().scenarios, 428);
    let text = serde_json::to_string(&c).unwrap();
    assert!(SkillCatalog::from_json_str(&text).unwrap() == c);
}

#[test]
fn female_priest_has_a_fifth_advancement() {
    let c = load(&batch(14, 5, skill(5))).unwrap();
    assert!(c.profession(14, 5).is_some());
    for (job, branch) in [(14, 0), (14, 6), (12, 5), (13, 5), (15, 5)] {
        assert!(matches!(
            load(&batch(job, branch, skill(5))),
            Err(CatalogError::Registration(_))
        ));
    }
}

#[test]
fn rejects_unsupported_professions_conflicts_and_legacy_counterfeits() {
    for (job, branch) in [(10, 0), (10, 1), (9, 1), (2, 0), (1, 5), (17, 1)] {
        assert!(matches!(
            load(&batch(job, branch, skill(1))),
            Err(CatalogError::Registration(_))
        ));
    }
    let mut data = batch(9, 0, skill(1));
    let text = data.to_string();
    let err = legacy_catalog()
        .clone()
        .with_extensions(&[("a", &text), ("b", &text)])
        .unwrap_err();
    assert_eq!(err, CatalogError::DuplicateSkill(SkillKey::new(9, 0, 1)));
    let mut merged = load(&data).unwrap();
    let dir = std::mem::take(&mut merged.professions[0].skills[0].source_dir);
    assert!(matches!(
        merged.validate(),
        Err(CatalogError::SkillField { .. })
    ));
    merged.professions[0].skills[0].source_dir = dir;
    merged.professions[0].skills[0].hashes = None;
    assert!(matches!(
        merged.validate(),
        Err(CatalogError::SkillField { .. })
    ));
    data["professions"][0]["skills"][0]["hashes"] = json!({});
    assert!(matches!(load(&data), Err(CatalogError::Json(_))));
    let mut old = batch(0, 1, skill(5));
    old["professions"][0]["slug"] = json!("weaponmaster");
    old["professions"][0]["name"] = json!("剑魂");
    assert_eq!(
        load(&old).unwrap_err(),
        CatalogError::DuplicateSkill(SkillKey::new(0, 1, 5))
    );
}

#[test]
fn rejects_missing_source_bad_level_and_invalid_demonstrations() {
    let mut data = batch(9, 0, skill(1));
    data["source"] = json!("  ");
    assert!(load(&data).is_err());
    let mut row = skill(1);
    row["level"] = json!(11);
    assert!(load(&batch(9, 0, row)).is_err());
    let mut row = skill(1);
    row.as_object_mut().unwrap().remove("level");
    assert!(load(&batch(9, 0, row)).is_err());
    let mut row = skill(1);
    row["controls"] = json!({"tags":["test"],"notes":["test"],"selected":1,"speed":100});
    assert!(load(&batch(9, 0, row.clone())).is_err());
    row["controls"]["selected"] = json!(0);
    row["scenarios"] = json!([{"type":"test","options":{},"until":20,
        "inputs":[[12,"A",true],[8,"A",false]]}]);
    assert!(load(&batch(9, 0, row)).is_err());
}

fn linked_profession() -> ProfessionCatalog {
    // These values exercise metadata validation, not the runtime or a client.
    let digest = "ab".repeat(32);
    let mut primary = skill(2);
    primary["level"] = json!(3);
    primary["action"] = json!(41);
    primary["manifest"] = json!({
        "route":"controller", "preset":"learned",
        "live":{"key":"9:0:2","level":3,"action":41,"stages":[{"motion":"test.ani"}]},
        "observation":{"op":"cast","sha256":digest}
    });
    primary["controls"] = json!({"tags":["fixture"],"notes":["test"],"selected":0,"speed":105});
    primary["scenarios"] = json!([{"type":"test","options":{"variant":0,"level":3,"x":55},
        "inputs":[[0,"A",true],[39,"A",false]],"until":100}]);
    let mut linked = skill(1);
    linked["level"] = json!(2);
    linked["action"] = json!(-1);
    linked["manifest"] = json!({
        "route":"no-cast-route","preset":"learned","actor_seq":13,"index_action":-1,
        "live_linked":{"skill":1,"level":2,"primary":2,"kind":"modifier",
                       "seq":71,"actor_seq":13,"sha256":digest}
    });
    linked["controls"] = json!({"tags":["linked"],"notes":["observe"],"selected":0,
                               "speed":105,"primary":2,"demo":[2]});
    linked["scenarios"] = primary["scenarios"].clone();
    linked["scenarios"][0]["options"]["level"] = json!(2);
    linked["scenarios"][0]["type"] = json!("linked");
    let mut data = batch(9, 0, linked);
    // The primary can be registered later in the file.
    data["professions"][0]["skills"]
        .as_array_mut()
        .unwrap()
        .push(primary);
    load(&data).unwrap().professions.pop().unwrap()
}

#[track_caller]
fn reject_link(p: &ProfessionCatalog, change: impl FnOnce(&mut SkillRecord, &mut SkillRecord)) {
    let mut p = p.clone();
    let [linked, primary] = p.skills.as_mut_slice() else {
        unreachable!()
    };
    change(linked, primary);
    let linked_key = linked.key();
    assert!(linked.check_linked_primary(primary).is_err());
    let Err(CatalogError::SkillField { key, .. }) =
        p.validate_registrations(0, &mut Default::default())
    else {
        panic!("accepted invalid linked observation");
    };
    assert_eq!(key, linked_key);
}

#[test]
fn linked_marker_blocks_independent_binding_before_validation() {
    let mut p = linked_profession();
    assert!(!p.skills[1].is_linked_active());
    for slot in [None, Some(-1), Some(32)] {
        let linked = &mut p.skills[0];
        linked.action = slot;
        linked.manifest["index_action"] = json!(slot);
        assert!(linked.is_linked_active());
        assert_eq!(linked.kind, SkillKind::Active);
        assert_eq!(linked.learned_level(), Some(2));
        assert_eq!(linked.controls().demonstration(0), Some(2));
        p.validate_registrations(0, &mut Default::default())
            .unwrap();
    }
    reject_link(&p, |s, _| {
        s.manifest["live_linked"] = Value::Null;
        assert!(s.is_linked_active());
    });
    reject_link(&p, |s, _| {
        s.kind = SkillKind::Passive;
        assert!(!s.is_linked_active());
    });
    reject_link(&p, |s, _| {
        s.manifest.as_object_mut().unwrap().remove("live_linked");
    });
    let mut old = legacy_catalog().find_text("0:1:5").unwrap().clone();
    old.manifest["live_linked"] = json!({});
    assert!(!old.is_linked_active());
}

#[test]
fn linked_evidence_is_bound_to_the_learned_active_and_one_solo_observation() {
    let p = linked_profession();
    for kind in ["summon", "device", "option", "attack", "modifier"] {
        let mut valid = p.clone();
        valid.skills[0].manifest["live_linked"]["kind"] = json!(kind);
        valid
            .validate_registrations(0, &mut Default::default())
            .unwrap();
    }
    for (field, value) in [
        ("skill", json!(9)),
        ("level", json!(1)),
        ("primary", json!(1)),
        ("kind", json!(" ")),
        ("kind", json!("lookup-only")),
        ("kind", json!("backstep")),
        ("seq", json!(0)),
        ("actor_seq", json!(14)),
        ("sha256", json!("bc".repeat(32))),
        ("extra", json!(true)),
    ] {
        reject_link(&p, |s, _| s.manifest["live_linked"][field] = value);
    }
    for field in ["live", "live_passive", "observation"] {
        reject_link(&p, |s, _| s.manifest[field] = json!({}));
    }
    reject_link(&p, |s, _| s.manifest["route"] = json!("controller"));
    reject_link(&p, |s, _| s.manifest["preset"] = json!("unlearned"));
    reject_link(&p, |s, _| s.action = Some(41));
    reject_link(&p, |s, _| {
        s.level = 0;
        s.manifest["live_linked"]["level"] = json!(0);
    });
    reject_link(&p, |_, a| a.branch = 1);
    reject_link(&p, |_, a| a.kind = SkillKind::Passive);
    reject_link(&p, |_, a| a.manifest["live_linked"] = json!({}));
    reject_link(&p, |_, a| a.manifest["observation"]["pairs"] = json!([]));
    reject_link(&p, |_, a| {
        a.manifest["live"]["requires"] = json!({"lead":5})
    });
    reject_link(&p, |_, a| a.manifest["live"]["key"] = json!("1:3:2"));
    reject_link(&p, |_, a| a.manifest["live"] = Value::Null);
    reject_link(&p, |s, a| {
        s.manifest["live_linked"]["sha256"] = json!("not a digest");
        a.manifest["observation"]["sha256"] = json!("not a digest");
    });
}

#[test]
fn linked_observation_cannot_change_the_primary_input_or_scene() {
    let p = linked_profession();
    fn controls(s: &mut SkillRecord) -> &mut Controls {
        s.registration.as_mut().unwrap().controls.as_mut().unwrap()
    }
    reject_link(&p, |s, _| controls(s).demo = None);
    reject_link(&p, |s, _| controls(s).primary = None);
    reject_link(&p, |s, _| controls(s).selected = 1);
    reject_link(&p, |s, _| controls(s).speed += 1.);
    reject_link(&p, |s, _| controls(s).tags.push("extra".into()));
    reject_link(&p, |s, _| {
        s.cases["scenarios"][0]["options"]["x"] = json!(56)
    });
    reject_link(&p, |s, _| {
        s.cases["scenarios"][0]["options"]["level"] = json!(3)
    });
    reject_link(&p, |s, _| {
        s.cases["scenarios"][0]["inputs"][1][0] = json!(40)
    });
    reject_link(&p, |s, _| s.cases["scenarios"][0]["until"] = json!(120));
    reject_link(&p, |s, _| {
        s.cases["scenarios"].as_array_mut().unwrap().push(json!({}))
    });
    reject_link(&p, |_, a| a.cases = Value::Null);
}

fn backstep_profession() -> ProfessionCatalog {
    let mut p = linked_profession();
    p.job = 13;
    p.branch = 2;
    for s in &mut p.skills {
        s.job = p.job;
        s.branch = p.branch;
        s.level = 1;
        s.cases["scenarios"][0]["options"]["level"] = json!(1);
    }
    let [step, mirage] = p.skills.as_mut_slice() else {
        unreachable!()
    };
    step.skill = 169;
    step.action = None;
    step.manifest["index_action"] = Value::Null;
    let link = &mut step.manifest["live_linked"];
    link["skill"] = json!(169);
    link["level"] = json!(1);
    link["kind"] = json!("backstep");
    link["primary"] = json!(9);
    let controls = step
        .registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap();
    controls.primary = Some(9);
    controls.demo = Some(vec![9]);
    mirage.skill = 9;
    mirage.action = Some(35);
    mirage.manifest["live"] = json!({"key":"13:2:9","level":1,"action":35,
        "stages":[{"motion":"character/demoniclancer/animation/stay.ani"},
                  {"motion":"character/demoniclancer/animation/backsway.ani"}]});
    mirage.manifest["observation"]["redirect"] = json!({
        "condition":"idle_backstep","source_action":35,"action":27,
        "controller_skill":9,"checked_skill":169,"notify_seq":71,"seq":76
    });
    p
}

#[test]
fn backstep_replays_only_the_idle_mirage_input_and_its_notification() {
    let p = backstep_profession();
    p.validate_registrations(0, &mut Default::default())
        .unwrap();
    let step = p.find(169).unwrap();
    assert!(step.is_linked_active());
    assert_eq!(step.controls().demonstration(0), Some(9));
    step.check_linked_primary(p.find(9).unwrap()).unwrap();
    for (field, value) in [
        ("condition", json!("vanguard_upper")),
        ("source_action", json!(27)),
        ("action", json!(35)),
        ("controller_skill", json!(169)),
        ("checked_skill", json!(9)),
        ("notify_seq", json!(76)),
    ] {
        reject_link(&p, |_, a| {
            a.manifest["observation"]["redirect"][field] = value
        });
        reject_link(&p, |_, a| {
            a.manifest["observation"]["redirect"]
                .as_object_mut()
                .unwrap()
                .remove(field);
        });
    }
    reject_link(&p, |s, _| s.manifest["live_linked"]["seq"] = json!(76));
    reject_link(&p, |_, a| a.manifest["observation"]["pairs"] = json!([]));
    reject_link(&p, |_, a| a.manifest["live"]["stages"] = json!([]));
    reject_link(&p, |_, a| {
        a.manifest["live"]["delegated"] = json!({"objects":[{}]})
    });
    reject_link(&p, |_, a| {
        a.action = Some(27);
        a.manifest["live"]["action"] = json!(27);
    });
    reject_link(&p, |_, a| {
        a.manifest["route"] = json!("actor");
        a.manifest["observation"]["op"] = json!("actor");
    });
}

#[test]
fn backstep_cannot_borrow_another_slot_skill_branch_or_proof_kind() {
    let p = backstep_profession();
    for kind in ["summon", "device", "option", "attack", "modifier"] {
        reject_link(&p, |s, _| s.manifest["live_linked"]["kind"] = json!(kind));
    }
    for action in [-1, 0, 27, 35] {
        reject_link(&p, |s, _| {
            s.action = Some(action);
            s.manifest["index_action"] = json!(action);
        });
    }
    reject_link(&p, |s, _| {
        s.level = 2;
        s.manifest["live_linked"]["level"] = json!(2);
        s.cases["scenarios"][0]["options"]["level"] = json!(2);
    });
    reject_link(&p, |s, _| {
        s.skill = 170;
        s.manifest["live_linked"]["skill"] = json!(170);
    });
    reject_link(&p, |s, a| {
        a.skill = 10;
        a.manifest["live"]["key"] = json!("13:2:10");
        s.manifest["live_linked"]["primary"] = json!(10);
        let c = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
        c.primary = Some(10);
        c.demo = Some(vec![10]);
    });
    let mut other = p;
    other.branch = 1;
    reject_link(&other, |s, a| {
        s.branch = 1;
        a.branch = 1;
        a.manifest["live"]["key"] = json!("13:1:9");
    });
}

fn ring_profession() -> ProfessionCatalog {
    let mut p = linked_profession();
    p.job = 3;
    p.branch = 2;
    let mut ring = p.skills.pop().unwrap();
    let mut child = p.skills.pop().unwrap();
    for s in [&mut ring, &mut child] {
        s.job = 3;
        s.branch = 2;
        s.cases["scenarios"][0]["options"]["targets"] = json!([{"x":100}]);
    }
    ring.skill = 310;
    ring.level = 1;
    ring.action = Some(113);
    ring.cases["scenarios"][0]["options"]["level"] = json!(1);
    let c = child
        .registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap();
    c.primary = Some(310);
    c.demo = Some(vec![310]);
    let mut circles = Vec::new();
    let mut registrations = Vec::new();
    // Registration order differs from notification order.
    for (i, id) in [311, 47, 46, 79, 78, 77, 76, 45, 44, 80, 23, 24, 21, 22, 25]
        .into_iter()
        .enumerate()
    {
        let seq = 100 + i;
        let registration = 300 - i;
        circles.push(json!({"source":id,"level":2,"notify_seq":seq,"id":48024,
                            "summon":{"registration":registration}}));
        registrations.push(registration);
        child.skill = id;
        let proof = &mut child.manifest["live_linked"];
        proof["skill"] = json!(id);
        proof["primary"] = json!(310);
        proof["kind"] = json!("summon");
        proof["seq"] = json!(seq);
        p.skills.push(child.clone());
    }
    ring.manifest["live"] = json!({"key":"3:2:310","level":1,"action":113,"stages":[],
                                   "ring":{"notify_seq":90,"circles":circles}});
    ring.manifest["observation"]["ring"] = json!({
        "notify_seq":90,"body_action":null,"registrations":registrations
    });
    p.skills.insert(0, ring);
    p
}

#[test]
fn full_ring_accepts_15_internal_skills_and_preserves_other_observed_routes() {
    let mut p = ring_profession();
    p.validate_registrations(0, &mut Default::default())
        .unwrap();
    assert_eq!(p.skills.iter().filter(|s| s.is_linked_active()).count(), 15);
    let mut other = p.skills[0].clone();
    other.skill = 315;
    other.action = Some(119);
    other.manifest["live"] =
        json!({"key":"3:2:315","level":1,"action":119,"stages":[{"motion":"test.ani"}]});
    other.manifest["observation"] = json!({"op":"cast","sha256":"cd".repeat(32)});
    for s in p.skills.iter_mut().filter(|s| (21..=24).contains(&s.skill)) {
        let c = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
        c.primary = Some(315);
        c.demo = Some(vec![315]);
        s.manifest["live_linked"]["primary"] = json!(315);
        s.manifest["live_linked"]["sha256"] = json!("cd".repeat(32));
    }
    p.skills.push(other);
    p.validate_registrations(0, &mut Default::default())
        .unwrap();
}

#[test]
fn neither_an_empty_cast_nor_a_partial_or_unrelated_ring_authorizes_a_link() {
    let p = ring_profession();
    let reject = |edit: fn(&mut SkillRecord)| {
        let mut invalid = p.clone();
        edit(&mut invalid.skills[0]);
        assert!(
            invalid
                .validate_registrations(0, &mut Default::default())
                .is_err()
        );
    };
    reject(|s| s.manifest["live"]["stages"] = json!([{"motion":"test.ani"}]));
    reject(|s| s.manifest["live"]["delegated"] = json!({}));
    reject(|s| s.manifest["live"]["requires"] = json!({}));
    reject(|s| s.manifest["live"]["empty"] = json!({}));
    reject(|s| s.manifest["observation"]["ring"]["body_action"] = json!(113));
    reject(|s| s.manifest["observation"]["ring"]["registrations"][0] = json!(0));
    reject(|s| s.manifest["live"]["ring"]["circles"][0]["level"] = json!(3));
    reject(|s| s.manifest["live"]["ring"]["circles"][0]["source"] = json!(47));
    reject(|s| s.manifest["live"]["ring"]["circles"] = json!([]));
    reject(|s| s.cases["scenarios"][0]["options"]["targets"] = json!([]));
    reject(|s| s.manifest["observation"]["ring"] = Value::Null);
    for (field, value) in [("kind", json!("modifier")), ("seq", json!(101))] {
        let mut invalid = p.clone();
        invalid.skills[1].manifest["live_linked"][field] = value;
        assert!(
            invalid
                .validate_registrations(0, &mut Default::default())
                .is_err()
        );
    }
    let ordinary = linked_profession();
    reject_link(&ordinary, |_, a| a.manifest["live"]["stages"] = json!([]));
}
