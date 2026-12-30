//! Supply local digit pixels to the CN floating-damage probes. Use
//! `--all` to compare a multi-digit value instead of a pair of ones.
//! Keep the cropped source pixels. Canvas padding is not part of the glyph.
use dnf_assets::library::{PackDirs, ResourceLibrary};
use serde_json::json;
use std::{env, error::Error, io, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut all = false;
    let mut path = None;
    for arg in env::args_os().skip(1) {
        if arg == "--all" {
            all = true;
        } else if path.replace(arg).is_some() {
            return Err("expected one resource root and optional --all".into());
        }
    }
    let root = path
        .or_else(|| env::var_os("DNF_RESOURCE_ROOT"))
        .ok_or("supply the local resource root or set DNF_RESOURCE_ROOT")?;
    let library = ResourceLibrary::open_embedded(&PackDirs::defaults(&PathBuf::from(root)))?;
    let source = "cn/common/etc/damagefontskin/damagefont00.img";
    let font = library.open_img(source)?;
    let mut digits = Vec::new();
    for index in (10..20).chain(50..60).filter(|i| all || i % 10 == 1) {
        let image = font.decode_frame(index, 0)?;
        digits.push(json!({
            "index": index,
            "width": image.width,
            "height": image.height,
            "rgba": image.rgba,
        }));
    }
    serde_json::to_writer(
        io::stdout().lock(),
        &json!({"source": source, "digits": digits}),
    )?;
    Ok(())
}
