use std::collections::HashSet;
use std::process::Command;

use dnf_skills::{RuntimeStats, six_profession_catalog};
use serde_json::Value;

fn run(args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_dnf-parity"))
        .args(args)
        .output()
        .expect("spawn dnf-parity catalog command");
    assert!(
        output.status.success(),
        "dnf-parity {args:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("catalog command emits JSON")
}

#[test]
fn skills_json_lists_the_full_catalog_and_preserves_the_six_legacy_groups() {
    let value = run(&["skills", "--json"]);
    let catalog = six_profession_catalog();
    let stats = catalog.stats();
    let runtime = RuntimeStats::count(catalog.skills());
    assert_eq!(value["catalog_total"], stats.skills);
    assert_eq!(value["total"], stats.skills);
    assert_eq!(value["active"], stats.active);
    assert_eq!(value["passive"], stats.passive);
    assert_eq!(value["playable_slice"], runtime.playable_slice);
    assert_eq!(value["control_prototypes"], 0);
    assert_eq!(value["catalog_only"], runtime.catalog_only);
    let professions = value["professions"].as_array().unwrap();
    assert_eq!(professions.len(), stats.professions);
    assert_eq!(
        professions
            .iter()
            .take(6)
            .map(|profession| profession["count"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![49, 62, 58, 56, 55, 51]
    );
    let mut keys = HashSet::new();
    let mut legacy = 0;
    for profession in professions {
        assert_ne!(profession["job"], 10);
        for skill in profession["skills"].as_array().unwrap() {
            let key = skill["key"].as_str().unwrap();
            assert!(keys.insert(key.to_owned()), "duplicate key {key}");
            if skill["legacy"] == true {
                assert_eq!(skill["runtime"], "playable_slice", "{key}");
                legacy += 1;
            } else {
                assert!(!skill["source"].as_str().unwrap().is_empty());
                assert_eq!(
                    skill["runtime"] == "playable_slice",
                    skill["scenario_count"] != 0,
                    "{key}"
                );
            }
            assert!(skill["kind"].is_string());
        }
    }
    assert_eq!(keys.len(), stats.skills);
    assert_eq!(legacy, 331);
    assert!(keys.contains("0:3:103"));
    assert!(keys.contains("1:2:47"));
}

#[test]
fn skills_filters_are_exact_and_searchable() {
    let value = run(&["skills", "--job", "1", "--branch", "2", "--json"]);
    assert_eq!(value["total"], 49);
    assert_eq!(value["professions"].as_array().unwrap().len(), 1);
    assert_eq!(value["professions"][0]["slug"], "striker");
    for skill in value["professions"][0]["skills"].as_array().unwrap() {
        assert_eq!(skill["job"], 1);
        assert_eq!(skill["branch"], 2);
    }

    let active = run(&[
        "skills", "--job", "0", "--branch", "3", "--kind", "active", "--json",
    ]);
    assert_eq!(
        active["active"].as_u64().unwrap() + active["passive"].as_u64().unwrap(),
        active["total"].as_u64().unwrap()
    );
    assert_eq!(active["passive"], 0);

    let searched = run(&["skills", "--job", "0", "--search", "blood sword", "--json"]);
    assert_eq!(searched["total"], 1);
    assert_eq!(searched["professions"][0]["skills"][0]["key"], "0:3:103");
}

#[test]
fn skill_detail_exposes_full_metadata_and_honest_runtime_state() {
    let blood_sword = run(&["skill", "--key", "0:3:103", "--json"]);
    assert_eq!(blood_sword["key"], "0:3:103");
    assert_eq!(blood_sword["name"], "血气之刃");
    assert_eq!(blood_sword["kind"], "active");
    assert_eq!(blood_sword["level"], 38);
    assert_eq!(blood_sword["runtime"]["availability"], "playable_slice");
    assert_eq!(blood_sword["runtime"]["playable"], true);
    assert!(
        blood_sword["manifest"]["levelRows"]
            .as_array()
            .unwrap()
            .len()
            >= 70
    );
    assert!(blood_sword["cases"]["scenarios"].as_array().is_some());
    assert_eq!(
        blood_sword["hashes"]["manifest_sha256"]
            .as_str()
            .unwrap()
            .len(),
        64
    );

    let tiger = run(&[
        "skill", "--job", "1", "--branch", "2", "--id", "47", "--json",
    ]);
    assert_eq!(tiger["name"], "虎啸神拳");
    assert_eq!(tiger["kind"], "active");
    assert_eq!(tiger["kind_source"], "legacy_review");
    assert_eq!(tiger["cases_schema"], "legacy");
    assert!(tiger["cases"]["fixtures"].as_array().is_some());

    let blade = run(&["skill", "--key", "0:4:99", "--json"]);
    assert_eq!(blade["name"], "极炎·裂波剑");
    assert_eq!(blade["runtime"]["availability"], "playable_slice");
    assert_eq!(blade["runtime"]["playable"], true);
    assert!(blade["manifest"]["levelRows"].as_array().unwrap().len() >= 50);

    for (key, name) in [
        ("0:2:1", "格挡"),
        ("0:2:169", "后跳"),
        ("0:2:46", "上挑"),
        ("0:2:8", "三段斩"),
        ("0:2:20", "地裂·波动剑"),
        ("0:2:11", "连突刺"),
        ("0:2:77", "月光斩"),
        ("0:2:64", "十字斩"),
        ("0:2:65", "崩山击"),
        ("0:2:190", "受身蹲伏"),
        ("0:2:5", "鬼斩"),
        ("0:2:16", "银光落刃"),
        ("0:2:175", "跃翔"),
        ("0:2:17", "空中连斩"),
        ("1:2:1", "铁山靠"),
        ("1:2:46", "前踢"),
        ("1:2:5", "上勾拳"),
    ] {
        let item = run(&["skill", "--key", key, "--json"]);
        assert_eq!(item["name"], name);
        assert_eq!(item["runtime"]["availability"], "playable_slice");
        assert_eq!(item["runtime"]["playable"], true);
        assert!(!item["runtime"]["detail"].as_str().unwrap().is_empty());
    }
    let passive = run(&["skill", "--key", "1:2:91", "--json"]);
    assert_eq!(passive["kind"], "passive");
    assert!(
        passive["runtime"]["detail"]
            .as_str()
            .unwrap()
            .contains("被动")
    );
}

#[test]
fn verify_skills_reports_complete_inventory_and_runtime_split() {
    let value = run(&["verify-skills", "--json"]);
    let catalog = six_profession_catalog();
    let stats = catalog.stats();
    let runtime = RuntimeStats::count(catalog.skills());
    assert_eq!(value["ok"], true);
    assert_eq!(value["professions"], stats.professions);
    assert_eq!(value["skills"], stats.skills);
    // Female Infighter includes 27 active and nine passive keys.
    assert_eq!(value["skill_keys"], 3468 + 27 + 9);
    assert_eq!(value["chain_presets"], 67);
    assert_eq!(value["active"], stats.active);
    assert_eq!(value["passive"], stats.passive);
    assert_eq!(value["scenarios"], stats.scenarios);
    assert_eq!(value["legacy_skills"], 331);
    assert_eq!(value["legacy_scenarios"], 427);
    assert_eq!(value["legacy_case_files"], 111);
    assert_eq!(value["playable_slice"], runtime.playable_slice);
    assert_eq!(value["additional_trials"], runtime.playable_slice - 331);
    assert_eq!(value["additional_skills"], stats.skills - 331);
    assert_eq!(value["control_prototypes"], 0);
    assert_eq!(value["catalog_only"], runtime.catalog_only);
}

#[test]
fn unknown_skill_key_fails_instead_of_falling_back() {
    let output = Command::new(env!("CARGO_BIN_EXE_dnf-parity"))
        .args(["skill", "--key", "0:3:999999"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}
