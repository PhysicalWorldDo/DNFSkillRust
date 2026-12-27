//! Lightweight rosters projected from the validated catalogs.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillRosterEntry {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub original: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub action: Option<i32>,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProfessionRoster {
    pub job: u32,
    pub branch: u32,
    pub slug: String,
    pub name: String,
    pub skills: Vec<SkillRosterEntry>,
}

/// Original menu order followed by independently registered professions.
pub fn six_profession_roster() -> Vec<ProfessionRoster> {
    project(crate::six_profession_catalog())
}

/// The six imported professions and all 331 historical skills, in menu order.
pub fn legacy_roster() -> Vec<ProfessionRoster> {
    project(crate::legacy_catalog())
}

fn project(catalog: &crate::SkillCatalog) -> Vec<ProfessionRoster> {
    catalog
        .professions
        .iter()
        .map(|profession| ProfessionRoster {
            job: profession.job,
            branch: profession.branch,
            slug: profession.slug.clone(),
            name: profession.name.clone(),
            skills: profession
                .skills
                .iter()
                .map(|skill| SkillRosterEntry {
                    id: skill.skill,
                    name: skill.name.clone(),
                    original: skill.original.clone(),
                    kind: Some(skill.kind.as_str().to_owned()),
                    action: skill.action,
                    level: skill.learned_level(),
                    path: skill.path.clone(),
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn six_profession_roster_has_331_unique_skill_ids_per_job() {
        let roster = legacy_roster();
        assert_eq!(roster.len(), 6);
        assert_eq!(roster.iter().map(|r| r.skills.len()).sum::<usize>(), 331);
        assert_eq!(
            roster.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["女散打", "剑魂", "鬼泣", "狂战士", "阿修罗", "剑影"]
        );
        for profession in roster {
            let unique: HashSet<u32> = profession.skills.iter().map(|s| s.id).collect();
            assert_eq!(unique.len(), profession.skills.len(), "{}", profession.name);
        }
    }

    #[test]
    fn roster_is_the_typed_catalog_projection() {
        let roster = six_profession_roster();
        let catalog = crate::six_profession_catalog();
        let projected: Vec<_> = catalog
            .skills()
            .map(|skill| {
                (
                    skill.key(),
                    skill.name.as_str(),
                    skill.kind.as_str(),
                    skill.action,
                    skill.learned_level(),
                )
            })
            .collect();
        let actual: Vec<_> = roster
            .iter()
            .flat_map(|profession| {
                profession.skills.iter().map(move |skill| {
                    (
                        crate::SkillKey::new(profession.job, profession.branch, skill.id),
                        skill.name.as_str(),
                        skill.kind.as_deref().unwrap(),
                        skill.action,
                        skill.level,
                    )
                })
            })
            .collect();
        assert_eq!(actual, projected);
    }
}
