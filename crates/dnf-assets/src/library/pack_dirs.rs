use super::LibraryError;
use crate::mappings::Mappings;
use crate::route::{BasePacks, PackKind, Table};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackDirs {
    pub images: PathBuf,
    pub sounds: PathBuf,
}

impl PackDirs {
    pub fn defaults(root: &Path) -> Self {
        Self {
            images: root.join("ImagePacks2"),
            sounds: root.join("SoundPacks"),
        }
    }

    pub(crate) fn job_overrides(&self) -> Self {
        let override_or = |key, default: &Path| {
            std::env::var_os(key)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| default.to_owned())
        };
        Self {
            images: override_or("DNF_JOB_PACK_ROOT", &self.images),
            sounds: override_or("DNF_JOB_SOUND_PACK_ROOT", &self.sounds),
        }
    }
}

/// A single flat inventory per folder, preserving the actual case on disk.
/// Manifest strings are lookup keys only, never paths joined to the folder.
pub(crate) struct PackFiles {
    dir: PathBuf,
    label: &'static str,
    files: HashMap<String, PathBuf>,
}

impl PackFiles {
    #[cfg(test)]
    pub(crate) fn fixture(name: &str) -> Self {
        Self {
            dir: PathBuf::new(),
            label: "测试",
            files: HashMap::from([(name.to_ascii_lowercase(), PathBuf::from(name))]),
        }
    }

    pub(crate) fn scan(dir: &Path, kind: PackKind) -> Result<Self, LibraryError> {
        let label = match kind {
            PackKind::Images => "图片",
            PackKind::Sounds => "音效",
        };
        let invalid = |reason: String| LibraryError::PackDirectory {
            path: dir.to_owned(),
            reason: format!("{label}目录{reason}"),
        };
        let io = |err: std::io::Error| invalid(format!("读取失败，{err}"));
        let mut files = HashMap::new();
        for entry in std::fs::read_dir(dir).map_err(io)? {
            let entry = entry.map_err(io)?;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !name.ends_with(".npk") || !entry.file_type().map_err(io)?.is_file() {
                continue;
            }
            if files.insert(name.clone(), entry.path()).is_some() {
                return Err(invalid(format!("有大小写重复的文件 {name}")));
            }
        }
        if files.is_empty() {
            return Err(invalid("中未找到 NPK 文件".into()));
        }
        Ok(Self {
            dir: dir.to_owned(),
            label,
            files,
        })
    }

    pub(crate) fn resolve(&self, name: &str) -> Result<PathBuf, LibraryError> {
        let key = name.to_ascii_lowercase();
        if name.contains(['/', '\\', ':', '\0']) || !key.ends_with(".npk") {
            return Err(self.error(format!("清单包含无效的文件名 {name}")));
        }
        self.files
            .get(&key)
            .cloned()
            .ok_or_else(|| self.error(format!("目录缺少 {name}，请确认资源版本及所选文件夹")))
    }

    fn error(&self, reason: String) -> LibraryError {
        LibraryError::PackDirectory {
            path: self.dir.clone(),
            reason: format!("{}{reason}", self.label),
        }
    }

    fn base(&self, names: Option<&[String]>) -> Result<Vec<PathBuf>, LibraryError> {
        // Old bundles contained only base packs in these two directories.
        let mut files = match names {
            Some([]) => return Err(self.error("基础包清单为空".into())),
            Some(names) => names
                .iter()
                .map(|name| self.resolve(name))
                .collect::<Result<Vec<_>, _>>()?,
            None => self.files.values().cloned().collect(),
        };
        files.sort();
        if files.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(self.error("基础包清单重复引用同一文件".into()));
        }
        Ok(files)
    }
}

pub(super) struct PackSources {
    pub base_images: Vec<PathBuf>,
    pub base_sounds: Vec<PathBuf>,
    pub images: PackFiles,
    pub sounds: PackFiles,
}

