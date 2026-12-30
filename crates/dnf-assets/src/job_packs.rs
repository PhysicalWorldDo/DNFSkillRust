//! Optional, read-only local extension. Only explicitly indexed images
//! and skill sounds may use external packs. Existing routes always win.
use crate::img::ImgError;
use crate::library::{ArchiveLocation, LibraryError, PackFiles};
use crate::mappings::Mappings;
use crate::npk::{NpkArchive, NpkEntry, normalize_entry_name};
use crate::route::{PackKind, Route};
use serde::{Deserialize, Deserializer, de};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, PartialEq, Eq)]
struct Routes(BTreeMap<String, Route>);

// A regular JSON map silently replaces an earlier route on duplicate keys.
impl<'de> Deserialize<'de> for Routes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> de::Visitor<'de> for Visitor {
            type Value = Routes;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a unique route per entry name")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Routes, A::Error> {
                let mut routes = BTreeMap::new();
                while let Some((key, route)) = map.next_entry::<String, Route>()? {
                    if routes.insert(key, route).is_some() {
                        return Err(de::Error::custom("duplicate job pack route"));
                    }
                }
                Ok(Routes(routes))
            }
        }
        deserializer.deserialize_map(Visitor)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    // Kept for compatibility with indexes built on a different machine.
    #[serde(rename = "pack_root")]
    _legacy_root: Option<String>,
    images: Option<Routes>,
    sounds: Option<Routes>,
}

struct Pack {
    path: PathBuf,
    opened: OnceLock<Result<NpkArchive, String>>,
}

#[derive(Default)]
pub(crate) struct JobPacks {
    packs: Vec<Pack>,
    routes: HashMap<String, (usize, usize, usize)>,
}

// The CN and US packs can contain different frames under the same name.
// Keep both routes distinct until the indexed archive has been selected.
fn archive_entry_name(key: &str) -> &str {
    if key.ends_with(".img") {
        key.strip_prefix("cn/").unwrap_or(key)
    } else {
        key
    }
}

impl JobPacks {
    pub fn open(
        source: Mappings<'_>,
        kind: PackKind,
        files: &PackFiles,
        local: &HashMap<String, ArchiveLocation>,
    ) -> Result<Self, LibraryError> {
        let table = kind.table();
        let invalid = |reason| LibraryError::JobManifest {
            path: source.path(table),
            reason,
        };
        let Some(manifest) = source.read::<Manifest>(table)? else {
            return Ok(Self::default());
        };
        if manifest.schema != 1 {
            return Err(invalid("unsupported schema".into()));
        }
        let routes = match (kind, manifest.images, manifest.sounds) {
            (PackKind::Images, Some(routes), None) | (PackKind::Sounds, None, Some(routes)) => {
                routes
            }
            _ => return Err(invalid("unexpected route type".into())),
        };
        Self::index(kind, routes, files, local).map_err(invalid)
    }

