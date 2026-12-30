use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use thiserror::Error;

use crate::img::{CanvasImage, ImgError, ImgFile};
use crate::job_packs::JobPacks;
use crate::mappings::Mappings;
use crate::npk::{NpkArchive, NpkError, normalize_entry_name};
use crate::route::PackKind;

mod images;
mod pack_dirs;
pub use pack_dirs::PackDirs;
pub(crate) use pack_dirs::PackFiles;
use pack_dirs::PackSources;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("{path} · {reason}")]
    PackDirectory {
        path: std::path::PathBuf,
        reason: String,
    },
    #[error("job pack manifest {path}: {reason}")]
    JobManifest {
        path: std::path::PathBuf,
        reason: String,
    },
    #[error("{path}: {source}")]
    Npk {
        path: std::path::PathBuf,
        #[source]
        source: NpkError,
    },
    #[error("image not found in local NPKs: {0}")]
    ImageNotFound(String),
    #[error("image {path}: {source}")]
    Image {
        path: String,
        #[source]
        source: ImgError,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArchiveLocation {
    pub archive: usize,
    pub entry: usize,
}

/// Read-only view of local NPKs and optional external job assets.
pub struct ResourceLibrary {
    image_archives: Vec<NpkArchive>,
    job_images: JobPacks,
    job_sounds: JobPacks,
    sound_archives: Vec<NpkArchive>,
    image_lookup: HashMap<String, ArchiveLocation>,
    sound_lookup: HashMap<String, ArchiveLocation>,
    decoded_frames: Mutex<FrameCache>,
    images: images::Images,
}

// Keep the same Arc for every palette. The GPU uses this identity to
// keep the texture resident across draws of persistent equipment.
type FrameKey = (String, usize, usize);

struct CachedFrame {
    image: Arc<CanvasImage>,
    last_use: u64,
}

/// Keep frequent layers resident across casts without pinning the first
/// profession forever. Only an eviction needs to scan the bounded table.
struct FrameCache {
    entries: HashMap<FrameKey, CachedFrame>,
    clock: u64,
    bytes: usize,
    budget: usize,
}

impl FrameCache {
    const MAX_FRAMES: usize = 1024;

    fn new(budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            clock: 0,
            bytes: 0,
            budget,
        }
    }

    fn get(&mut self, key: &FrameKey) -> Option<Arc<CanvasImage>> {
        let frame = self.entries.get_mut(key)?;
        self.clock += 1;
        frame.last_use = self.clock;
        Some(frame.image.clone())
    }

    fn insert(&mut self, key: FrameKey, image: Arc<CanvasImage>) -> Arc<CanvasImage> {
        // Another thread may have decoded this frame outside the lock.
        // Return the same Arc so both users can share one GPU texture.
        if let Some(hit) = self.get(&key) {
            return hit;
        }
        let size = image.rgba.capacity();
        if size > self.budget {
            return image;
        }
        while self.entries.len() >= Self::MAX_FRAMES || self.bytes > self.budget - size {
            let (oldest, _) = self
                .entries
                .iter()
                .min_by_key(|(_, frame)| frame.last_use)
                .expect("the cache is over budget");
            let oldest = oldest.clone();
            let removed = self.entries.remove(&oldest).unwrap();
            self.bytes -= removed.image.rgba.capacity();
        }
        self.clock += 1;
        self.bytes += size;
        self.entries.insert(
            key,
            CachedFrame {
                image: image.clone(),
                last_use: self.clock,
            },
        );
        image
    }
}

fn image_key(entry_name: &str) -> Option<String> {
    let normalized = normalize_entry_name(entry_name);
    let key = normalized.strip_prefix("sprite/").unwrap_or(&normalized);
    key.ends_with(".img").then(|| key.to_string())
}

impl ResourceLibrary {
    /// Default layout for command-line tools. Legacy overrides only affect
    /// optional job archives, never the bundled base packs.
    pub fn open(resource_root: impl AsRef<Path>) -> Result<Self, LibraryError> {
        let root = resource_root.as_ref();
        let dirs = PackDirs::defaults(root);
        let source = Mappings::for_tools(root);
        Self::load(
            source,
            PackSources::read(source, &dirs, &dirs.job_overrides())?,
        )
    }

    /// Production entry point. Only the NPK folders are external inputs.
    pub fn open_embedded(dirs: &PackDirs) -> Result<Self, LibraryError> {
        let source = Mappings::Embedded;
        Self::load(source, PackSources::read(source, dirs, dirs)?)
    }

    pub fn validate_embedded(dirs: &PackDirs) -> Result<(), LibraryError> {
        Self::validate(Mappings::Embedded, dirs)
    }

    /// Explicit folders apply to both base and on-demand packs. Neither
    /// environment overrides nor paths from an old index can redirect them.
    pub fn open_with_dirs(root: &Path, dirs: &PackDirs) -> Result<Self, LibraryError> {
        let source = Mappings::Legacy(root);
        Self::load(source, PackSources::read(source, dirs, dirs)?)
    }

