use super::{Entry, Index, LoadError, MotionScript, Source};
use flate2::{Decompress, FlushDecompress, Status};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Mutex, OnceLock};

#[path = "../../build_support/pack_format.rs"]
mod format;
use format::{GROUP_SIZE, MAGIC, MAX_MOTION, MAX_TEXT, valid_name};

static DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dnf-scripts.bin"));
const PATH: &str = "embedded/dnf-scripts.bin";

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "内置脚本包版本、索引或数据无效")
}

fn load_error(source: io::Error) -> LoadError {
    LoadError::Io {
        path: PATH.into(),
        source,
    }
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> io::Result<&'a [u8]> {
    let (head, tail) = input.split_at_checked(len).ok_or_else(invalid)?;
    *input = tail;
    Ok(head)
}

fn number(input: &mut &[u8]) -> io::Result<usize> {
    Ok(u32::from_le_bytes(take(input, 4)?.try_into().unwrap()) as usize)
}

struct Frame<'a> {
    compressed: &'a [u8],
    size: usize,
}

impl<'a> Frame<'a> {
    fn section(input: &mut &'a [u8]) -> io::Result<Self> {
        let packed = number(input)?;
        let size = number(input)?;
        if size > MAX_TEXT || packed == 0 {
            return Err(invalid());
        }
        Ok(Self {
            compressed: take(input, packed)?,
            size,
        })
    }

    fn inflate(&self) -> io::Result<Vec<u8>> {
        // One spare byte permits the decoder to finish checking the zlib
        // trailer even when the final byte fills the promised output.
        let mut bytes = vec![0; self.size + 1];
        let mut decoder = Decompress::new(true);
        let status = decoder
            .decompress(self.compressed, &mut bytes, FlushDecompress::Finish)
            .map_err(|_| invalid())?;
        if status != Status::StreamEnd
            || decoder.total_out() != self.size as u64
            || decoder.total_in() != self.compressed.len() as u64
        {
            return Err(invalid());
        }
        bytes.truncate(self.size);
        Ok(bytes)
    }
}

struct Pack<'a> {
    sections: [Frame<'a>; 3],
    directory: Frame<'a>,
    payload: &'a [u8],
}

impl<'a> Pack<'a> {
    fn open(bytes: &'a [u8]) -> io::Result<Self> {
        let mut input = bytes.strip_prefix(MAGIC).ok_or_else(invalid)?;
        Ok(Self {
            sections: [
                Frame::section(&mut input)?,
                Frame::section(&mut input)?,
                Frame::section(&mut input)?,
            ],
            directory: Frame::section(&mut input)?,
            payload: input,
        })
    }

    fn text(&self, section: usize) -> io::Result<String> {
        let frame = self.sections.get(section).ok_or_else(invalid)?;
        String::from_utf8(frame.inflate()?).map_err(|_| invalid())
    }

    fn motions(
        &self,
        original: &BTreeMap<String, MotionScript>,
    ) -> io::Result<(BTreeMap<String, Entry>, Groups<'a>, usize)> {
        let table = self.directory.inflate()?;
        let mut rows = table.as_slice();
        let mut payload = self.payload;
        let mut groups = Vec::new();
        let mut entries = BTreeMap::new();
        let mut total_layers = 0usize;
        let mut start = 0u64;
        let mut previous = "";
        while !rows.is_empty() {
            let packed = number(&mut rows)?;
            let size = number(&mut rows)?;
            let count = number(&mut rows)?;
            if packed == 0
                || !(1..=MAX_MOTION).contains(&size)
                || !(1..=size).contains(&count)
                || (size > GROUP_SIZE && count != 1)
            {
                return Err(invalid());
            }
            let frame = Frame {
                compressed: take(&mut payload, packed)?,
                size,
            };
            groups.push((start, frame));
            let mut remaining = size;
            for _ in 0..count {
                let len = number(&mut rows)?;
                let id = std::str::from_utf8(take(&mut rows, len)?).map_err(|_| invalid())?;
                let bytes = number(&mut rows)?;
                let layers = number(&mut rows)?;
                if !valid_name(id)
                    || previous >= id
                    || original.contains_key(id)
                    || !(1..=remaining).contains(&bytes)
                    || layers > bytes
                {
                    return Err(invalid());
                }
                previous = id;
                entries.insert(
                    id.to_owned(),
                    Entry {
                        offset: start,
                        size: bytes,
                        layers,
                        motion: OnceLock::new(),
                    },
                );
                start = start.checked_add(bytes as u64).ok_or_else(invalid)?;
                total_layers = total_layers.checked_add(layers).ok_or_else(invalid)?;
                remaining -= bytes;
            }
            if remaining != 0 {
                return Err(invalid());
            }
        }
        if !payload.is_empty() {
            return Err(invalid());
        }
        Ok((
            entries,
            Groups {
                frames: groups,
                cached: Mutex::new(None),
            },
            total_layers,
        ))
    }
}

