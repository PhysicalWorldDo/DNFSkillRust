use flate2::{Compression, write::ZlibEncoder};
use std::io::{self, Write};
use std::path::Path;

#[path = "pack_format.rs"]
mod format;
use format::{GROUP_SIZE, MAGIC, MAX_MOTION, MAX_TEXT, valid_name};

pub fn write(
    out: &Path,
    scene: &[u8],
    legacy: &[u8],
    extensions: &[u8],
    motions: Vec<(String, u32, Vec<u8>)>,
) -> io::Result<()> {
    let bytes = encode([scene, legacy, extensions], motions)?;
    std::fs::write(out.join("dnf-scripts.bin"), bytes)
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn zlib(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut stream = ZlibEncoder::new(Vec::new(), Compression::default());
    stream.write_all(bytes)?;
    stream.finish()
}

fn number(out: &mut Vec<u8>, n: usize) -> io::Result<()> {
    let n = u32::try_from(n).map_err(|_| invalid("script pack length overflow"))?;
    out.extend_from_slice(&n.to_le_bytes());
    Ok(())
}

fn frame(out: &mut Vec<u8>, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > MAX_TEXT {
        return Err(invalid("script section exceeds 128 MiB"));
    }
    let compressed = zlib(bytes)?;
    number(out, compressed.len())?;
    number(out, bytes.len())?;
    out.extend_from_slice(&compressed);
    Ok(())
}

pub(super) fn encode(
    sections: [&[u8]; 3],
    mut motions: Vec<(String, u32, Vec<u8>)>,
) -> io::Result<Vec<u8>> {
    let mut out = MAGIC.to_vec();
    for section in sections {
        std::str::from_utf8(section).map_err(|e| invalid(e.to_string()))?;
        frame(&mut out, section)?;
    }

    // Each group is independently decodable. A single large motion gets its
    // own frame. Never split a motion across frames, even at the size limit.
    motions.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let mut directory = Vec::new();
    let mut payload = Vec::new();
    let mut group = Vec::with_capacity(GROUP_SIZE);
    let mut start = 0;
    while start < motions.len() {
        group.clear();
        let mut end = start;
        while let Some((id, layers, bytes)) = motions.get(end) {
            if !(1..=MAX_MOTION).contains(&bytes.len()) || *layers as usize > bytes.len() {
                return Err(invalid(format!(
                    "invalid motion size or layer count for {id}"
                )));
            }
            if !group.is_empty() && group.len() + bytes.len() > GROUP_SIZE {
                break;
            }
            if !valid_name(id) || (end > 0 && motions[end - 1].0 == *id) {
                return Err(invalid(format!("invalid or duplicate motion {id}")));
            }
            std::str::from_utf8(bytes).map_err(|e| invalid(format!("{id}: {e}")))?;
            group.extend_from_slice(bytes);
            end += 1;
        }
        let compressed = zlib(&group)?;
        number(&mut directory, compressed.len())?;
        number(&mut directory, group.len())?;
        number(&mut directory, end - start)?;
        for (id, layers, bytes) in &motions[start..end] {
            number(&mut directory, id.len())?;
            directory.extend_from_slice(id.as_bytes());
            number(&mut directory, bytes.len())?;
            directory.extend_from_slice(&layers.to_le_bytes());
        }
        payload.extend_from_slice(&compressed);
        start = end;
    }
    frame(&mut out, &directory)?;
    out.extend_from_slice(&payload);
    Ok(out)
}