    /// Check file names and routing tables without mapping any NPK payloads.
    pub fn validate_pack_dirs(root: &Path, dirs: &PackDirs) -> Result<(), LibraryError> {
        Self::validate(Mappings::Legacy(root), dirs)
    }

    fn validate(source: Mappings<'_>, dirs: &PackDirs) -> Result<(), LibraryError> {
        let sources = PackSources::read(source, dirs, dirs)?;
        let empty = HashMap::new();
        JobPacks::open(source, PackKind::Images, &sources.images, &empty)?;
        JobPacks::open(source, PackKind::Sounds, &sources.sounds, &empty)?;
        Ok(())
    }

    fn load(source: Mappings<'_>, sources: PackSources) -> Result<Self, LibraryError> {
        let mut image_archives: Vec<NpkArchive> = Vec::new();
        let mut image_lookup = HashMap::new();
        for path in sources.base_images {
            let archive = NpkArchive::open(&path).map_err(|source| LibraryError::Npk {
                path: path.clone(),
                source,
            })?;
            let archive_index = image_archives.len();
            for (entry_index, entry) in archive.entries().iter().enumerate() {
                let Some(key) = image_key(&entry.name) else {
                    continue;
                };
                if let Some(previous) = image_lookup.insert(
                    key.clone(),
                    ArchiveLocation {
                        archive: archive_index,
                        entry: entry_index,
                    },
                ) {
                    return Err(LibraryError::Image {
                        path: key,
                        source: ImgError(format!(
                            "ambiguous image route: {} and {}",
                            image_archives[previous.archive]
                                .path()
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy(),
                            path.file_name().unwrap_or_default().to_string_lossy()
                        )),
                    });
                }
            }
            image_archives.push(archive);
        }
        let mut sound_archives = Vec::new();
        let mut sound_lookup = HashMap::new();
        for path in sources.base_sounds {
            let archive = NpkArchive::open(&path).map_err(|source| LibraryError::Npk {
                path: path.clone(),
                source,
            })?;
            for (entry_index, entry) in archive.entries().iter().enumerate() {
                let name = normalize_entry_name(&entry.name);
                // Keep the original first match for both a full path and each suffix.
                let loc = ArchiveLocation {
                    archive: sound_archives.len(),
                    entry: entry_index,
                };
                for (offset, _) in name.match_indices('/') {
                    sound_lookup
                        .entry(name[offset + 1..].to_owned())
                        .or_insert(loc);
                }
                sound_lookup.entry(name).or_insert(loc);
            }
            sound_archives.push(archive);
        }
        let job_images = JobPacks::open(source, PackKind::Images, &sources.images, &image_lookup)?;
        let job_sounds = JobPacks::open(source, PackKind::Sounds, &sources.sounds, &sound_lookup)?;
        Ok(Self {
            image_archives,
            job_images,
            job_sounds,
            sound_archives,
            sound_lookup,
            image_lookup,
            decoded_frames: Mutex::new(FrameCache::new(512 * 1024 * 1024)),
            images: images::Images::default(),
        })
    }

    pub fn image_archive_count(&self) -> usize {
        self.image_archives.len() + self.job_images.pack_count()
    }

    pub fn sound_archive_count(&self) -> usize {
        self.sound_archives.len() + self.job_sounds.pack_count()
    }

    pub fn image_count(&self) -> usize {
        self.image_lookup.len() + self.job_images.route_count()
    }

    pub fn locate_image(&self, path: &str) -> Option<ArchiveLocation> {
        self.image_entry(path).ok().map(|(location, _)| location)
    }

    fn image_entry(&self, path: &str) -> Result<(ArchiveLocation, &[u8]), LibraryError> {
        let (location, archive, entry) = self.image_source(path)?;
        Ok((location, archive.read_entry(entry)))
    }

    fn image_source(
        &self,
        path: &str,
    ) -> Result<(ArchiveLocation, &NpkArchive, &crate::npk::NpkEntry), LibraryError> {
        let key = image_key(path)
            .filter(|key| !key.contains('%'))
            .ok_or_else(|| LibraryError::ImageNotFound(path.to_owned()))?;
        if let Some(&location) = self.image_lookup.get(&key) {
            let archive = &self.image_archives[location.archive];
            return Ok((location, archive, &archive.entries()[location.entry]));
        }
        self.job_images
            .image_source(&key, self.image_archives.len())
    }

    pub fn find_audio(&self, name: &str) -> Option<(&[u8], &Path)> {
        let Some(loc) = self.sound_lookup.get(&normalize_entry_name(name)) else {
            // Keep suffix aliases local. External sound routes require the
            // complete, canonical name as declared by the sound script.
            return self.job_sounds.sound(name);
        };
        let archive = &self.sound_archives[loc.archive];
        Some((
            archive.read_entry(&archive.entries()[loc.entry]),
            archive.path(),
        ))
    }

    pub fn open_img(&self, path: &str) -> Result<ImgFile, LibraryError> {
        let (_, bytes) = self.image_entry(path)?;
        ImgFile::parse(bytes).map_err(|source| LibraryError::Image {
            path: path.to_string(),
            source,
        })
    }

