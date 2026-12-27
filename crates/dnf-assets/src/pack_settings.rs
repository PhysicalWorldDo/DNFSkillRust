//! Resolve saved NPK directories relative to the executable.
use crate::library::PackDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, ErrorKind, Result},
    path::{Component, Path, PathBuf},
};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub images: String,
    pub sounds: String,
}

pub fn resource_root() -> PathBuf {
    if let Some(path) = std::env::var_os("DNF_RESOURCE_ROOT").filter(|p| !p.is_empty()) {
        return std::path::absolute(&path).unwrap_or_else(|_| PathBuf::from(path));
    }
    // A copied release must not silently pick up the developer's working tree.
    let sibling = std::env::current_exe()
        .map(|exe| exe.with_file_name("resources").join("115us"))
        .unwrap_or_else(|_| PathBuf::from("resources/115us"));
    if sibling.is_dir() {
        return sibling;
    }
    // Cargo sets the crate directory for local runs and tests.
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .and_then(|p| {
            p.ancestors()
                .nth(2)
                .map(|repo| repo.join("resources/115us"))
        })
        .unwrap_or(sibling)
}

pub fn config_path() -> Result<PathBuf> {
    Ok(std::env::current_exe()
        .map_err(|e| io::Error::new(e.kind(), format!("无法定位程序目录 {e}")))?
        .with_file_name("DNFSkillRust.paths.json"))
}

pub fn load(file: &Path, root: &Path) -> Result<PackDirs> {
    let bytes = match fs::read(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(PackDirs::defaults(root)),
        result => result.map_err(|e| {
            io::Error::new(e.kind(), format!("无法读取资源设置 {} {e}", file.display()))
        })?,
    };
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let settings: Settings = serde_json::from_slice(bytes).map_err(|e| {
        io::Error::new(
            ErrorKind::InvalidData,
            format!("资源设置格式错误 {} {e}", file.display()),
        )
    })?;
    resolve(file, root, &settings.images, &settings.sounds)
}

pub fn resolve(file: &Path, root: &Path, images: &str, sounds: &str) -> Result<PackDirs> {
    let base = file
        .parent()
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "无法定位资源设置目录"))?;
    let defaults = PackDirs::defaults(root);
    let directory = |label: &str, value: &str, default: PathBuf| -> Result<PathBuf> {
        let path = Path::new(value.trim());
        if path.as_os_str().is_empty() {
            return Ok(default);
        }
        // A drive-relative path such as C:img can silently depend on a different
        // working directory. A single leading slash similarly drops the base.
        let prefixed = matches!(
            path.components().next(),
            Some(Component::Prefix(_) | Component::RootDir)
        );
        if !path.is_absolute() && prefixed {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!("{label}目录请使用完整路径或相对于程序目录的路径"),
            ));
        }
        std::path::absolute(base.join(path))
            .map_err(|e| io::Error::new(e.kind(), format!("{label}目录路径无效 {e}")))
    };
    Ok(PackDirs {
        images: directory("图片", images, defaults.images)?,
        sounds: directory("音效", sounds, defaults.sounds)?,
    })
}

/// Resolve both NPK folders for the current executable. This lookup never
/// needs the script tree, old manifests, or developer tools.
pub fn configured() -> Result<PackDirs> {
    load(&config_path()?, &resource_root())
}
