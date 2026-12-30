use crate::{CatalogError, Controls, SkillKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Version and fixed inventory of the original six-profession import.
pub const CATALOG_SCHEMA: u32 = 1;
/// The full catalog with independently sourced registrations appended.
pub const EXTENDED_CATALOG_SCHEMA: u32 = 2;
pub const PROFESSION_COUNT: usize = 6;
pub const SKILL_COUNT: usize = 331;
pub const ACTIVE_SKILL_COUNT: usize = 221;
pub const PASSIVE_SKILL_COUNT: usize = 110;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    Active,
    Passive,
}

impl SkillKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Passive => "passive",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "主动",
            Self::Passive => "被动",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindSource {
    /// The legacy manifest has an explicit `type` string.
    Manifest,
    /// The legacy manifest omitted `type`; the old six-profession review and
    /// executable skill module classify this entry as active.
    LegacyReview,
    /// Supplied by a separate, source-attributed 115us registration.
    ClientIndex,
}

impl KindSource {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Manifest => "旧 manifest.type",
            Self::LegacyReview => "旧复核文档补正（manifest 缺 type）",
            Self::ClientIndex => "115us 技能登记",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseSchema {
    /// `cases.scenarios` is an array (220 entries in the original snapshot).
    Scenarios,
    /// Older per-skill case layouts (`initial/inputs/...`, `fixtures/...`,
    /// `windows/...`, etc.); the complete file is retained in `cases`.
    Legacy,
    /// No demonstration was supplied. Never use a legacy fallback for this.
    Unrecorded,
}

impl CaseSchema {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Scenarios => "scenarios（统一场景数组）",
            Self::Legacy => "旧版 cases 结构（原样保留）",
            Self::Unrecorded => "未登记演示",
        }
    }
}

/// SHA-256 digests (lowercase hex) of the six legacy per-skill source files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleHashes {
    pub manifest_sha256: String,
    pub moves_sha256: String,
    pub audio_sha256: String,
    pub cases_sha256: String,
    pub review_sha256: String,
    pub skill_module_sha256: String,
}