    fn img_view(&self, path: &str) -> Result<ImgFile<&[u8]>, LibraryError> {
        let (_, bytes) = self.image_entry(path)?;
        ImgFile::parse_payloads(bytes).map_err(|source| LibraryError::Image {
            path: path.to_string(),
            source,
        })
    }

    pub fn render_image_frame(
        &self,
        path: &str,
        frame_index: usize,
        palette_index: usize,
    ) -> Result<CanvasImage, LibraryError> {
        Ok((*self.render_image_frame_shared(path, frame_index, palette_index)?).clone())
    }

    /// Same decoded frame, shared between callers. Large ALS effects reuse
    /// many layers/images on every tick, so parsing the IMG again per layer
    /// dominated preview time.
    pub fn render_image_frame_shared(
        &self,
        path: &str,
        frame_index: usize,
        palette_index: usize,
    ) -> Result<Arc<CanvasImage>, LibraryError> {
        let key = (path.to_ascii_lowercase(), frame_index, palette_index);
        if let Some(cached) = self
            .decoded_frames
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&key)
        {
            return Ok(cached);
        }
        let decoded = Arc::new(self.images.render(self, path, frame_index, palette_index)?);
        let mut cache = self
            .decoded_frames
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(cache.insert(key, decoded))
    }

    pub fn decode_image_frame(
        &self,
        path: &str,
        frame_index: usize,
        palette_index: usize,
    ) -> Result<crate::img::DecodedPixels, LibraryError> {
        let img = self.img_view(path)?;
        img.decode_frame(frame_index, palette_index)
            .map_err(|source| LibraryError::Image {
                path: path.to_string(),
                source,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::img::{COMPRESS_NONE, FMT_ARGB8888, FrameMeta};

    #[test]
    fn resident_totem_reuses_pixels_without_aliasing_palette_zero() {
        let root = crate::pack_settings::resource_root();
        let dirs = PackDirs::defaults(&root);
        if !dirs.images.is_dir() || !dirs.sounds.is_dir() {
            return;
        }
        let lib = ResourceLibrary::open_embedded(&dirs).unwrap();
        let path = "cn/character/priest/atequipment/weapon/totem/pg_totem0000c.img";
        if lib.locate_image(path).is_none() {
            return;
        }
        assert_eq!(lib.prefetch_image_frame(path, 304, 8, 1), 0);
        assert!(lib.decoded_frames.lock().unwrap().entries.is_empty());
        let bytes = lib.prefetch_image_frame(path, 304, 8, 8 << 20);
        assert!(bytes > 0);
        let read = |palette| lib.render_image_frame_shared(path, 304, palette).unwrap();
        let original = read(0);
        let colored = read(8);
        assert_eq!(colored.rgba.len(), bytes);
        assert_eq!(lib.images.index_count(), 1);
        assert!(!Arc::ptr_eq(&original, &colored));
        assert_eq!(
            colored.rgba,
            lib.open_img(path)
                .unwrap()
                .render_frame(304, 8)
                .unwrap()
                .rgba
        );
        assert!(Arc::ptr_eq(&colored, &read(8)));
        assert!(Arc::ptr_eq(&original, &read(0)));
    }

    fn key(index: usize) -> FrameKey {
        ("sample.img".into(), index, 0)
    }

    fn frame(width: u32) -> Arc<CanvasImage> {
        Arc::new(CanvasImage {
            width,
            height: 1,
            rgba: vec![0; width as usize * 4],
            frame: FrameMeta {
                width,
                height: 1,
                x: 0,
                y: 0,
                canvas_width: width,
                canvas_height: 1,
                format: FMT_ARGB8888,
                compress: COMPRESS_NONE,
            },
        })
    }

    #[test]
    fn eviction_preserves_hot_arc_and_respects_the_byte_budget() {
        let mut cache = FrameCache::new(12);
        let hot = cache.insert(key(0), frame(1));
        cache.insert(key(1), frame(1));
        cache.insert(key(2), frame(1));
        assert!(Arc::ptr_eq(&hot, &cache.get(&key(0)).unwrap()));
        cache.insert(key(3), frame(2));
        assert!(cache.get(&key(1)).is_none() && cache.get(&key(2)).is_none());
        assert_eq!(cache.bytes, 12);
        assert!(Arc::ptr_eq(&hot, &cache.insert(key(0), frame(1))));
        cache.insert(key(4), frame(4));
        assert!(cache.get(&key(4)).is_none());
        assert_eq!(cache.bytes, 12);
        assert!(Arc::ptr_eq(&hot, &cache.get(&key(0)).unwrap()));
    }

    #[test]
    fn new_frames_are_still_cached_after_the_entry_limit() {
        let mut cache = FrameCache::new(usize::MAX);
        for i in 0..FrameCache::MAX_FRAMES {
            cache.insert(key(i), frame(1));
        }
        let latest = cache.insert(key(FrameCache::MAX_FRAMES), frame(1));
        assert_eq!(cache.entries.len(), FrameCache::MAX_FRAMES);
        assert!(cache.get(&key(0)).is_none());
        assert!(Arc::ptr_eq(
            &latest,
            &cache.get(&key(FrameCache::MAX_FRAMES)).unwrap()
        ));
    }
}
