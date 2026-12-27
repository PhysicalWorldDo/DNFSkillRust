//! Published practice input labels. This data has no execution status.
use crate::{SkillKey, SkillRecord};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Related {
    One(u32),
    Variants(Vec<u32>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controls {
    pub tags: Vec<String>,
    pub notes: Vec<String>,
    pub link: Option<String>,
    pub primary: Option<u32>,
    pub related: Option<Related>,
    pub demo: Option<Vec<u32>>,
    pub selected: u32,
    pub speed: f64,
}

impl Controls {
    pub fn demonstration(&self, variant: u32) -> Option<u32> {
        self.demo
            .as_ref()
            .and_then(|v| v.get(variant as usize))
            .copied()
            .or(self.primary)
    }
    pub fn linked(&self, variant: u32) -> Option<u32> {
        match self.related.as_ref()? {
            Related::One(id) => Some(*id),
            Related::Variants(ids) => ids.get(variant as usize).copied(),
        }
    }
}

impl SkillRecord {
    /// The 115us default input, independent of trial availability and shortcut layout.
    /// U/D/L/R are directional taps, '&' requires a held direction, S denotes Space.
    pub fn command(&self) -> Option<&'static str> {
        static COMMANDS: LazyLock<BTreeMap<SkillKey, &str>> = LazyLock::new(|| {
            include_str!("../data/commands.tsv")
                .lines()
                .map(|line| {
                    let (key, command) = line.split_once('\t').expect("command row");
                    (key.parse().expect("qualified command key"), command)
                })
                .collect()
        });
        COMMANDS.get(&self.key()).copied()
    }

    /// An index entry without practice inputs exposes no selectable variant.
    pub fn controls(&self) -> &Controls {
        static EMPTY: LazyLock<Controls> = LazyLock::new(Controls::default);
        static LEGACY: LazyLock<BTreeMap<SkillKey, Controls>> = LazyLock::new(|| {
            let raw: BTreeMap<String, Controls> =
                serde_json::from_str(include_str!("../data/controls.json"))
                    .expect("invalid controls");
            raw.into_iter()
                .map(|(key, row)| (key.parse().expect("qualified control key"), row))
                .collect()
        });
        match &self.registration {
            Some(entry) => entry.controls.as_ref().unwrap_or(&EMPTY),
            None => &LEGACY[&self.key()],
        }
    }
}