/// Virtual uncompressed offsets keep the disk and embedded indices identical.
/// Retain only the last decompressed group. Parsed motions live in Entry.
pub(super) struct Groups<'a> {
    frames: Vec<(u64, Frame<'a>)>,
    cached: Mutex<Option<(u64, Vec<u8>)>>,
}

impl std::fmt::Debug for Groups<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Groups")
            .field("count", &self.frames.len())
            .finish()
    }
}

impl Groups<'_> {
    pub(super) fn read(&self, entry: &Entry) -> io::Result<Vec<u8>> {
        let index = self
            .frames
            .partition_point(|(start, _)| *start <= entry.offset);
        let (start, frame) = self.frames[..index].last().ok_or_else(invalid)?;
        let offset = usize::try_from(entry.offset - start).map_err(|_| invalid())?;
        let end = offset.checked_add(entry.size).ok_or_else(invalid)?;
        let mut cache = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        if cache.as_ref().is_none_or(|(key, _)| key != start) {
            *cache = Some((*start, frame.inflate()?));
        }
        let (_, bytes) = cache.as_ref().unwrap();
        Ok(bytes.get(offset..end).ok_or_else(invalid)?.to_vec())
    }
}

pub(crate) fn embedded_text(section: usize) -> Result<String, LoadError> {
    Pack::open(DATA)
        .and_then(|pack| pack.text(section))
        .map_err(load_error)
}

pub(super) fn index(original: &BTreeMap<String, MotionScript>) -> Result<Index, LoadError> {
    let (entries, groups, layers) = Pack::open(DATA)
        .and_then(|pack| pack.motions(original))
        .map_err(load_error)?;
    Ok(Index {
        path: PATH.into(),
        source: Source::Embedded(groups),
        entries,
        layers,
    })
}

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../build_support/pack.rs"]
mod writer;

#[cfg(test)]
mod tests {
    use super::*;

    fn motion(id: &str) -> (String, u32, Vec<u8>) {
        let text = format!("motion \"{id}\" schema 1 {{ frame 0 {{ time 80ms }} }}\n");
        (id.to_owned(), 0, text.into_bytes())
    }

    #[test]
    fn deterministic_pack_round_trips_both_small_and_large_motions() {
        let sections: [&[u8]; 3] = ["场景".as_bytes(), b"legacy", b""];
        let mut big = motion("character/c.ani");
        big.2.resize(GROUP_SIZE + 1, b' ');
        let motions = vec![big, motion("character/a.ani"), motion("character/b.ani")];
        let bytes = writer::encode(sections, motions.clone()).unwrap();
        let reversed = motions.iter().rev().cloned().collect();
        assert_eq!(writer::encode(sections, reversed).unwrap(), bytes);
        let pack = Pack::open(&bytes).unwrap();
        for (index, text) in sections.iter().enumerate() {
            assert_eq!(pack.text(index).unwrap().as_bytes(), *text);
        }
        assert!(pack.text(3).is_err());
        let (entries, groups, layers) = pack.motions(&BTreeMap::new()).unwrap();
        assert!(groups.cached.lock().unwrap().is_none());
        assert_eq!((groups.frames.len(), entries.len(), layers), (2, 3, 0));
        for (id, _, source) in motions {
            assert_eq!(groups.read(&entries[&id]).unwrap(), source);
        }
        let existing = BTreeMap::from([("character/c.ani".into(), MotionScript::default())]);
        assert!(pack.motions(&existing).is_err());
    }

