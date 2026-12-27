//! Save user choices atomically. Directory resolution is shared with dnf-parity.
use anyhow::{Context, Result};
use dnf_assets::library::PackDirs;
use dnf_assets::pack_settings::Settings;
pub(super) use dnf_assets::pack_settings::{config_path, load, resolve};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

// The common prefix includes the volume or UNC share. A different volume
// cannot be represented by a relative path.
fn portable(base: &Path, path: &Path, default: &Path) -> Result<String> {
    if path == default {
        return Ok(String::new());
    }
    let common = base
        .components()
        .zip(path.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut result = PathBuf::new();
    if common == 0 {
        result.push(path);
    } else {
        for _ in base.components().skip(common) {
            result.push("..");
        }
        result.extend(path.components().skip(common));
        if result.as_os_str().is_empty() {
            result.push(".");
        }
    }
    result
        .into_os_string()
        .into_string()
        .map_err(|_| anyhow::anyhow!("无法保存非 Unicode 资源路径"))
}

pub(super) fn save(file: &Path, root: &Path, dirs: &PackDirs) -> Result<()> {
    let base = file.parent().context("无法定位资源设置目录")?;
    let defaults = PackDirs::defaults(root);
    let settings = Settings {
        images: portable(base, &dirs.images, &defaults.images)?,
        sounds: portable(base, &dirs.sounds, &defaults.sounds)?,
    };
    let data = serde_json::to_vec_pretty(&settings)?;
    let tmp = file.with_extension(format!("tmp-{}", std::process::id()));
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .with_context(|| format!("无法创建临时资源设置 {}", tmp.display()))?;
    let result = (|| {
        output.write_all(&data)?;
        output.sync_all()?;
        drop(output);
        fs::rename(&tmp, file)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.with_context(|| format!("无法保存资源设置 {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_follow_the_program_and_defaults_follow_the_resource_root() -> Result<()> {
        let base = std::env::temp_dir().join(format!("dnf-pack-settings-{}", std::process::id()));
        fs::create_dir(&base)?;
        let file = base.join("DNFSkillRust.paths.json");
        let root = base.join("resources/115us");
        assert_eq!(load(&file, &root)?, PackDirs::defaults(&root));
        let dirs = resolve(&file, &root, "  ./素材 图片  ", "")?;
        assert_eq!(dirs.images, base.join("素材 图片"));
        assert_eq!(dirs.sounds, root.join("SoundPacks"));
        save(&file, &root, &dirs)?;
        let saved: Settings = serde_json::from_slice(&fs::read(&file)?)?;
        assert_eq!(saved.images, "素材 图片");
        assert!(saved.sounds.is_empty());
        let moved = base.join("移动后");
        let changed_root = moved.join("other");
        let after = resolve(
            &moved.join("paths.json"),
            &changed_root,
            &saved.images,
            &saved.sounds,
        )?;
        assert_eq!(after.images, moved.join("素材 图片"));
        assert_eq!(after.sounds, changed_root.join("SoundPacks"));
        save(&file, &root, &PackDirs::defaults(&root))?;
        assert_eq!(
            load(&file, &changed_root)?,
            PackDirs::defaults(&changed_root)
        );
        fs::write(&file, b"{")?;
        assert!(load(&file, &root).is_err());
        fs::remove_file(file)?;
        fs::remove_dir(base)?;
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn same_volume_siblings_and_other_drives() -> Result<()> {
        let base = Path::new(r"E:\Lab");
        let file = base.join("paths.json");
        let root = base.join("resources/115us");
        let dirs = resolve(&file, &root, r"..\自定义\img2", r"F:\声音")?;
        assert_eq!(dirs.images, Path::new(r"E:\自定义\img2"));
        assert_eq!(portable(base, &dirs.images, &root)?, r"..\自定义\img2");
        assert_eq!(portable(base, &dirs.sounds, &root)?, r"F:\声音");
        for invalid in [r"C:img", r"\sound", "/img"] {
            assert!(resolve(&file, &root, invalid, "").is_err());
        }
        Ok(())
    }
}
