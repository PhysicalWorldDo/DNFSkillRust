use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use memmap2::{Mmap, MmapOptions};
use sha2::{Digest, Sha256};
use thiserror::Error;

const MAGIC: &[u8; 16] = b"NeoplePack_Bill\0";
const KEY: &[u8] = b"puchikon@neople dungeon and fighter ";
const ENTRY_SIZE: usize = 264;

#[derive(Debug, Error)]
pub enum NpkError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: invalid NPK: {message}")]
    Format { path: PathBuf, message: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpkEntry {
    pub index: usize,
    pub name: String,
    pub offset: usize,
    pub size: usize,
}

pub struct NpkArchive {
    path: PathBuf,
    data: Arc<Mmap>,
    entries: Vec<NpkEntry>,
    lookup: HashMap<String, usize>,
    header_hash_verified: bool,
}

/// A checked window into an immutable archive. Empty and linked frames
/// need no reference to the mapping.
#[derive(Default)]
pub(crate) struct Payload {
    data: Option<Arc<Mmap>>,
    range: std::ops::Range<usize>,
}

impl AsRef<[u8]> for Payload {
    fn as_ref(&self) -> &[u8] {
        self.data
            .as_ref()
            .map_or(&[], |data| &data[self.range.clone()])
    }
}

impl fmt::Debug for NpkArchive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NpkArchive")
            .field("path", &self.path)
            .field("bytes", &self.data.len())
            .field("entries", &self.entries.len())
            .field("header_hash_verified", &self.header_hash_verified)
            .finish()
    }
}

pub fn normalize_entry_name(name: &str) -> String {
    name.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

fn read_i32(data: &[u8], at: usize, path: &Path) -> Result<i32, NpkError> {
    let bytes = data.get(at..at + 4).ok_or_else(|| NpkError::Format {
        path: path.to_path_buf(),
        message: format!("truncated header at {at}"),
    })?;
    Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn decoded_name(raw: &[u8]) -> String {
    let zero = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
    let (decoded, _, _) = encoding_rs::EUC_KR.decode(&raw[..zero]);
    decoded.into_owned()
}

fn xor_name(field: &[u8]) -> Vec<u8> {
    field
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let key = if i < KEY.len() {
                KEY[i]
            } else if i < 255 {
                b"DNF"[i % 3]
            } else {
                0
            };
            *b ^ key
        })
        .collect()
}

impl NpkArchive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, NpkError> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path).map_err(|source| NpkError::Io {
            path: path.clone(),
            source,
        })?;
        // SAFETY: the copied NPK is treated as an immutable read-only mapping.
        // The mapping owns its OS handle for as long as it is alive.
        let data = unsafe { MmapOptions::new().map(&file) }.map_err(|source| NpkError::Io {
            path: path.clone(),
            source,
        })?;
        let data = Arc::new(data);
        if data.len() < 20 || &data[..16] != MAGIC {
            return Err(NpkError::Format {
                path,
                message: "invalid NPK magic".into(),
            });
        }
        let count = read_i32(&data, 16, &path)?;
        if !(0..=65535).contains(&count) {
            return Err(NpkError::Format {
                path,
                message: format!("invalid entry count {count}"),
            });
        }
        let count = count as usize;
        let index_end = 20usize
            .checked_add(
                count
                    .checked_mul(ENTRY_SIZE)
                    .ok_or_else(|| NpkError::Format {
                        path: path.clone(),
                        message: "entry table size overflow".into(),
                    })?,
            )
            .ok_or_else(|| NpkError::Format {
                path: path.clone(),
                message: "entry table size overflow".into(),
            })?;
        let hash_end = index_end + 32;
        if data.len() < hash_end {
            return Err(NpkError::Format {
                path,
                message: "entry table is truncated".into(),
            });
        }
        let hash_len = index_end / 17 * 17;
        let computed = Sha256::digest(&data[..hash_len]);
        let stored = &data[index_end..hash_end];
        if computed.as_slice() != stored {
            return Err(NpkError::Format {
                path,
                message: format!(
                    "header SHA-256 mismatch (stored {}, computed {})",
                    hex(stored),
                    hex(&computed)
                ),
            });
        }
        let data_start = hash_end;
        let mut entries = Vec::with_capacity(count);
        let mut lookup = HashMap::with_capacity(count);
        for index in 0..count {
            let at = 20 + index * ENTRY_SIZE;
            let offset = read_i32(&data, at, &path)?;
            let size = read_i32(&data, at + 4, &path)?;
            let offset = usize::try_from(offset).map_err(|_| NpkError::Format {
                path: path.clone(),
                message: format!("entry {index} has a negative offset"),
            })?;
            let size = usize::try_from(size).map_err(|_| NpkError::Format {
                path: path.clone(),
                message: format!("entry {index} has a negative size"),
            })?;
            if offset < data_start
                || size == 0
                || offset.checked_add(size).is_none_or(|e| e > data.len())
            {
                return Err(NpkError::Format {
                    path,
                    message: format!(
                        "entry {index} range {offset}..+{size} is outside the archive"
                    ),
                });
            }
            let name = decoded_name(&xor_name(&data[at + 8..at + 264]));
            let entry = NpkEntry {
                index,
                name: name.clone(),
                offset,
                size,
            };
            lookup
                .entry(normalize_entry_name(&name))
                .or_insert(entries.len());
            entries.push(entry);
        }
        Ok(Self {
            path,
            data,
            entries,
            lookup,
            header_hash_verified: true,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn bytes(&self) -> usize {
        self.data.len()
    }

    pub fn header_hash_verified(&self) -> bool {
        self.header_hash_verified
    }

    pub fn entries(&self) -> &[NpkEntry] {
        &self.entries
    }

    pub fn find(&self, name: &str) -> Option<&NpkEntry> {
        let key = normalize_entry_name(name);
        self.lookup
            .get(&key)
            .or_else(|| self.lookup.get(&format!("sprite/{key}")))
            .and_then(|i| self.entries.get(*i))
    }

    pub fn read_entry(&self, entry: &NpkEntry) -> &[u8] {
        &self.data[entry.offset..entry.offset + entry.size]
    }

    pub(crate) fn payload(&self, entry: &NpkEntry, range: std::ops::Range<usize>) -> Payload {
        debug_assert!(range.start <= range.end && range.end <= entry.size);
        Payload {
            data: Some(self.data.clone()),
            range: entry.offset + range.start..entry.offset + range.end,
        }
    }

    pub fn read_named(&self, name: &str) -> Option<&[u8]> {
        self.find(name).map(|entry| self.read_entry(entry))
    }
}

pub fn sha256_file(path: impl AsRef<Path>) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}