    fn index(
        kind: PackKind,
        routes: Routes,
        files: &PackFiles,
        local: &HashMap<String, ArchiveLocation>,
    ) -> Result<Self, String> {
        let mut index = Self::default();
        let mut packs = HashMap::new();
        for (key, (name, offset, size)) in routes.0 {
            if !kind.valid_route(&key, &name, offset, size) {
                return Err(format!("invalid route for {key}: {name}"));
            }
            if local.contains_key(&key) {
                continue;
            }
            let id = match packs.entry(name) {
                std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let path = files.resolve(entry.key()).map_err(|e| e.to_string())?;
                    let id = index.packs.len();
                    index.packs.push(Pack {
                        path,
                        opened: OnceLock::new(),
                    });
                    entry.insert(id);
                    id
                }
            };
            index.routes.insert(key, (id, offset, size));
        }
        Ok(index)
    }

    fn lookup(&self, key: &str) -> Result<Option<(usize, &NpkArchive, &NpkEntry)>, String> {
        let Some(&(id, offset, size)) = self.routes.get(key) else {
            return Ok(None);
        };
        let pack = &self.packs[id];
        let archive = pack
            .opened
            .get_or_init(|| NpkArchive::open(&pack.path).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(Clone::clone)?;
        let Some(entry) = archive.find(archive_entry_name(key)) else {
            return Ok(None);
        };
        if (entry.offset, entry.size) != (offset, size) {
            return Err(format!(
                "entry differs from the local index in {}",
                pack.path.display()
            ));
        }
        Ok(Some((id, archive, entry)))
    }

    #[cfg(test)]
    pub fn image(&self, key: &str, base: usize) -> Result<(ArchiveLocation, &[u8]), LibraryError> {
        let (location, archive, entry) = self.image_source(key, base)?;
        Ok((location, archive.read_entry(entry)))
    }

    pub fn image_source(
        &self,
        key: &str,
        base: usize,
    ) -> Result<(ArchiveLocation, &NpkArchive, &NpkEntry), LibraryError> {
        let (id, archive, entry) = self
            .lookup(key)
            .map_err(|message| LibraryError::Image {
                path: key.to_owned(),
                source: ImgError(message),
            })?
            .ok_or_else(|| LibraryError::ImageNotFound(key.to_owned()))?;
        Ok((
            ArchiveLocation {
                archive: base + id,
                entry: entry.index,
            },
            archive,
            entry,
        ))
    }

    // The NPK reader also supports sprite aliases. Never use them for sounds.
    fn sound_entry(&self, key: &str) -> Option<(&NpkArchive, &NpkEntry)> {
        let (_, archive, entry) = self.lookup(key).ok()??;
        (normalize_entry_name(&entry.name) == key).then_some((archive, entry))
    }

    pub fn sound(&self, key: &str) -> Option<(&[u8], &Path)> {
        let (archive, entry) = self.sound_entry(key)?;
        Some((archive.read_entry(entry), archive.path()))
    }

    pub fn pack_count(&self) -> usize {
        self.packs.len()
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{valid_pack, valid_sound};

    fn audit_index(root: &Path, kind: PackKind) -> JobPacks {
        let dirs = crate::library::PackDirs::defaults(root).job_overrides();
        let dir = match kind {
            PackKind::Sounds => dirs.sounds,
            PackKind::Images => dirs.images,
        };
        let files = PackFiles::scan(&dir, kind).unwrap();
        JobPacks::open(Mappings::for_tools(root), kind, &files, &HashMap::new()).unwrap()
    }

    #[test]
    fn only_exact_skill_sound_paths_and_matching_packs_are_allowed() {
        let key = "sounds/char/archer/skill_01.ogg";
        let pack = "sounds_char_archer.npk";
        assert!(valid_sound(key, pack));
        for name in [
            "skill_01.ogg",
            "sounds/char/../skill_01.ogg",
            "sounds/char/skill_01.ogg.exe",
            "/sounds/char/test.ogg",
            "sounds/char/bgm/test.ogg",
            "sounds/char/music.ogg",
            "sounds/char/SKILL_01.ogg",
            "sounds/music/a.ogg",
            "sounds/char/foo%02d.ogg",
            "sounds/char//skill.ogg",
            "sounds/char/a\\b.ogg",
        ] {
            assert!(!valid_sound(name, pack), "{name}");
        }
        for name in [
            "sounds_bgm_x.npk",
            "sounds_char_../x.npk",
            "sounds_mon_x.npk",
            "sounds_char_a:n.npk",
            "sounds_char_music.npk",
        ] {
            assert!(!valid_sound(key, name), "{name}");
        }
    }

    #[test]
    fn duplicate_routes_are_rejected_and_local_packs_win() {
        assert!(serde_json::from_str::<Routes>(r#"{"a":["x",1,2],"a":["y",3,4]}"#).is_err());
        let key = "sounds/char/archer/skill.ogg";
        let routes = || {
            Routes(BTreeMap::from([(
                key.into(),
                ("sounds_char_archer.npk".into(), 42, 12),
            )]))
        };
        let local = HashMap::from([(
            key.into(),
            ArchiveLocation {
                archive: 0,
                entry: 0,
            },
        )]);
        let files = PackFiles::fixture("sounds_char_archer.npk");
        let index = JobPacks::index(PackKind::Sounds, routes(), &files, &local).unwrap();
        assert_eq!(index.route_count(), 0);
        assert_eq!(index.pack_count(), 0);
        let index = JobPacks::index(PackKind::Sounds, routes(), &files, &HashMap::new()).unwrap();
        assert_eq!(index.route_count(), 1);
        for alias in [
            "skill.ogg",
            "archer/skill.ogg",
            "/sounds/char/archer/skill.ogg",
        ] {
            assert!(index.sound(alias).is_none());
        }
        assert!(index.packs[0].opened.get().is_none());
    }

    #[test]
    #[ignore = "explicit offline audit of external sound pack indexes, no playback"]
    fn audit_job_sounds() {
        let dir = PathBuf::from(std::env::var_os("DNF_JOB_AUDIT_ROOT").unwrap());
        let index = audit_index(dir.parent().unwrap(), PackKind::Sounds);
        assert!(index.packs.iter().all(|pack| pack.opened.get().is_none()));
        for key in index.routes.keys() {
            assert!(index.sound_entry(key).is_some(), "{key}");
        }
        eprintln!(
            "{} sound references, {} packs",
            index.route_count(),
            index.pack_count()
        );
    }

    #[test]
    fn cn_image_alias_does_not_replace_the_local_route_or_alias_sounds() {
        let local_key = "character/priest/test.img";
        let cn_key = "cn/character/priest/test.img";
        let sound = "cn/sounds/char/test.ogg";
        assert_eq!(archive_entry_name(cn_key), local_key);
        assert_eq!(archive_entry_name(local_key), local_key);
        assert_eq!(archive_entry_name(sound), sound);

        let pack = "sprite_cn_priest.NPK";
        let routes = Routes(BTreeMap::from([
            (local_key.into(), ("sprite_priest.NPK".into(), 42, 12)),
            (cn_key.into(), (pack.into(), 83, 25)),
        ]));
        let local = HashMap::from([(
            local_key.to_owned(),
            ArchiveLocation {
                archive: 0,
                entry: 0,
            },
        )]);
        let index =
            JobPacks::index(PackKind::Images, routes, &PackFiles::fixture(pack), &local).unwrap();
        assert_eq!(index.route_count(), 1);
        assert_eq!(index.routes[cn_key], (0, 83, 25));
        assert!(index.image(local_key, 0).is_err());
        assert!(index.packs[0].opened.get().is_none());
    }

    #[test]
    fn only_sprite_pack_basenames_are_allowed() {
        assert!(valid_pack("sprite_character_example.NPK"));
        for name in [
            "sprite/../a.npk",
            "sprite\\a.npk",
            "sprite:other.npk",
            "sound.npk",
            "sprite.npk.exe",
            "../sprite.npk",
        ] {
            assert!(!valid_pack(name), "{name}");
        }
    }

    #[test]
    #[ignore = "offline audit of IMG frames referenced by an observed motion batch"]
    fn audit_job_motion_frames() {
        let Some(path) = std::env::var_os("DNF_JOB_AUDIT_FRAMES") else {
            return;
        };
        let frames: Vec<(String, usize)> =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let dir = PathBuf::from(std::env::var_os("DNF_JOB_AUDIT_ROOT").unwrap());
        let index = audit_index(dir.parent().unwrap(), PackKind::Images);
        let mut transparent = 0;
        for (key, n) in &frames {
            let img = crate::img::ImgFile::parse(index.image(key, 0).unwrap().1).unwrap();
            let canvas = img.render_frame(*n, 0).unwrap();
            if canvas.rgba.chunks_exact(4).all(|pixel| pixel[3] == 0) {
                // An effect can contain an intentionally empty timing frame.
                // Report the raw crop separately so clipping is distinguishable.
                let raw = img.decode_frame(*n, 0).unwrap();
                let alpha = raw.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
                eprintln!(
                    "{key} #{n}: transparent canvas, crop {}x{}, max source alpha {alpha}",
                    raw.width, raw.height
                );
                transparent += 1;
            }
        }
        eprintln!(
            "{} motion frames decoded, {transparent} transparent",
            frames.len()
        );
    }

    #[test]
    #[ignore = "explicit offline audit of local IMG references and icon frames"]
    fn audit_job_images() {
        let dir = PathBuf::from(std::env::var_os("DNF_JOB_AUDIT_ROOT").unwrap());
        let root = dir.parent().unwrap();
        let index = audit_index(root, PackKind::Images);
        let mut errors = Vec::new();
        for key in index.routes.keys() {
            if let Err(error) = index.image(key, 0) {
                errors.push(error.to_string());
            }
        }
        let icons: Vec<(String, usize)> = serde_json::from_slice(
            &std::fs::read(std::env::var_os("DNF_JOB_AUDIT_ICONS").unwrap()).unwrap(),
        )
        .unwrap();
        let mut atlases = HashMap::new();
        for (key, frame) in &icons {
            let atlas = atlases.entry(key).or_insert_with(|| {
                crate::img::ImgFile::parse(index.image(key, 0).unwrap().1).unwrap()
            });
            match atlas.render_frame(*frame, 0) {
                Ok(canvas) if canvas.rgba.chunks_exact(4).any(|pixel| pixel[3] != 0) => {}
                Ok(_) => errors.push(format!("{key} #{frame}: empty icon")),
                Err(e) => errors.push(format!("{key} #{frame}: {e}")),
            }
        }
        eprintln!(
            "{} images, {} packs, {} icon frames, {} errors",
            index.route_count(),
            index.pack_count(),
            icons.len(),
            errors.len()
        );
        assert!(errors.is_empty(), "{errors:?}");
    }
}
