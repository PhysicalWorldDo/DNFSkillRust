//! Explicit hardware regression. A software fallback must fail this test.
use serde_json::json;
use std::{fs, path::PathBuf, process::Command};

#[test]
#[ignore = "requires local 115us assets and a hardware Vulkan adapter"]
fn gpu_matches_each_byte_of_the_reference_scene() {
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/115us");
    let dir = std::env::temp_dir().join(format!("dnf-gpu-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let config = dir.join("capture.json");
    let mut requests = Vec::new();
    let mut count = 0;
    for (key, variant, times) in [
        ("0:1:97", 0, &[180, 650, 880, 1110][..]),
        ("0:1:97", 2, &[1800, 3500, 5300]),
        ("0:3:103", 0, &[450, 480, 650, 720]),
        ("0:4:99", 0, &[327, 634, 1110]),
        ("2:1:338", 0, &[1950, 4050, 4890, 5700]),
    ] {
        let i = requests.len();
        let options = if key == "2:1:338" {
            json!({"variant":0, "dir":1, "level":4, "stepMs":4.1682,
                   "targets":[{"mode":"lock","x":713,"y":255}],"x":613,"y":255,"z":0})
        } else {
            json!({"variant":variant,"seed":20261220,"targets":[{"dx":100,"mode":"bag"}]})
        };
        count += times.len();
        requests.push(json!({
            "scenario":{"key":key,"options":options,"until":9500.0,
                "inputs":[{"time":0.0,"key":"A","down":true},{"time":39.0,"key":"A","down":false}]},
            "room_ms":0, "trial_camera":true, "compact":true,
            "times_100ns":times.iter().map(|ms|ms*10_000).collect::<Vec<_>>(),
            "output":dir.join(format!("{i}.rga")),
            "report":dir.join(format!("{i}.json")),
        }));
    }
    fs::write(&config, serde_json::to_vec(&requests).unwrap()).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_dnf-skill-lab"))
        .env("DNF_RESOURCE_ROOT", resources)
        .env("DNF_LAB_CAPTURE", config)
        .env("DNF_LAB_CAPTURE_GPU", "verify")
        .env("WGPU_BACKEND", "vulkan")
        .output();
    fs::remove_dir_all(&dir).unwrap();
    let output = run.unwrap();
    let trace = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{trace}");
    assert!(
        trace.contains(&format!("GPU frames={count} verify=true mismatches=0")),
        "{trace}"
    );
}
