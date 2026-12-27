//! Stable skill identity, shared independently of catalog loading.
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProfessionKey {
    pub job: u32,
    pub branch: u32,
}

impl ProfessionKey {
    pub const fn new(job: u32, branch: u32) -> Self {
        Self { job, branch }
    }
    pub const fn skill(self, id: u32) -> SkillKey {
        SkillKey::new(self.job, self.branch, id)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SkillKey {
    pub job: u32,
    pub branch: u32,
    pub id: u32,
}

impl SkillKey {
    pub const fn new(job: u32, branch: u32, id: u32) -> Self {
        Self { job, branch, id }
    }
}

impl fmt::Display for SkillKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.job, self.branch, self.id)
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[error("skill key must be job:branch:id, got {0:?}")]
pub struct SkillKeyParseError(pub String);

impl FromStr for SkillKey {
    type Err = SkillKeyParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.split(':');
        let parsed = (|| {
            let job = parts.next()?.parse().ok()?;
            let branch = parts.next()?.parse().ok()?;
            let id = parts.next()?.parse().ok()?;
            (parts.next().is_none()).then_some(Self { job, branch, id })
        })();
        parsed.ok_or_else(|| SkillKeyParseError(text.to_owned()))
    }
}

impl SkillKey {
    pub const fn profession(self) -> ProfessionKey {
        ProfessionKey::new(self.job, self.branch)
    }
}