    #[test]
    fn bad_ids_duplicate_ids_and_invalid_text_are_rejected() {
        for name in ["A.ani", "actor/../foo.ani", "/root.ani", "x.atk"] {
            assert!(writer::encode([b""; 3], vec![motion(name)]).is_err());
        }
        assert!(writer::encode([b""; 3], vec![motion("a.ani"), motion("a.ani")]).is_err());
        assert!(writer::encode([b"\xff"; 3], Vec::new()).is_err());
        assert!(writer::encode([b""; 3], vec![("a.ani".into(), 0, vec![])]).is_err());
        assert!(writer::encode([b""; 3], vec![("a.ani".into(), 0, vec![0xff])]).is_err());
        assert!(writer::encode([b""; 3], vec![("a.ani".into(), u32::MAX, vec![1])]).is_err());
    }

    #[test]
    fn invalid_directory_ranges_and_duplicate_entries_are_rejected() {
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::Write;
        let bytes = writer::encode([b""; 3], vec![motion("a.ani"), motion("b.ani")]).unwrap();
        let pack = Pack::open(&bytes).unwrap();
        let rows = pack.directory.inflate().unwrap();
        // Preserve a valid checksum so the index parser itself sees each error.
        let rejects = |rows: &[u8]| {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(rows).unwrap();
            let compressed = encoder.finish().unwrap();
            let mut pack = Pack::open(&bytes).unwrap();
            pack.directory = Frame {
                compressed: &compressed,
                size: rows.len(),
            };
            assert!(pack.motions(&BTreeMap::new()).is_err());
        };
        for offset in [
            0,  // compressed size
            4,  // group size
            8,  // entry count
            12, // first id length
            21, // first motion length
            25, // first layer count
        ] {
            let mut bad = rows.clone();
            bad[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            rejects(&bad);
        }
        let mut duplicate = rows.clone();
        duplicate[33] = b'a';
        rejects(&duplicate);
        rejects(&rows[..rows.len() - 1]);
        let mut short = rows;
        short[21..25].copy_from_slice(&1u32.to_le_bytes());
        rejects(&short);
    }

    #[test]
    fn damaged_groups_do_not_prevent_access_to_other_motions() {
        let mut big = motion("a.ani");
        big.2.resize(GROUP_SIZE + 1, b' ');
        let small = motion("b.ani");
        let mut bytes = writer::encode([b""; 3], vec![big.clone(), small]).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        let (entries, groups, _) = Pack::open(&bytes)
            .unwrap()
            .motions(&BTreeMap::new())
            .unwrap();
        assert_eq!(groups.read(&entries["a.ani"]).unwrap(), big.2);
        assert!(groups.read(&entries["b.ani"]).is_err());
        assert_eq!(groups.read(&entries["a.ani"]).unwrap(), big.2);
    }

    #[test]
    fn invalid_headers_lengths_checksums_and_trailing_data_are_rejected() {
        let bytes = writer::encode([b"text"; 3], vec![motion("a.ani")]).unwrap();
        let mut bad = bytes.clone();
        bad[0] ^= 1;
        assert!(Pack::open(&bad).is_err());
        bad.clone_from(&bytes);
        bad[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Pack::open(&bad).is_err());
        bad[12..16].copy_from_slice(&3u32.to_le_bytes());
        assert!(Pack::open(&bad).unwrap().text(0).is_err());
        let original = BTreeMap::new();
        let payload = bytes.len() - Pack::open(&bytes).unwrap().payload.len();
        bad.clone_from(&bytes);
        bad[payload - 1] ^= 1;
        assert!(Pack::open(&bad).unwrap().motions(&original).is_err());
        bad.clone_from(&bytes);
        *bad.last_mut().unwrap() ^= 1;
        let (entries, groups, _) = Pack::open(&bad).unwrap().motions(&original).unwrap();
        // Corruption in motion data is detected only on demand.
        assert!(groups.read(&entries["a.ani"]).is_err());
        bad.pop();
        assert!(Pack::open(&bad).unwrap().motions(&original).is_err());
        bad.clone_from(&bytes);
        bad.push(0);
        assert!(Pack::open(&bad).unwrap().motions(&original).is_err());
    }
}
