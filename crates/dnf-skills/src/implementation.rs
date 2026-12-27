//! CLI compatibility projection of the same registry used for practice.
//! A replay check verifies behavior separately from trial availability.

use crate::catalog::{SkillKey, SkillRecord, six_profession_catalog};

/// Runtime capability is projected onto import records by the rule crate.
pub trait SkillRuntime {
    fn implementation(&self) -> SkillImplementation;
    fn runtime_availability(&self) -> RuntimeAvailability {
        self.implementation().availability
    }
}

impl SkillRuntime for SkillRecord {
    fn implementation(&self) -> SkillImplementation {
        skill_implementation(self.key())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeStats {
    pub playable_slice: usize,
    pub control_prototypes: usize,
    pub catalog_only: usize,
}

impl RuntimeStats {
    pub fn count<'a>(skills: impl IntoIterator<Item = &'a SkillRecord>) -> Self {
        let mut stats = Self::default();
        for skill in skills {
            match skill.runtime_availability() {
                RuntimeAvailability::PlayableSlice => stats.playable_slice += 1,
                RuntimeAvailability::ControlPrototype => stats.control_prototypes += 1,
                RuntimeAvailability::CatalogOnly => stats.catalog_only += 1,
            }
        }
        stats
    }
}

/// Stable key used by the original single-skill trace command.
pub const BLOOD_SWORD_KEY: SkillKey = SkillKey::new(0, 3, 103);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeAvailability {
    /// A Rust trial slice exists and can be entered, but not every branch or
    /// acceptance layer is complete.
    PlayableSlice,
    /// A real Rust control script exists and passes a scoped legacy trace
    /// comparison, but is not yet wired to the normal interactive entry.
    ControlPrototype,
    /// Catalog metadata is available, but no Rust rules can execute the skill.
    CatalogOnly,
}

impl RuntimeAvailability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PlayableSlice => "playable_slice",
            Self::ControlPrototype => "control_prototype",
            Self::CatalogOnly => "catalog_only",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PlayableSlice => "可进入试炼",
            Self::ControlPrototype => "Rust 控制原型（旧用例子集）",
            Self::CatalogOnly => "未登记试炼",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillImplementation {
    pub availability: RuntimeAvailability,
    /// Evidence-scoped explanation suitable for CLI and UI output.
    pub detail: &'static str,
}

/// Return the current Rust runtime status for one registered skill key.
pub fn skill_implementation(key: SkillKey) -> SkillImplementation {
    let Some(skill) = crate::registry::registered(key) else {
        return SkillImplementation {
            availability: RuntimeAvailability::CatalogOnly,
            detail: "无对应的试炼入口",
        };
    };
    SkillImplementation {
        availability: RuntimeAvailability::PlayableSlice,
        detail: if skill.is_linked_active() {
            "通过主技能演练观察该主动技能的参与。仅施放主技能一次，本项不能单独施放或配栏。"
        } else if !skill.is_legacy() && skill.kind == dnf_catalog::SkillKind::Passive {
            "按实测预设施放关联主动技能，观察被动参与的场景。尚未验证被动启停差异。"
        } else if !skill.is_legacy() {
            "仅开放有实机动作记录的形态。命中按场上碰撞判定，未核实伤害不扣血。"
        } else if skill.kind == dnf_catalog::SkillKind::Passive {
            "被动技能通过关联招式或受击场景演示，具体操作见 F2。"
        } else {
            "可在六职业试炼场中操作或播放演示，施放受当前动作、冷却和资源限制。"
        },
    }
}

/// Number of entries that can currently be entered in the Rust lab.
pub fn runtime_slice_count() -> usize {
    RuntimeStats::count(six_profession_catalog().skills()).playable_slice
}

/// Number of entries with a scoped Rust control prototype today.
pub fn control_prototype_count() -> usize {
    RuntimeStats::count(six_profession_catalog().skills()).control_prototypes
}
