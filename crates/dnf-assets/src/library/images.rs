//! Shared IMG headers and expanded atlas pages. Each installation owns
//! its own caches. Never hold their locks while parsing or decompressing.
use super::*;
use crate::{img::DecodedPixels, npk::Payload};
use std::{hash::Hash, mem::size_of_val};

struct Entry<T> {
    value: Arc<T>,
    bytes: usize,
    used: u64,
}

struct Recent<K, T> {
    entries: HashMap<K, Entry<T>>,
    bytes: usize,
    clock: u64,
}

impl<K, T> Default for Recent<K, T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            clock: 0,
        }
    }
}

#[derive(Default)]
struct Shared<K, T, const MIB: usize>(Mutex<Recent<K, T>>);

impl<K: Copy + Eq + Hash, T, const MIB: usize> Shared<K, T, MIB> {
    fn get<E>(&self, key: K, load: impl FnOnce() -> Result<(T, usize), E>) -> Result<Arc<T>, E> {
        let lookup = |state: &mut Recent<K, T>| {
            let entry = state.entries.get_mut(&key)?;
            state.clock += 1;
            entry.used = state.clock;
            Some(entry.value.clone())
        };
        if let Some(hit) = lookup(&mut self.0.lock().unwrap_or_else(|e| e.into_inner())) {
            return Ok(hit);
        }
        let (value, bytes) = load()?;
        let value = Arc::new(value);
        let limit = MIB * 1024 * 1024;
        if bytes > limit {
            return Ok(value);
        }
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = lookup(&mut state) {
            return Ok(hit);
        }
        while state.entries.len() >= 256 || state.bytes > limit - bytes {
            let oldest = *state.entries.iter().min_by_key(|(_, v)| v.used).unwrap().0;
            state.bytes -= state.entries.remove(&oldest).unwrap().bytes;
        }
        state.clock += 1;
        let used = state.clock;
        state.bytes += bytes;
        state.entries.insert(
            key,
            Entry {
                value: value.clone(),
                bytes,
                used,
            },
        );
        Ok(value)
    }
}

pub(super) struct Images {
    indices: Shared<ArchiveLocation, ImgFile<Payload>, 32>,
    atlases: Shared<(ArchiveLocation, usize), DecodedPixels, 96>,
}

impl Default for Images {
    fn default() -> Self {
        Self {
            indices: Shared(Mutex::default()),
            atlases: Shared(Mutex::default()),
        }
    }
}

impl Images {
    #[cfg(test)]
    pub(super) fn index_count(&self) -> usize {
        self.indices.0.lock().unwrap().entries.len()
    }

    fn index(
        &self,
        lib: &ResourceLibrary,
        path: &str,
    ) -> Result<(ArchiveLocation, Arc<ImgFile<Payload>>), LibraryError> {
        let (id, archive, entry) = lib.image_source(path)?;
        let img = self.indices.get(id, || {
            let img = ImgFile::parse_index(archive.read_entry(entry), |range| {
                archive.payload(entry, range)
            })
            .map_err(|source| LibraryError::Image {
                path: path.to_owned(),
                source,
            })?;
            let bytes = size_of_val(img.frames.as_slice())
                + size_of_val(img.sprites.as_slice())
                + size_of_val(img.palettes.as_slice())
                + img
                    .palettes
                    .iter()
                    .map(|p| size_of_val(p.as_slice()))
                    .sum::<usize>();
            Ok::<_, LibraryError>((img, bytes))
        })?;
        Ok((id, img))
    }

    pub(super) fn render(
        &self,
        lib: &ResourceLibrary,
        path: &str,
        index: usize,
        palette: usize,
    ) -> Result<CanvasImage, LibraryError> {
        let (id, img) = self.index(lib, path)?;
        img.render_with(index, palette, |page, source| {
            self.atlases.get((id, page), || {
                let pixels = ImgFile::decode_atlas(source)?;
                let bytes = pixels.rgba.capacity();
                Ok((pixels, bytes))
            })
        })
        .map_err(|source| LibraryError::Image {
            path: path.to_owned(),
            source,
        })
    }
}

impl ResourceLibrary {
    /// Speculative work only. Decline frames outside the remaining canvas
    /// budget before decoding them. Rendering still reports actual errors.
    pub fn prefetch_image_frame(
        &self,
        path: &str,
        index: usize,
        palette: usize,
        remaining: usize,
    ) -> usize {
        let Ok((_, img)) = self.images.index(self, path) else {
            return 0;
        };
        let Ok(meta) = img.frame_meta(index, palette) else {
            return 0;
        };
        let pixels = u64::from(meta.canvas_width) * u64::from(meta.canvas_height);
        if pixels == 0 || pixels > (remaining / 4) as u64 {
            return 0;
        }
        self.render_image_frame_shared(path, index, palette)
            .map_or(0, |image| image.rgba.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_is_loaded_once_and_only_the_oldest_is_evicted() {
        let cache: Shared<u32, u8, 1> = Shared(Mutex::default());
        let load = |key: u32| {
            cache
                .get(key, || Ok::<_, ()>((key as u8, 1 << 19)))
                .unwrap()
        };
        let first = load(0);
        let other = load(1);
        assert!(Arc::ptr_eq(&first, &load(0)));
        load(2);
        assert!(Arc::ptr_eq(&first, &load(0)));
        assert!(!Arc::ptr_eq(&other, &load(1)));
        assert!(cache.get(3, || Err(())).is_err());
        assert_eq!(*load(3), 3);
    }
}
