use crate::*;
use serde_json::Value;
use std::collections::BTreeSet;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CatalogError {
    #[error("invalid catalog JSON: {0}")]
    Json(String),
    #[error("unsupported catalog schema {0}")]
    UnsupportedSchema(u32),
    #[error("invalid registration: {0}")]
    Registration(String),
    #[error("expected {expected} professions, found {found}")]
    ProfessionCount { expected: usize, found: usize },
    #[error("profession slot {index} mismatch: expected {expected}, found {found}")]
    ProfessionMismatch {
        index: usize,
        expected: String,
        found: String,
    },
    #[error("profession {profession} expected {expected} skills, found {found}")]
    ProfessionSkillCount {
        profession: String,
        expected: usize,
        found: usize,
    },
    #[error("duplicate skill key {0}")]
    DuplicateSkill(SkillKey),
    #[error("skill {key}: {message}")]
    SkillField { key: SkillKey, message: String },
    #[error("total skills: expected {expected}, found {found}")]
    SkillCount { expected: usize, found: usize },
    #[error("active skills: expected {expected}, found {found}")]
    ActiveCount { expected: usize, found: usize },
    #[error("passive skills: expected {expected}, found {found}")]
    PassiveCount { expected: usize, found: usize },
}

struct ExpectedProfession {
    job: u32,
    branch: u32,
    slug: &'static str,
    skills: usize,
}

const EXPECTED_PROFESSIONS: [ExpectedProfession; PROFESSION_COUNT] = [
    ExpectedProfession {
        job: 1,
        branch: 2,
        slug: "striker",
        skills: 49,
    },
    ExpectedProfession {
        job: 0,
        branch: 1,
        slug: "weaponmaster",
        skills: 62,
    },
    ExpectedProfession {
        job: 0,
        branch: 2,
        slug: "soulbringer",
        skills: 58,
    },
    ExpectedProfession {
        job: 0,
        branch: 3,
        slug: "berserker",
        skills: 56,
    },
    ExpectedProfession {
        job: 0,
        branch: 4,
        slug: "asura",
        skills: 55,
    },
    ExpectedProfession {
        job: 0,
        branch: 5,
        slug: "swordghost",
        skills: 51,
    },
];