impl BundleHashes {
    pub fn all(&self) -> [(&'static str, &str); 6] {
        [
            ("manifest.json", &self.manifest_sha256),
            ("moves.json", &self.moves_sha256),
            ("audio.json", &self.audio_sha256),
            ("cases.json", &self.cases_sha256),
            ("review.md", &self.review_sha256),
            ("skill.mjs", &self.skill_module_sha256),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogSource {
    pub lab: String,
    pub legacy_root: String,
    pub provenance: String,
    pub notes: String,
}

/// Provenance and optional practice inputs for a non-legacy entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    pub source: String,
    /// False if the preset was unavailable. A learned level of zero is distinct.
    pub level_known: bool,
    pub controls: Option<Controls>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfessionCatalog {
    pub job: u32,
    pub branch: u32,
    pub slug: String,
    pub name: String,
    pub skills: Vec<SkillRecord>,
}

impl ProfessionCatalog {
    pub fn find(&self, id: u32) -> Option<&SkillRecord> {
        self.skills.iter().find(|skill| skill.skill == id)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkillRecord {
    pub job: u32,
    pub branch: u32,
    pub skill: u32,
    pub name: String,
    pub original: String,
    pub kind: SkillKind,
    pub kind_source: KindSource,
    pub action: Option<i32>,
    pub level: u32,
    /// Skill-tree unlock level and IMG coordinates. An empty path means no icon.
    pub required: u32,
    pub icon: (String, u32),
    pub maximum: u32,
    /// Original skill source path.
    pub path: String,
    /// Legacy review state (`待核` for every entry in this import).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub legacy_status: String,
    pub window_ms: Option<u32>,
    /// `[base/lv1, max-level]` values as recorded by the legacy manifest.
    pub cooldown: Vec<u32>,
    pub cost: Vec<u32>,
    pub objects: Vec<u32>,
    /// Directory under the legacy `authored` root, e.g. `0/103/3`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_dir: String,
    pub cases_schema: CaseSchema,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hashes: Option<BundleHashes>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration: Option<Registration>,
    /// Complete legacy manifest, or additional data from a new registration.
    pub manifest: Value,
    /// Complete legacy cases file. Most entries use `scenarios`; 1:2:47 uses
    /// the older `fixtures` / `variants` / `interactions` schema. Null if unrecorded.
    pub cases: Value,
}

impl SkillRecord {
    pub fn key(&self) -> SkillKey {
        SkillKey::new(self.job, self.branch, self.skill)
    }

    pub fn is_legacy(&self) -> bool {
        self.registration.is_none()
    }

    /// The original demonstration is owned by another skill.
    pub fn has_linked_observation(&self) -> bool {
        !self.is_legacy()
            && self.kind == SkillKind::Active
            && self.manifest.get("live_linked").is_some()
    }

    /// Most linked observations have no independent input. Chaser also
    /// has a paid, actionless launch confirmed after a weapon hit.
    pub fn is_linked_active(&self) -> bool {
        self.has_linked_observation()
            && !(self.key() == SkillKey::new(3, 3, 320) && self.manifest["chaser_launcher"] == true)
    }

    /// The preset's observed level. Missing presets do not imply unlearned skills.
    pub fn learned_level(&self) -> Option<u32> {
        self.registration
            .as_ref()
            .is_none_or(|entry| entry.level_known)
            .then_some(self.level)
    }

    /// Original authored directory or the source named by the extension.
    pub fn source(&self) -> &str {
        self.registration
            .as_ref()
            .map_or(&self.source_dir, |entry| &entry.source)
    }

    /// Number of scenarios in the uniform `cases.scenarios` schema. An older
    /// legacy-schema file returns zero; its full source is still in `cases`.
    pub fn scenario_count(&self) -> usize {
        self.cases
            .get("scenarios")
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    }

    pub fn scenario_names(&self) -> Vec<&str> {
        self.cases
            .get("scenarios")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|scenario| scenario.get("type").and_then(Value::as_str))
            .collect()
    }

    pub fn cooldown_ms_range(&self) -> Option<(u32, u32)> {
        let first = *self.cooldown.first()?;
        let last = *self.cooldown.last()?;
        Some((first, last))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkillCatalog {
    pub schema: u32,
    /// Provenance for the embedded legacy snapshot only. Extensions carry
    /// their own source on each skill and never inherit these bundle details.
    pub source: CatalogSource,
    pub professions: Vec<ProfessionCatalog>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatalogStats {
    pub professions: usize,
    pub skills: usize,
    pub active: usize,
    pub passive: usize,
    pub scenarios: usize,
}

impl SkillCatalog {
    pub fn from_json_str(json: &str) -> Result<Self, CatalogError> {
        let catalog: Self =
            serde_json::from_str(json).map_err(|error| CatalogError::Json(error.to_string()))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn profession(&self, job: u32, branch: u32) -> Option<&ProfessionCatalog> {
        self.professions
            .iter()
            .find(|profession| profession.job == job && profession.branch == branch)
    }

    pub fn profession_by_slug(&self, slug: &str) -> Option<&ProfessionCatalog> {
        self.professions
            .iter()
            .find(|profession| profession.slug == slug)
    }

    pub fn find(&self, key: SkillKey) -> Option<&SkillRecord> {
        self.profession(key.job, key.branch)?.find(key.id)
    }

    /// Parse a `job:branch:id` key and look it up.
    pub fn find_text(&self, key: &str) -> Option<&SkillRecord> {
        key.parse::<SkillKey>().ok().and_then(|key| self.find(key))
    }

    pub fn skills(&self) -> impl Iterator<Item = &SkillRecord> {
        self.professions
            .iter()
            .flat_map(|profession| profession.skills.iter())
    }

    pub fn stats(&self) -> CatalogStats {
        let mut stats = CatalogStats {
            professions: self.professions.len(),
            ..CatalogStats::default()
        };
        for skill in self.skills() {
            stats.skills += 1;
            match skill.kind {
                SkillKind::Active => stats.active += 1,
                SkillKind::Passive => stats.passive += 1,
            }
            stats.scenarios += skill.scenario_count();
        }
        stats
    }
}
