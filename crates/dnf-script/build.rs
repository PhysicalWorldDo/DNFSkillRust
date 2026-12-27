//! The compiler is built for the host. Share the runtime grammar and typed
//! validators without requiring an installed converter or a target executable.
#[path = "src/ast.rs"]
mod ast;
#[path = "src/bindings.rs"]
mod bindings;
#[path = "build_support/check_refs.rs"]
mod check_refs;
#[path = "src/lexer.rs"]
mod lexer;
#[path = "src/model.rs"]
mod model;
#[path = "build_support/pack.rs"]
mod pack;
#[path = "src/parser.rs"]
mod parser;
#[path = "build_support/source.rs"]
mod source;
use anyhow::{Context, Result, ensure};
pub use ast::*;
pub use bindings::*;
use check_refs::{Graph, check_rows};
use dnf_core::ProfessionKey;
pub use model::*;
pub use parser::*;
use source::Namespace;
use std::{env, fs, path::Path};

const ROOT: &str = "../../scripts";

fn main() -> Result<()> {
    for input in [
        ROOT,
        "build_support",
        "src/ast.rs",
        "src/bindings.rs",
        "src/lexer.rs",
        "src/parser.rs",
        "src/model.rs",
    ] {
        println!("cargo::rerun-if-changed={input}");
    }
    let root = Path::new(ROOT);
    let mut bindings = source::Bindings::default();
    let (mut scene, mut legacy, mut extension) = (String::new(), String::new(), String::new());
    let mut motions = Vec::new();
    let (mut world, mut jobs) = (Graph::default(), Graph::default());
    for file in source::files(root)? {
        let text = fs::read_to_string(&file).with_context(|| file.display().to_string())?;
        source::visit(&text, |ns, block, raw| {
            if matches!(block.kind.as_str(), "skill" | "profession" | "slots") {
                return bindings.add(ns, block);
            }
            let dst = match ns {
                Namespace::Scene => {
                    world.block(ns, &block)?;
                    &mut scene
                }
                Namespace::Legacy | Namespace::Extension => {
                    if let Some(layers) = jobs.block(ns, &block)? {
                        let id = block.header[0].as_str().unwrap();
                        motions.push((id.to_owned(), layers, raw.as_bytes().to_vec()));
                        return Ok(());
                    }
                    if ns == Namespace::Legacy {
                        &mut legacy
                    } else {
                        &mut extension
                    }
                }
            };
            dst.push_str(raw);
            dst.push('\n');
            Ok(())
        })
        .with_context(|| file.display().to_string())?;
    }
    let expanded = bindings.expand()?;
    let catalog = dnf_catalog::six_profession_catalog();
    let imported = dnf_catalog::legacy_catalog();
    let extensions = catalog
        .professions
        .iter()
        .filter(|p| imported.profession(p.job, p.branch).is_none())
        .map(|p| ProfessionKey::new(p.job, p.branch));
    jobs.check_actors(
        extensions,
        &expanded.slot_owners,
        &fs::read_to_string(root.join("slot-owners.tsv"))?,
    )?;
    world.check_layers(
        &jobs,
        &fs::read_to_string(root.join("layer-exceptions.tsv"))?,
    )?;
    ensure!(
        expanded.forms.len() == catalog.skills().count(),
        "catalogue and script counts differ"
    );
    for row in catalog.skills() {
        let key = row.key();
        let (path, forms) = expanded
            .forms
            .get(&key)
            .with_context(|| format!("missing {key}"))?;
        ensure!(
            path == &row.path && *forms as usize == row.controls().tags.len(),
            "wrong skill source or form count for {key}"
        );
    }
    for doc in [&expanded.legacy, &expanded.extension] {
        for block in parse_document(doc)?.blocks {
            if block.kind == "profession" {
                // Slot maps are identical for all children.
                for (i, skill) in SkillScript::profession(&block)?.iter().enumerate() {
                    jobs.skill(skill, i > 0);
                }
            } else {
                jobs.skill(&SkillScript::from_block(&block)?, false)
            }
        }
    }
    let mut missing = world.unresolved("scene");
    missing.extend(jobs.unresolved("professions"));
    check_rows(
        "unresolved.tsv",
        &fs::read_to_string(root.join("unresolved.tsv"))?,
        None,
        &missing,
    )?;
    legacy.push_str(&expanded.legacy);
    extension.push_str(&expanded.extension);
    let out = env::var_os("OUT_DIR").unwrap();
    pack::write(
        Path::new(&out),
        scene.as_bytes(),
        legacy.as_bytes(),
        extension.as_bytes(),
        motions,
    )?;
    Ok(())
}