impl SkillCatalog {
    /// Enforce the imported inventory and the invariants of the typed layer.
    /// Full source-byte verification against a legacy checkout is done by
    /// `dnf-res-prep catalog --check`.
    pub fn validate(&self) -> Result<CatalogStats, CatalogError> {
        let extended = match self.schema {
            CATALOG_SCHEMA => false,
            EXTENDED_CATALOG_SCHEMA => true,
            schema => return Err(CatalogError::UnsupportedSchema(schema)),
        };
        if self.professions.len() < PROFESSION_COUNT
            || (!extended && self.professions.len() != PROFESSION_COUNT)
        {
            return Err(CatalogError::ProfessionCount {
                expected: PROFESSION_COUNT,
                found: self.professions.len(),
            });
        }

        let mut seen = BTreeSet::new();
        let mut active = 0usize;
        let mut passive = 0usize;
        let mut scenarios = 0usize;
        for (index, (profession, expected)) in self
            .professions
            .iter()
            .zip(EXPECTED_PROFESSIONS.iter())
            .enumerate()
        {
            if profession.job != expected.job
                || profession.branch != expected.branch
                || profession.slug != expected.slug
            {
                return Err(CatalogError::ProfessionMismatch {
                    index,
                    expected: format!("{}:{} {}", expected.job, expected.branch, expected.slug),
                    found: format!(
                        "{}:{} {}",
                        profession.job, profession.branch, profession.slug
                    ),
                });
            }
            if profession.skills.len() < expected.skills
                || (!extended && profession.skills.len() != expected.skills)
            {
                return Err(CatalogError::ProfessionSkillCount {
                    profession: profession.slug.clone(),
                    expected: expected.skills,
                    found: profession.skills.len(),
                });
            }

            // Additional registrations cannot displace any imported row.
            for skill in &profession.skills[..expected.skills] {
                let key = skill.key();
                let fail = |message: String| CatalogError::SkillField { key, message };
                if !skill.is_legacy() || skill.manifest.get("live_linked").is_some() {
                    return Err(fail("registration in legacy snapshot".to_owned()));
                }
                if skill.source_dir.trim().is_empty() {
                    return Err(fail("missing legacy source directory".to_owned()));
                }
                if !seen.insert(key) {
                    return Err(CatalogError::DuplicateSkill(key));
                }
                if skill.job != profession.job || skill.branch != profession.branch {
                    return Err(fail(format!(
                        "record belongs to profession {}:{}",
                        profession.job, profession.branch
                    )));
                }

                let manifest = &skill.manifest;
                for (field, expected) in [
                    ("job", Value::from(skill.job)),
                    ("branch", Value::from(skill.branch)),
                    ("skill", Value::from(skill.skill)),
                    ("name", Value::from(skill.name.clone())),
                    ("original", Value::from(skill.original.clone())),
                    ("action", Value::from(skill.action)),
                    ("level", Value::from(skill.level)),
                    ("maximum", Value::from(skill.maximum)),
                    ("path", Value::from(skill.path.clone())),
                ] {
                    if manifest.get(field) != Some(&expected) {
                        return Err(fail(format!(
                            "manifest.{field} is {:?}, normalized field is {expected:?}",
                            manifest.get(field)
                        )));
                    }
                }

                let manifest_kind = match manifest.get("type").and_then(Value::as_str) {
                    Some("active") => Some((SkillKind::Active, KindSource::Manifest)),
                    Some("passive") => Some((SkillKind::Passive, KindSource::Manifest)),
                    None => None,
                    Some(other) => {
                        return Err(fail(format!("unsupported manifest.type {other:?}")));
                    }
                };
                match (manifest_kind, skill.kind_source, skill.kind) {
                    (Some((kind, source)), kind_source, record_kind)
                        if kind == record_kind && source == kind_source => {}
                    (None, KindSource::LegacyReview, SkillKind::Active)
                        if key == SkillKey::new(1, 2, 47) => {}
                    _ => {
                        return Err(fail(format!(
                            "kind/source mismatch: {} / {:?} vs manifest {:?}",
                            skill.kind.as_str(),
                            skill.kind_source,
                            manifest.get("type")
                        )));
                    }
                }

                if manifest
                    .get("status")
                    .and_then(Value::as_str)
                    .is_none_or(|status| status != skill.legacy_status)
                {
                    return Err(fail(
                        "legacy_status does not match manifest.status".to_owned(),
                    ));
                }
                let hashes = skill
                    .hashes
                    .as_ref()
                    .ok_or_else(|| fail("missing legacy hashes".to_owned()))?;
                for (file, digest) in hashes.all() {
                    if digest.len() != 64
                        || !digest
                            .bytes()
                            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                    {
                        return Err(fail(format!(
                            "{file} hash is not 64 lowercase hex characters"
                        )));
                    }
                }
                let has_scenarios = skill.cases.get("scenarios").is_some_and(Value::is_array);
                match (skill.cases_schema, has_scenarios) {
                    (CaseSchema::Scenarios, true) if skill.scenario_count() > 0 => {}
                    (CaseSchema::Legacy, false)
                        if skill.cases.is_object()
                            && !skill.cases.as_object().unwrap().is_empty() => {}
                    _ => {
                        return Err(fail(format!(
                            "cases_schema {:?} does not match retained cases JSON",
                            skill.cases_schema
                        )));
                    }
                }

                match skill.kind {
                    SkillKind::Active => active += 1,
                    SkillKind::Passive => passive += 1,
                }
                scenarios += skill.scenario_count();
            }
        }

        let skill_count = seen.len();
        if skill_count != SKILL_COUNT {
            return Err(CatalogError::SkillCount {
                expected: SKILL_COUNT,
                found: skill_count,
            });
        }
        if active != ACTIVE_SKILL_COUNT {
            return Err(CatalogError::ActiveCount {
                expected: ACTIVE_SKILL_COUNT,
                found: active,
            });
        }
        if passive != PASSIVE_SKILL_COUNT {
            return Err(CatalogError::PassiveCount {
                expected: PASSIVE_SKILL_COUNT,
                found: passive,
            });
        }
        if extended {
            let mut professions = BTreeSet::new();
            let mut slugs = BTreeSet::new();
            for (i, p) in self.professions.iter().enumerate() {
                if !professions.insert((p.job, p.branch)) || !slugs.insert(&p.slug) {
                    return Err(CatalogError::Registration(format!(
                        "duplicate profession or slug {}:{} {}",
                        p.job, p.branch, p.slug
                    )));
                }
                let start = EXPECTED_PROFESSIONS.get(i).map_or(0, |old| old.skills);
                p.validate_registrations(start, &mut seen)?;
            }
            if seen.len() == SKILL_COUNT {
                return Err(CatalogError::Registration(
                    "missing extension records".into(),
                ));
            }
            return Ok(self.stats());
        }
        Ok(CatalogStats {
            professions: PROFESSION_COUNT,
            skills: skill_count,
            active,
            passive,
            scenarios,
        })
    }
}
