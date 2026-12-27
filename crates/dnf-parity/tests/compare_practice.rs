use std::path::PathBuf;
use std::process::Command;

#[test]
fn all_blood_sword_variants_pass_the_old_practice_comparator() {
    let Some(dir) = std::env::var_os("DNF_LEGACY_ROOT") else {
        eprintln!("SKIP old practice comparison without DNF_LEGACY_ROOT");
        return;
    };
    let practice = PathBuf::from(dir).join("0/103/3/practice.json");
    let exe = env!("CARGO_BIN_EXE_dnf-parity");
    for variant in ["0", "1", "2"] {
        let output = Command::new(exe)
            .arg("compare-practice")
            .arg("--practice")
            .arg(&practice)
            .arg("--variant")
            .arg(variant)
            .output()
            .expect("spawn dnf-parity compare-practice");
        assert!(
            output.status.success(),
            "variant {variant} failed:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains(&format!("PASS variant={variant}")),
            "{stdout}"
        );
    }
}
