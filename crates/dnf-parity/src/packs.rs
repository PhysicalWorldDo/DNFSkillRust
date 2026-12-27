use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use dnf_assets::img::ImgFile;
use dnf_assets::npk::{NpkArchive, normalize_entry_name};

pub(super) fn inspect(dir: &Path, filter: Option<&str>, img: bool, decode: bool) -> Result<()> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("open {}", dir.display()))? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("npk"))
        {
            files.push(path);
        }
    }
    files.sort();
    let mut scan = Scan::new(filter, img, decode);
    for file in files {
        let archive = match NpkArchive::open(&file) {
            Ok(archive) => archive,
            Err(error) => {
                scan.bad_archives += 1;
                scan.sample(format_args!("{error}"));
                continue;
            }
        };
        scan.total_entries += archive.entries().len();
        println!(
            "NPK {} entries={} bytes={} header_sha256=ok",
            file.file_name().unwrap_or_default().to_string_lossy(),
            archive.entries().len(),
            archive.bytes()
        );
        if scan.parse || scan.filter.is_some() {
            for entry in archive.entries() {
                scan.inspect_entry(&file, &entry.name, archive.read_entry(entry));
            }
        }
    }
    scan.finish()
}

#[derive(Default)]
struct Scan {
    filter: Option<String>,
    parse: bool,
    decode: bool,
    total_entries: usize,
    matched: usize,
    parsed: usize,
    decoded: usize,
    formats: BTreeMap<(i32, i32), usize>,
    bad_archives: usize,
    bad_images: usize,
    bad_frames: usize,
    samples: Vec<String>,
}

impl Scan {
    fn new(filter: Option<&str>, img: bool, decode: bool) -> Self {
        Self {
            filter: filter.map(normalize_entry_name),
            parse: img || decode,
            decode,
            ..Self::default()
        }
    }

    fn sample(&mut self, details: std::fmt::Arguments<'_>) {
        if self.samples.len() < 12 {
            self.samples.push(details.to_string());
        }
    }

    fn inspect_entry(&mut self, pack: &Path, name: &str, bytes: &[u8]) {
        let path = normalize_entry_name(name);
        if !path.ends_with(".img") || self.filter.as_ref().is_some_and(|s| !path.contains(s)) {
            return;
        }
        self.matched += 1;
        if !self.parse {
            println!("  IMG {name} bytes={}", bytes.len());
            return;
        }
        let img = match ImgFile::parse(bytes) {
            Ok(img) => img,
            Err(error) => {
                self.bad_images += 1;
                self.sample(format_args!("{} / {name}: {error}", pack.display()));
                return;
            }
        };
        self.parsed += 1;
        println!(
            "  IMG {name} entries={} version={} bytes={}",
            img.frame_count(),
            img.version,
            bytes.len()
        );
        for (index, frame) in img.frames.iter().enumerate() {
            *self
                .formats
                .entry((frame.format, frame.compress))
                .or_default() += 1;
            if self.decode {
                match img.decode_frame(index, 0) {
                    Ok(_) => self.decoded += 1,
                    Err(error) => {
                        self.bad_frames += 1;
                        self.sample(format_args!(
                            "{} / {name} frame {index}: {error}",
                            pack.display()
                        ));
                    }
                }
            }
        }
    }

