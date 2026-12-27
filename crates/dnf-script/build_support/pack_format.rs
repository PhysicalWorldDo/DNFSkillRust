// Shared by the host-side builder and the read-only embedded script loader.
// All lengths are little-endian u32 values. Zlib frames include Adler-32.
//
// magic | scene | legacy | extensions | directory | compressed groups...
// The first four frames each start with (compressed size, plaintext size).
// Directory records: (compressed size, plaintext size, entry count), then
// (id size, UTF-8 id, motion size, layer count) for each consecutive motion.
pub const MAGIC: &[u8; 8] = b"DNFSC\0\x01\0";
pub const MAX_TEXT: usize = 128 * 1024 * 1024;
pub const MAX_MOTION: usize = 16 * 1024 * 1024;
pub const GROUP_SIZE: usize = 64 * 1024;

pub fn valid_name(id: &str) -> bool {
    id.ends_with(".ani")
        && !id.contains(['\\', ':', '\0', '\t', '\n', '\r'])
        && !id.bytes().any(|b| b.is_ascii_uppercase())
        && id.split('/').all(|part| !matches!(part, "" | "." | ".."))
}
