//! Embed local batches deterministically, including when the directory is empty.
use std::{env, fs, path::PathBuf};

fn main() {
    const DIR: &str = "data/extensions";
    println!("cargo::rerun-if-changed={DIR}");
    let mut files = Vec::new();
    for entry in fs::read_dir(DIR).expect("read catalog extension directory") {
        let entry = entry.expect("read extension directory entry");
        let name = entry.file_name().into_string().expect("UTF-8 batch name");
        if name.ends_with(".json") && entry.file_type().unwrap().is_file() {
            files.push(name);
        }
    }
    files.sort();
    let mut index = String::from("&[\n");
    for file in files {
        index.push_str(&format!(
            "({file:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{DIR}/\", {file:?}))),\n"
        ));
    }
    index.push_str("]\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("batches.rs"), index).expect("write catalog batch index");
}
