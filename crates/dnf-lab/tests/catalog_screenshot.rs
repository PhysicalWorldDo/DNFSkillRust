use std::path::PathBuf;
use std::process::Command;

#[test]
#[ignore = "opens a native window, run only when an interactive check is requested"]
fn catalog_window_screenshot_exits_successfully() {
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/115us");
    if !resources.join("ImagePacks2").is_dir() || !resources.join("SoundPacks").is_dir() {
        eprintln!("SKIP catalog screenshot test: local resources missing");
        return;
    }
    let exe = env!("CARGO_BIN_EXE_dnf-skill-lab");
    let dir = std::env::temp_dir().join(format!("dnf-lab-catalog-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let output = dir.join("catalog.png");
    let status = Command::new(exe)
        .env("DNF_RESOURCE_ROOT", &resources)
        .env("DNF_LAB_SCREENSHOT", &output)
        .env("DNF_LAB_FREEZE_ROOM", "1")
        .env("DNF_LAB_ROOM_MS", "150")
        .env("DNF_LAB_TRIAL_MS", "650")
        .env("DNF_LAB_TARGET_X", "100")
        .env("DNF_LAB_VARIANT", "0")
        .env("DNF_LAB_CATALOG", "1")
        .env("DNF_LAB_NO_AUDIO", "1")
        .env("DNF_RENDER_SERIAL", "1")
        .env_remove("DNF_LAB_AUTOPLAY")
        .env_remove("DNF_LAB_DEBUG")
        .env_remove("DNF_LAB_TRACE")
        .env_remove("DNF_LAB_STILL")
        .env_remove("DNF_LAB_HP")
        .status()
        .expect("spawn dnf-skill-lab with catalog window");
    assert!(status.success(), "catalog screenshot run failed: {status}");
    let bytes = std::fs::read(&output).expect("catalog screenshot was written");
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(
        bytes.len() > 100_000,
        "catalog window screenshot is unexpectedly tiny"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
