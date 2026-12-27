//! Production always uses the build outputs. Only explicitly selected legacy
//! readers and command-line compatibility checks may read external JSON.
use crate::library::LibraryError;
use crate::route::Table;
use flate2::read::ZlibDecoder;
use serde::de::DeserializeOwned;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum Mappings<'a> {
    Embedded,
    Legacy(&'a Path),
}

impl<'a> Mappings<'a> {
    pub fn for_tools(root: &'a Path) -> Self {
        if root.join(Table::Base.filename()).is_file() {
            Self::Legacy(root)
        } else {
            Self::Embedded
        }
    }

    pub fn path(self, table: Table) -> PathBuf {
        match self {
            Self::Embedded => Path::new("embedded").join(table.filename()),
            Self::Legacy(root) => root.join(table.filename()),
        }
    }

    pub fn read<T: DeserializeOwned>(self, table: Table) -> Result<Option<T>, LibraryError> {
        let invalid = |reason| LibraryError::JobManifest {
            path: self.path(table),
            reason,
        };
        let bytes = match self {
            Self::Embedded => {
                let block: &[u8] = match table {
                    Table::Base => include_bytes!(concat!(env!("OUT_DIR"), "/base-packs.json.z")),
                    Table::Images => {
                        include_bytes!(concat!(env!("OUT_DIR"), "/job-assets/images.json.z"))
                    }
                    Table::Sounds => {
                        include_bytes!(concat!(env!("OUT_DIR"), "/job-assets/sounds.json.z"))
                    }
                };
                let mut bytes = Vec::new();
                ZlibDecoder::new(block)
                    .read_to_end(&mut bytes)
                    .map_err(|e| invalid(e.to_string()))?;
                bytes
            }
            Self::Legacy(_) => match std::fs::read(self.path(table)) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(invalid(e.to_string())),
                Ok(bytes) => bytes,
            },
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| invalid(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{PackDirs, ResourceLibrary};
    use crate::route::BasePacks;
    use serde_json::Value;
    use std::fs;

    #[test]
    fn embedded_tables_keep_the_complete_migration_inventory() {
        let source = Mappings::Embedded;
        let base: BasePacks = source.read(Table::Base).unwrap().unwrap();
        assert_eq!((base.images.len(), base.sounds.len()), (400, 26));
        for (table, key, count) in [
            (Table::Images, "images", 31027),
            (Table::Sounds, "sounds", 5452),
        ] {
            let manifest: Value = source.read(table).unwrap().unwrap();
            assert_eq!(manifest["schema"], 1);
            assert_eq!(manifest[key].as_object().unwrap().len(), count);
            assert!(manifest.get("pack_root").is_none());
        }
    }

    #[test]
    fn embedded_mapping_ignores_legacy_json_and_rejects_incomplete_folders() {
        let root = std::env::temp_dir().join(format!("dnf-embedded-dirs-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dirs = PackDirs::defaults(&root);
        fs::create_dir(&dirs.images).unwrap();
        fs::create_dir(&dirs.sounds).unwrap();
        let base: BasePacks = Mappings::Embedded.read(Table::Base).unwrap().unwrap();
        fs::write(dirs.images.join(&base.images[0]), []).unwrap();
        fs::write(dirs.sounds.join(&base.sounds[0]), []).unwrap();
        assert!(matches!(Mappings::for_tools(&root), Mappings::Embedded));
        fs::write(root.join("base-packs.json"), b"invalid").unwrap();
        assert!(matches!(Mappings::for_tools(&root), Mappings::Legacy(_)));
        let missing = ResourceLibrary::validate_embedded(&dirs).unwrap_err();
        assert!(missing.to_string().contains(&base.images[1]));
        let swapped = PackDirs {
            images: dirs.sounds,
            sounds: dirs.images,
        };
        let wrong = ResourceLibrary::validate_embedded(&swapped).unwrap_err();
        assert!(wrong.to_string().contains(&base.images[0]));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "requires the preserved legacy metadata in DNF_LEGACY_ASSET_ROOT"]
    fn embedded_mapping_matches_every_legacy_route() {
        let root = PathBuf::from(std::env::var_os("DNF_LEGACY_ASSET_ROOT").unwrap());
        let disk = Mappings::Legacy(&root);
        for table in [Table::Base, Table::Images, Table::Sounds] {
            let mut expected: Value = disk.read(table).unwrap().unwrap();
            expected.as_object_mut().unwrap().remove("pack_root");
            let embedded: Value = Mappings::Embedded.read(table).unwrap().unwrap();
            assert!(embedded == expected, "mismatch in {}", table.filename());
        }
    }

    #[test]
    #[ignore = "requires both NPK directories in DNF_RESOURCE_ROOT"]
    fn embedded_mapping_opens_npk_only() {
        let root = PathBuf::from(std::env::var_os("DNF_RESOURCE_ROOT").unwrap());
        let dirs = PackDirs::defaults(&root);
        ResourceLibrary::validate_embedded(&dirs).unwrap();
        let resources = ResourceLibrary::open_embedded(&dirs).unwrap();
        assert!(
            resources
                .locate_image("character/gunner/equipment/avatar/skin/gn_body0004.img")
                .is_some()
        );
        assert!(
            resources
                .find_audio("sounds/char/archer/ar_acrobatic_raid_01.ogg")
                .is_some()
        );
    }
}
