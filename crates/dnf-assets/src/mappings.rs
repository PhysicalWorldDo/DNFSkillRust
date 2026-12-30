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

    const CN_IMAGES: &str = include_str!("../../../scripts/assets/images/cn-character-priest.tsv");
    const CN_SOUNDS: &str = include_str!("../../../scripts/assets/sounds/char-priest_f-cn115.tsv");

    // Check each addition against its source before comparing the original
    // migration inventory. A new route must never mask a changed legacy row.
    fn check_cn_routes(table: Table, manifest: &mut Value) {
        let (key, source) = match table {
            Table::Base => return,
            Table::Images => ("images", CN_IMAGES),
            Table::Sounds => ("sounds", CN_SOUNDS),
        };
        let routes = manifest[key].as_object_mut().unwrap();
        let mut rows = source.lines().skip(1).peekable();
        assert!(rows.peek().is_some());
        for row in rows {
            let mut fields = row.split('\t');
            let path = fields.next().unwrap();
            let npk = fields.next().unwrap();
            let offset = fields.next().unwrap().parse::<usize>().unwrap();
            let size = fields.next().unwrap().parse::<usize>().unwrap();
            assert_eq!(
                routes.remove(path),
                Some(serde_json::json!([npk, offset, size])),
                "{path}"
            );
        }
    }

    #[test]
    fn embedded_tables_keep_the_complete_migration_inventory() {
        let source = Mappings::Embedded;
        let base: BasePacks = source.read(Table::Base).unwrap().unwrap();
        assert_eq!((base.images.len(), base.sounds.len()), (400, 26));
        for (table, key, count) in [
            (Table::Images, "images", 31027),
            (Table::Sounds, "sounds", 5452),
        ] {
            let mut manifest: Value = source.read(table).unwrap().unwrap();
            check_cn_routes(table, &mut manifest);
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
            let mut embedded: Value = Mappings::Embedded.read(table).unwrap().unwrap();
            check_cn_routes(table, &mut embedded);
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
        let body = "character/priest/atequipment/avatar/skin/pg_body0000.img";
        let cn_body = format!("cn/{body}");
        assert_eq!(resources.open_img(body).unwrap().frame_count(), 181);
        assert_eq!(resources.open_img(&cn_body).unwrap().frame_count(), 304);
        assert_ne!(
            resources.locate_image(body),
            resources.locate_image(&cn_body)
        );
        let icon = resources
            .render_image_frame("cn/character/priest/effect/atskillicon.img", 5, 0)
            .unwrap();
        assert!(icon.rgba.chunks_exact(4).any(|pixel| pixel[3] != 0));
        // The overhead BuffStartIcon is different from the shortcut / HUD
        // icon. The original global pack predates the new branch.
        let buff = "common/commoneffect/bufficon.img";
        let cn_buff = format!("cn/{buff}");
        assert_eq!(resources.open_img(buff).unwrap().frame_count(), 167);
        assert_eq!(resources.open_img(&cn_buff).unwrap().frame_count(), 169);
        assert_ne!(
            resources.locate_image(buff),
            resources.locate_image(&cn_buff)
        );
        let crop = resources
            .open_img(&cn_buff)
            .unwrap()
            .decode_frame(168, 0)
            .unwrap();
        assert_eq!((crop.width, crop.height), (26, 26));
        let overhead = resources.render_image_frame(&cn_buff, 168, 0).unwrap();
        assert_eq!((overhead.width, overhead.height), (61, 61));
        for (row, pixels) in crop.rgba.chunks_exact(26 * 4).enumerate() {
            let begin = ((17 + row) * 61 + 17) * 4;
            assert_eq!(pixels, &overhead.rgba[begin..begin + pixels.len()]);
        }
        let gauge = "character/priest/effect/attension/tension.img";
        assert_eq!(resources.open_img(gauge).unwrap().frame_count(), 8);
        for index in 0..8 {
            let image = resources.render_image_frame(gauge, index, 0).unwrap();
            assert!(image.rgba.chunks_exact(4).any(|p| p[3] != 0), "{index}");
        }
        let digits = "cn/common/etc/damagefontskin/damagefont00.img";
        assert_eq!(resources.open_img(digits).unwrap().frame_count(), 79);
        for index in (10..20).chain(50..60) {
            let glyph = resources.render_image_frame(digits, index, 0).unwrap();
            assert!(glyph.rgba.chunks_exact(4).any(|p| p[3] != 0), "{index}");
        }
        // The original common UI has no frame.img and only twelve digits.
        for (name, count) in [
            ("frame", 6),
            ("gauge", 17),
            ("number_color", 13),
            ("number_gray", 13),
        ] {
            let base = format!("character/common/customui/{name}.img");
            let path = format!("cn/{base}");
            assert_ne!(resources.locate_image(&base), resources.locate_image(&path));
            let img = resources.open_img(&path).unwrap();
            assert_eq!(img.frame_count(), count);
            for i in 0..count {
                let frame = img.decode_frame(i, 0).unwrap();
                assert!(frame.rgba.chunks_exact(4).any(|p| p[3] != 0), "{path}/{i}");
            }
        }
        // 109015602 Stay_Training.act substitutes the second phase skin.
        let skasa = "cn/contents/2022/machinerevolution/monster/skasa/skasa_p2.img";
        let img = resources.open_img(skasa).unwrap();
        for index in 0..10 {
            let frame = img.decode_frame(index, 0).unwrap();
            assert!(frame.rgba.chunks_exact(4).any(|p| p[3] != 0), "{index}");
        }
        // Training-room idle, hit, airborne, landing and stand-up cells.
        let goblin = resources
            .open_img("cn/monster/timegate/topsecretarea/hmecagoblin.img")
            .unwrap();
        for index in [0, 6, 7, 8, 9, 10, 11] {
            let cell = goblin.decode_frame(index, 0).unwrap();
            assert!(cell.rgba.chunks_exact(4).any(|p| p[3] != 0), "{index}");
        }
        for (path, count) in [
            ("cn/map/village/aganzo/aganzo_chair.img", 1),
            ("cn/map/timegate/formacartel/formacartel_tablechair.img", 1),
            ("cn/map/act6/temptation/breakableobject/ratstrashbox.img", 6),
            ("cn/monster/dollmaster/masterdogri.img", 13),
        ] {
            assert_eq!(resources.open_img(path).unwrap().frame_count(), count);
            for index in 0..count {
                let sprite = resources.render_image_frame(path, index, 0).unwrap();
                assert!(
                    sprite.rgba.chunks_exact(4).any(|p| p[3] != 0),
                    "{path} {index}"
                );
            }
        }
        // The CN doll is narrower. A base-pack fallback would still open
        // successfully but would draw a different animation on the platform.
        for (path, width) in [
            ("monster/dollmaster/masterdogri.img", 70),
            ("cn/monster/dollmaster/masterdogri.img", 64),
        ] {
            let frame = resources.render_image_frame(path, 0, 0).unwrap();
            assert_eq!(frame.frame.width, width);
        }
        for row in CN_SOUNDS.lines().skip(1) {
            let (path, _) = row.split_once('\t').unwrap();
            assert!(resources.find_audio(path).is_some(), "{path}");
        }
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
