use std::process::Command;

use serde_json::Value;

fn summary(args: &[&str]) -> Value {
    let exe = env!("CARGO_BIN_EXE_dnf-parity");
    let output = Command::new(exe)
        .arg("trace")
        .args(args)
        .arg("--summary")
        .output()
        .expect("spawn dnf-parity trace");
    assert!(
        output.status.success(),
        "trace failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout
        .lines()
        .last()
        .expect("trace output has a summary line");
    let value: Value = serde_json::from_str(last).expect("summary is JSON");
    assert_eq!(value["kind"], "StateSummary");
    value
}

#[test]
fn trace_summary_reports_still_state() {
    let value = summary(&[
        "--variant",
        "0",
        "--target-x",
        "100",
        "--until-ms",
        "900",
        "--still",
    ]);
    assert_eq!(value["actor_x"], 0.0);
    assert_eq!(value["object_origin_x"], 170.0);
    assert_eq!(value["actor_hp"], 10000.0);
    assert_eq!(value["cooldown_ready_at_ms"], 18000.0);
}

#[test]
fn trace_summary_reports_vp2_hp_after_heal() {
    let value = summary(&[
        "--variant",
        "2",
        "--target-x",
        "100",
        "--until-ms",
        "900",
        "--hp",
        "5000",
    ]);
    assert_eq!(value["actor_hp"], 5850.0);
    assert_eq!(value["cooldown_ready_at_ms"], 18000.0);
    assert_eq!(value["object_origin_x"], 195.0);
}

#[test]
fn scripts_inspects_both_namespaces_without_a_resource_tree() {
    let output = Command::new(env!("CARGO_BIN_EXE_dnf-parity"))
        .arg("scripts")
        .env_remove("DNF_RESOURCE_ROOT")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains("professions bindings="), "{report}");
    assert!(report.contains("scripts motions="), "{report}");
}
