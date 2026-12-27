use crate::{CATALOG_SCHEMA, SkillCatalog};
use std::sync::OnceLock;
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
        legacy_catalog()
            .clone()
            .with_extensions(BATCHES)
            .expect("embedded skill registration batches must parse and validate")
    })
}
