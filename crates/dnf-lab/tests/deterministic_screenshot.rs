use std::path::PathBuf;
use std::process::Command;

#[test]
#[ignore = "opens a native window, run only when an interactive check is requested"]
fn frozen_room_screenshots_are_byte_identical() {
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/115us");
    if !resources.join("ImagePacks2").is_dir() || !resources.join("SoundPacks").is_dir() {
        eprintln!("SKIP deterministic screenshot test: local resources missing");
        return;
    }
    let exe = env!("CARGO_BIN_EXE_dnf-skill-lab");
    let dir = std::env::temp_dir().join(format!("dnf-lab-determinism-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut outputs = Vec::new();
    for (suffix, serial) in [("a", false), ("b", false), ("serial", true)] {
        let output = dir.join(format!("shot-{suffix}.png"));
        let mut command = Command::new(exe);
        command
            .env("DNF_RESOURCE_ROOT", &resources)
            .env("DNF_LAB_SCREENSHOT", &output)
            .env("DNF_LAB_FREEZE_ROOM", "1")
            .env("DNF_LAB_ROOM_MS", "150")
            .env("DNF_LAB_TRIAL_MS", "650")
            .env("DNF_LAB_TARGET_X", "100")
            .env("DNF_LAB_VARIANT", "0")
            .env_remove("DNF_LAB_AUTOPLAY")
            .env_remove("DNF_LAB_DEBUG")
            .env_remove("DNF_LAB_TRACE")
            .env_remove("DNF_LAB_STILL")
            .env_remove("DNF_LAB_HP")
            .env_remove("DNF_LAB_NO_AUDIO");
        if serial {
            command.env("DNF_RENDER_SERIAL", "1");
        } else {
            command.env_remove("DNF_RENDER_SERIAL");
        }
        let status = command
            .status()
            .expect("spawn dnf-skill-lab for screenshot");
        assert!(status.success(), "screenshot run {suffix} failed: {status}");
        outputs.push(std::fs::read(&output).unwrap());
    }
    assert_eq!(outputs[0], outputs[1], "frozen-room screenshots differ");
    assert_eq!(
        outputs[0], outputs[2],
        "parallel and serial band renders differ"
    );
    assert!(outputs[0].starts_with(&[0x89, b'P', b'N', b'G']));
    let _ = std::fs::remove_dir_all(&dir);
}
