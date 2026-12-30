use crate::{CATALOG_SCHEMA, SkillCatalog, SkillRecord};
use serde_json::{Value, json};
use std::sync::OnceLock;
mod assault;
mod battlemage;
mod brawler;
mod elementalist;
mod grappler;
mod launcher;
mod mechanic;
mod nenmaster;
mod ranger;
mod spitfire;
mod summoner;
mod witch;
const CATALOG_JSON: &str = include_str!("../data/six_profession_catalog.json");

const BATCHES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/batches.rs"));

/// The unmodified import. Historical checks must use this view.
pub fn legacy_catalog() -> &'static SkillCatalog {
    static LEGACY: OnceLock<SkillCatalog> = OnceLock::new();
    LEGACY.get_or_init(|| {
        let catalog = SkillCatalog::from_json_str(CATALOG_JSON)
            .expect("embedded six-profession catalog must parse and validate");
        assert_eq!(catalog.schema, CATALOG_SCHEMA, "expected legacy snapshot");
        catalog
    })
}

/// Compatibility entry point for the full roster, including every local batch.
pub fn six_profession_catalog() -> &'static SkillCatalog {
    static ALL: OnceLock<SkillCatalog> = OnceLock::new();
    if BATCHES.is_empty() {
        return legacy_catalog();
    }
    ALL.get_or_init(|| {
        let mut catalog = legacy_catalog()
            .clone()
            .with_extensions(BATCHES)
            .expect("embedded skill registration batches must parse and validate");
        nenmaster::register(&mut catalog);
        brawler::register(&mut catalog);
        grappler::register(&mut catalog);
        ranger::register(&mut catalog);
        launcher::register(&mut catalog);
        mechanic::register(&mut catalog);
        spitfire::register(&mut catalog);
        assault::register(&mut catalog);
        elementalist::register(&mut catalog);
        summoner::register(&mut catalog);
        battlemage::register(&mut catalog);
        witch::register(&mut catalog);
        catalog.validate().expect("invalid practice variants");
        catalog
    })
}

fn variants<const N: usize>(s: &mut SkillRecord, notes: [&str; N], routes: [Value; N]) {
    let controls = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
    controls.tags = (0..N)
        .map(|v| {
            if v == 0 {
                "普通".into()
            } else {
                format!("VP{v}")
            }
        })
        .collect();
    controls.notes = notes.map(String::from).into();
    let input = &s.cases["scenarios"][0];
    let cases = (0..N)
        .map(|v| {
            let mut demo = input.clone();
            demo["type"] = json!(format!("7142 VP {v}"));
            demo["options"]["variant"] = json!(v);
            demo
        })
        .collect();
    s.cases["scenarios"] = Value::Array(cases);
    s.manifest["live"] = Value::Array(routes.into());
}
