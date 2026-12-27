//! Print input scenarios. The old Node reference only supports --legacy.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let legacy = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--legacy" => true,
        _ => return Err("usage: scenarios [--legacy]".into()),
    };
    for scene in dnf_runtime::Scenario::all() {
        let scene = scene?;
        if !legacy || dnf_catalog::legacy_catalog().find(scene.key).is_some() {
            println!("{}", serde_json::to_string(&scene)?);
        }
    }
    Ok(())
}