impl PackSources {
    pub fn read(
        source: Mappings<'_>,
        dirs: &PackDirs,
        jobs: &PackDirs,
    ) -> Result<Self, LibraryError> {
        let base = source.read::<BasePacks>(Table::Base)?;
        let mut images = PackFiles::scan(&dirs.images, PackKind::Images)?;
        let mut sounds = PackFiles::scan(&dirs.sounds, PackKind::Sounds)?;
        let base_images = images.base(base.as_ref().map(|list| list.images.as_slice()))?;
        let base_sounds = sounds.base(base.as_ref().map(|list| list.sounds.as_slice()))?;
        if dirs.images != jobs.images {
            images = PackFiles::scan(&jobs.images, PackKind::Images)?;
        }
        if dirs.sounds != jobs.sounds {
            sounds = PackFiles::scan(&jobs.sounds, PackKind::Sounds)?;
        }
        Ok(Self {
            base_images,
            base_sounds,
            images,
            sounds,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::ResourceLibrary;
    use std::fs;

    #[test]
    fn only_basenames_from_the_selected_folder_can_match() {
        let files = PackFiles::fixture("sprite_one.NPK");
        assert_eq!(
            files.resolve("Sprite_ONE.npk").unwrap(),
            Path::new("sprite_one.NPK")
        );
        for name in [
            "../sprite_one.NPK",
            r"sub\sprite_one.NPK",
            "x:sprite_one.NPK",
            "sprite_one.npk.exe",
            "sprite_other.npk",
        ] {
            assert!(files.resolve(name).is_err());
        }
        assert!(files.base(Some(&[])).is_err());
        assert!(
            files
                .base(Some(&["sprite_one.npk".into(), "sprite_one.NPK".into()]))
                .is_err()
        );
    }

    #[test]
    fn portable_dirs_validate_both_indexes_without_opening_packs() {
        let root = std::env::temp_dir().join(format!("dnf-pack-dirs-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dirs = PackDirs {
            images: root.join("自选 图片"),
            sounds: root.join("自选 音效"),
        };
        let jobs = root.join("job-assets");
        for dir in [&dirs.images, &dirs.sounds, &jobs] {
            fs::create_dir(dir).unwrap();
        }
        let validate = || ResourceLibrary::validate_pack_dirs(&root, &dirs);
        assert!(validate().is_err());
        // Only names matter to validation. These marker files are not archives.
        for name in ["sprite_base.NPK", "sprite_extra.npk", "unused.npk"] {
            fs::write(dirs.images.join(name), []).unwrap();
        }
        fs::write(dirs.sounds.join("sounds_base.npk"), []).unwrap();
        let legacy = PackSources::read(Mappings::Legacy(&root), &dirs, &dirs).unwrap();
        assert_eq!(legacy.base_images.len(), 3);
        fs::write(
            root.join("base-packs.json"),
            r#"{"images":["sprite_base.npk"],"sounds":["sounds_base.npk"]}"#,
        )
        .unwrap();
        fs::write(
            jobs.join("images.json"),
            r#"{"schema":1,"pack_root":"Z:/old-client","images":{"extra.img":["sprite_extra.NPK",10,12]}}"#,
        )
        .unwrap();
        fs::write(
            jobs.join("sounds.json"),
            r#"{"schema":1,"sounds":{"sounds/char/test.ogg":["sounds_char_extra.npk",20,15]}}"#,
        )
        .unwrap();
        let missing = validate().unwrap_err().to_string();
        assert!(missing.contains("sounds_char_extra.npk"), "{missing}");
        fs::write(dirs.sounds.join("sounds_char_extra.NPK"), []).unwrap();
        validate().unwrap();
        let sources = PackSources::read(Mappings::Legacy(&root), &dirs, &dirs).unwrap();
        assert_eq!(sources.base_images, [dirs.images.join("sprite_base.NPK")]);
        assert_eq!(sources.base_sounds, [dirs.sounds.join("sounds_base.npk")]);
        let swapped = PackDirs {
            images: dirs.sounds.clone(),
            sounds: dirs.images.clone(),
        };
        assert!(ResourceLibrary::validate_pack_dirs(&root, &swapped).is_err());
        assert!(ResourceLibrary::validate_pack_dirs(&root, &PackDirs::defaults(&root)).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