    fn finish(&self) -> Result<()> {
        println!(
            "summary npk_entries={} matched_img={} parsed_img={} npk_failures={} img_failures={}",
            self.total_entries, self.matched, self.parsed, self.bad_archives, self.bad_images
        );
        for ((format, compress), count) in &self.formats {
            println!("  frames format=0x{format:02x} compress=0x{compress:02x} count={count}");
        }
        if self.decode {
            println!(
                "decode summary ok_frames={} failures={}",
                self.decoded, self.bad_frames
            );
        }
        for failure in &self.samples {
            println!("  FAIL {failure}");
        }
        let failures = self.bad_archives + self.bad_images + self.bad_frames;
        ensure!(
            failures == 0,
            "pack validation failed with {failures} errors"
        );
        ensure!(
            !self.parse || self.matched > 0,
            "no matching IMG entries to validate"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_assets::img::{COMPRESS_NONE, FMT_ARGB8888, FMT_LINK};

    // One 1x1 pixel, optionally followed by links to a nonexistent frame.
    fn image(broken_links: i32) -> Vec<u8> {
        let mut bytes = b"Neople Img File\0".to_vec();
        let count = 1 + broken_links;
        let fields = [
            36 + 8 * broken_links,
            0,
            2,
            count,
            FMT_ARGB8888,
            COMPRESS_NONE,
            1,
            1,
            4,
            0,
            0,
            1,
            1,
        ];
        bytes.extend(fields.into_iter().flat_map(i32::to_le_bytes));
        for _ in 0..broken_links {
            bytes.extend([FMT_LINK, count].into_iter().flat_map(i32::to_le_bytes));
        }
        bytes.extend([0, 0, 0, 255]);
        bytes
    }

    #[test]
    fn image_flags_work_with_and_without_filters() {
        let pack = Path::new("test.npk");
        let bytes = image(0);
        for (img, decode) in [(true, false), (false, true), (true, true)] {
            for (filter, expected) in [(None, 2), (Some(r"\Sprite\A"), 1)] {
                let mut scan = Scan::new(filter, img, decode);
                scan.inspect_entry(pack, "SPRITE/a.IMG", &bytes);
                scan.inspect_entry(pack, "sprite/b.img", &bytes);
                scan.inspect_entry(pack, "sprite/a.txt", b"ignored");
                assert_eq!((scan.matched, scan.parsed), (expected, expected));
                assert_eq!(scan.decoded, if decode { expected } else { 0 });
                assert_eq!(scan.formats[&(FMT_ARGB8888, COMPRESS_NONE)], expected);
                scan.finish().unwrap();
            }
        }
    }

    #[test]
    fn filter_alone_lists_without_parsing_and_allows_empty_results() {
        let mut scan = Scan::new(Some("a.img"), false, false);
        scan.inspect_entry(Path::new("test.npk"), "b.img", b"");
        assert_eq!(scan.matched, 0);
        scan.finish().unwrap();
        scan.inspect_entry(Path::new("test.npk"), "A.IMG", b"");
        assert_eq!((scan.matched, scan.parsed), (1, 0));
        scan.finish().unwrap();
        for (img, decode) in [(true, false), (false, true)] {
            let mut scan = Scan::new(Some("a.img"), img, decode);
            scan.inspect_entry(Path::new("test.npk"), "b.img", b"");
            assert!(scan.finish().is_err());
        }
    }

    #[test]
    fn malformed_images_fail_validation_without_hiding_later_entries() {
        let mut scan = Scan::new(None, true, false);
        let pack = Path::new("test.npk");
        scan.inspect_entry(pack, "broken.img", b"");
        scan.inspect_entry(pack, "ok.img", &image(0));
        assert_eq!((scan.matched, scan.parsed, scan.bad_images), (2, 1, 1));
        assert!(scan.samples[0].contains("test.npk / broken.img"));
        assert!(scan.finish().is_err());
    }

    #[test]
    fn decode_errors_are_counted_beyond_the_sample_limit_and_fail_validation() {
        let mut scan = Scan::new(None, false, true);
        scan.inspect_entry(Path::new("test.npk"), "broken.img", &image(15));
        assert_eq!((scan.decoded, scan.bad_frames), (1, 15));
        assert_eq!(scan.samples.len(), 12);
        assert!(scan.samples[0].contains("test.npk / broken.img frame 1:"));
        assert!(scan.samples[11].contains("broken.img frame 12:"));
        assert!(scan.finish().unwrap_err().to_string().contains("15 errors"));
    }
}
