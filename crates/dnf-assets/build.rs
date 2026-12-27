//! Compile portable route metadata only. No client files or NPKs are build inputs.
#[path = "src/route.rs"]
mod route;

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use route::{BasePacks, PackKind, Route, Table, valid_pack};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::Path;
use std::{env, fs};

const INPUT: &str = "../../scripts/assets";

fn main() {
    println!("cargo::rerun-if-changed={INPUT}");
    println!("cargo::rerun-if-changed=src/route.rs");
    let root = Path::new(INPUT);
    let out = env::var_os("OUT_DIR").unwrap();
    let out = Path::new(&out);
    let file = root.join(Table::Base.filename());
    let base: BasePacks = serde_json::from_slice(&fs::read(&file).expect("read base-packs.json"))
        .expect("invalid base-packs.json");
    check_base(&base.images, valid_pack);
    check_base(&base.sounds, |name| {
        name.starts_with("sounds_")
            && name.ends_with(".npk")
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.".contains(&b))
            && !name.contains("bgm")
            && !name.contains("music")
    });
    write_block(out, Table::Base, serde_json::to_vec(&base).unwrap());

    for (folder, kind) in [("images", PackKind::Images), ("sounds", PackKind::Sounds)] {
        let mut routes = BTreeMap::<String, Route>::new();
        let mut paths = Vec::new();
        for entry in fs::read_dir(root.join(folder)).expect("read asset sources") {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "tsv") {
                assert!(
                    entry.file_type().unwrap().is_file(),
                    "expected plain TSV file"
                );
                paths.push(entry.path());
            }
        }
        paths.sort();
        for path in paths {
            let text = fs::read_to_string(&path).unwrap();
            let mut lines = text.lines();
            assert_eq!(
                lines.next(),
                Some("path\tnpk\toffset\tsize"),
                "{}",
                path.display()
            );
            let start = routes.len();
            for (i, line) in lines.enumerate() {
                let err = || format!("{}:{} invalid {folder} route", path.display(), i + 2);
                let mut fields = line.split('\t');
                let key = fields.next().unwrap();
                let name = fields.next().expect("missing NPK name");
                let mut value = || {
                    fields
                        .next()
                        .and_then(|v| v.parse::<i32>().ok())
                        .and_then(|v| usize::try_from(v).ok())
                        .unwrap_or_else(|| panic!("{}", err()))
                };
                let (offset, size) = (value(), value());
                // The first possible entry follows the one-entry header and digest.
                assert!(
                    fields.next().is_none()
                        && offset >= 316
                        && kind.valid_route(key, name, offset, size),
                    "{}",
                    err()
                );
                let previous = routes.insert(key.into(), (name.into(), offset, size));
                assert!(
                    previous.is_none(),
                    "{}:{} duplicate {key}",
                    path.display(),
                    i + 2
                );
            }
            assert!(routes.len() > start, "{} has no routes", path.display());
        }
        assert!(!routes.is_empty(), "missing {folder} routes");
        let manifest = serde_json::json!({"schema":1, (folder):routes});
        write_block(out, kind.table(), serde_json::to_vec(&manifest).unwrap());
    }
}

fn check_base(names: &[String], valid: fn(&str) -> bool) {
    let mut seen = BTreeSet::new();
    assert!(!names.is_empty(), "empty base list");
    for name in names {
        assert!(valid(name), "invalid base pack name {name}");
        assert!(
            seen.insert(name.to_ascii_lowercase()),
            "duplicate base pack {name}"
        );
    }
}

fn write_block(out: &Path, table: Table, bytes: Vec<u8>) {
    let path = out.join(format!("{}.z", table.filename()));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&bytes).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut check = Vec::new();
    ZlibDecoder::new(compressed.as_slice())
        .read_to_end(&mut check)
        .unwrap();
    assert!(check == bytes, "route compression mismatch");
    fs::write(path, compressed).unwrap();
}
