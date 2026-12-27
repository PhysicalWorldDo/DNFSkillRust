//! Validated skill definitions and provenance. Independent of executable rules.
mod controls;
pub use controls::{Controls, Related};
mod embedded;
mod extension;
#[cfg(test)]
mod extension_tests;
mod linked;
mod model;
pub mod roster;
mod validate;

pub use dnf_core::{ProfessionKey, SkillKey, SkillKeyParseError};
pub use embedded::{legacy_catalog, six_profession_catalog};
pub use model::*;
pub use roster::{ProfessionRoster, SkillRosterEntry, legacy_roster, six_profession_roster};
pub use validate::CatalogError;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn embedded_catalog_covers_all_six_professions_and_331_entries() {
        let catalog = legacy_catalog();
        let stats = catalog.validate().unwrap();
        assert_eq!(stats.professions, 6);
        assert_eq!(stats.skills, 331);
        assert_eq!(stats.active, 221);
        assert_eq!(stats.passive, 110);
        assert_eq!(stats.scenarios, 427);
        assert_eq!(
            catalog
                .professions
                .iter()
                .map(|profession| profession.skills.len())
                .collect::<Vec<_>>(),
            vec![49, 62, 58, 56, 55, 51]
        );
    }

    #[test]
    fn every_skill_has_its_learning_level_and_source_icon() {
        let catalog = legacy_catalog();
        for s in catalog.skills() {
            assert!((1..=100).contains(&s.required), "{}", s.key());
            assert!(s.icon.0.ends_with(".img"));
        }
        let ghost = catalog.find_text("0:1:5").unwrap();
        assert_eq!(
            ghost.icon,
            ("Character/Swordman/Effect/SkillIcon.img".into(), 10)
        );
    }

    #[test]
    fn every_entry_has_a_valid_key_manifest_hashes_and_cases() {
        let catalog = legacy_catalog();
        let mut keys = BTreeSet::new();
        for skill in catalog.skills() {
            assert!(keys.insert(skill.key()), "duplicate {}", skill.key());
            assert!(catalog.find(skill.key()).is_some());
            assert_eq!(
                catalog.find_text(&skill.key().to_string()).unwrap().skill,
                skill.skill
            );
            assert_eq!(skill.manifest["skill"], skill.skill);
            assert_eq!(skill.manifest["branch"], skill.branch);
            assert!(skill.manifest["levelRows"].is_array());
            assert!(skill.cases.is_object());
            for (file, digest) in skill.hashes.as_ref().unwrap().all() {
                assert_eq!(digest.len(), 64, "{file} for {}", skill.key());
            }
            match skill.cases_schema {
                CaseSchema::Scenarios => assert!(skill.cases.get("scenarios").is_some()),
                CaseSchema::Legacy => assert!(skill.cases.get("scenarios").is_none()),
                CaseSchema::Unrecorded => panic!("missing cases for {}", skill.key()),
            }
        }
        assert_eq!(keys.len(), 331);
    }

    #[test]
    fn missing_skill_type_retains_its_review_source() {
        let catalog = legacy_catalog();
        let tiger = catalog.find(SkillKey::new(1, 2, 47)).unwrap();
        assert_eq!(tiger.kind, SkillKind::Active);
        assert_eq!(tiger.kind_source, KindSource::LegacyReview);
        assert!(tiger.manifest.get("type").is_none());
        assert_eq!(tiger.scenario_count(), 0);
        assert_eq!(tiger.cases_schema, CaseSchema::Legacy);
        assert!(tiger.cases.get("fixtures").is_some());
    }

    #[test]
    fn case_schema_distinguishes_uniform_scenarios_from_legacy_files() {
        let catalog = legacy_catalog();
        let uniform = catalog
            .skills()
            .filter(|skill| skill.cases_schema == CaseSchema::Scenarios)
            .count();
        assert_eq!(uniform, 220);
        assert_eq!(catalog.skills().count() - uniform, 111);
        assert_eq!(
            catalog
                .professions
                .iter()
                .find(|profession| profession.job == 1)
                .unwrap()
                .skills
                .iter()
                .filter(|skill| skill.cases_schema == CaseSchema::Legacy)
                .count(),
            49
        );
    }

    #[test]
    fn key_parser_rejects_incomplete_or_extra_fields() {
        assert_eq!("0:3:103".parse(), Ok(SkillKey::new(0, 3, 103)));
        assert!("0:103".parse::<SkillKey>().is_err());
        assert!("0:3:103:extra".parse::<SkillKey>().is_err());
        assert!("x:3:103".parse::<SkillKey>().is_err());
    }
}
