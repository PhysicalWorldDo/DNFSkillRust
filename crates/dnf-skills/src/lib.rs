//! Compiled skill rules and source-attributed catalog extensions.

pub mod blood_sword;
pub use dnf_catalog as catalog;
mod common;
pub use common::chain;
pub mod control;
pub mod fighter;
pub mod implementation;
mod live;
pub mod swordman;
pub use dnf_catalog::roster;

pub use blood_sword::{BloodSwordTrial, TrialError, TrialView};
pub use catalog::{
    ACTIVE_SKILL_COUNT, BundleHashes, CATALOG_SCHEMA, CaseSchema, CatalogError, CatalogSource,
    CatalogStats, KindSource, PASSIVE_SKILL_COUNT, PROFESSION_COUNT, ProfessionCatalog,
    SKILL_COUNT, SkillCatalog, SkillKey, SkillKeyParseError, SkillKind, SkillRecord,
    six_profession_catalog,
};
pub use control::{
    AirComboScript, AshenForkScript, BackstepScript, CrouchScript, DashThrustScript,
    FrontKickScript, GhostSlashScript, GoreCrossScript, GroundWaveScript, GuardScript, LeapScript,
    MoonlightSlashScript, MountainBreakerScript, ShoulderScript, StrikerUppercutScript,
    TripleSlashScript, UppercutScript,
};
pub use implementation::{
    BLOOD_SWORD_KEY, RuntimeAvailability, RuntimeStats, SkillImplementation, SkillRuntime,
    control_prototype_count, runtime_slice_count, skill_implementation,
};
pub use live::infighter::foundation::infighter_missing_target;
pub use live::infighter::split::{InfighterFollowUp, infighter_follow_up};
pub use live::mechanic::mechanic_body;
pub use roster::{ProfessionRoster, SkillRosterEntry, six_profession_roster};

pub const FIRST_SKILL_LABEL: &str = "0:103 Blood Sword";
pub mod profile;
pub mod registry;
