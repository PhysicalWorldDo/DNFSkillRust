use dnf_catalog::{SkillKey, six_profession_catalog};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Input {
    pub time: f64,
    pub key: String,
    pub down: bool,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
}
impl Input {
    pub fn new(time: f64, key: impl Into<String>, down: bool) -> Self {
        Self {
            time,
            key: key.into(),
            down,
            params: Value::Null,
        }
    }
    fn read(row: &Value) -> Option<Self> {
        if row.is_object() {
            return serde_json::from_value(row.clone()).ok();
        }
        Some(Self {
            time: row[0].as_f64()?,
            key: row[1].as_str()?.into(),
            down: row[2].as_bool()?,
            params: row[3].clone(),
        })
    }
}

#[derive(Debug, Error)]
pub enum ScenarioError {
    #[error("没有登记技能 {0}")]
    Unknown(SkillKey),
    #[error("技能 {0} 没有形态 {1}")]
    Variant(SkillKey, u32),
    #[error("技能 {0} 输入格式错误")]
    Input(SkillKey),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenario {
    #[serde(with = "key_text")]
    pub key: SkillKey,
    pub options: Value,
    pub inputs: Vec<Input>,
    pub until: f64,
}

pub(crate) mod key_text {
    use super::SkillKey;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(key: &SkillKey, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(key)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<SkillKey, D::Error> {
        String::deserialize(d)?.parse().map_err(D::Error::custom)
    }
}

impl Scenario {
    pub fn new(key: SkillKey, variant: u32) -> Result<Self, ScenarioError> {
        let s = six_profession_catalog()
            .find(key)
            .ok_or(ScenarioError::Unknown(key))?;
        let v = variant as usize;
        if v >= s.controls().tags.len() {
            return Err(ScenarioError::Variant(key, variant));
        }
        let c = &s.cases;
        // Both awakening links share the imported cast settings. Only the
        // first link needs the separate sword activation in the demo.
        let majin = key == SkillKey::new(0, 3, 345);
        let case = if majin { 0 } else { v };
        let (mut options, raw, mut until) = if let Some(row) = c["scenarios"].get(case) {
            (
                row["options"].clone(),
                row["inputs"].clone(),
                row["until"].as_f64().ok_or(ScenarioError::Input(key))?,
            )
        } else if !s.is_legacy() {
            // A new branch must provide its own observed input sequence.
            return Err(ScenarioError::Input(key));
        } else if key.job == 1 {
            (
                c["initial"].clone(),
                c.get("inputs").unwrap_or(&c["tap"]).clone(),
                c["duration"].as_f64().unwrap_or(5000.),
            )
        } else {
            let target = if c["target"].is_object() {
                c["target"].clone()
            } else {
                json!({"dx":100,"mode":"bag"})
            };
            let rows = c["inputs"].get(v).cloned().unwrap_or_else(|| match key.id {
                170 => json!([
                    [0, "linked", true],
                    [39, "linked", false],
                    [78, "A", true],
                    [117, "A", false]
                ]),
                37 | 246 => json!([
                    [0, "linked", true],
                    [39, "linked", false],
                    [300, "A", true],
                    [339, "A", false]
                ]),
                _ => json!([[0, "A", true], [39, "A", false]]),
            });
            (json!({"seed":20261220,"targets":[target]}), rows, 14500.)
        };
        options["variant"] = variant.into();
        // F3 pauses at the scenario boundary. The original 3.5 s ring
        // preview ends before several members can attack. Keep the same
        // input and use the full observed window for their demonstrations.
        if key == SkillKey::new(3,2,310)
            || (matches!((key.job, key.branch, key.id), (3, 2, 25 | 44..=47 | 76..=80))
            && s.is_linked_active()
            && s.controls().primary == Some(310))
        {
            until = until.max(5850.);
        }
        if key == SkillKey::new(3, 2, 96) {
            // The original 2.35 s preview ends before Lamos is placed.
            until = until.max(12500.);
        }
        if matches!((key.job, key.branch, key.id), (3, 2, 21..=24 | 315)) {
            // The 2.35 s preview ended before the first autonomous hit.
            until = until.max(7000.);
        }
        // Headshot is demonstrated by Western Fire, which turns before
        // firing. Start both demos with the fixed bag behind the actor.
        if matches!((key.job, key.branch, key.id), (2, 1, 5 | 20)) {
            options["dir"] = (-1).into();
        }
        let mut inputs = raw
            .as_array()
            .and_then(|rows| rows.iter().map(Input::read).collect::<Option<Vec<_>>>())
            .ok_or(ScenarioError::Input(key))?;
        // Keep the original Punto Wave demonstration. A real Chaser
        // shortcut fires on a recent hit and never starts a spear attack.
        if key == SkillKey::new(3, 3, 320) {
            for input in &mut inputs {
                if input.key == "A" {
                    input.key = "linked".into();
                }
            }
        }
        if majin && variant == 0 {
            const LEAD_MS: f64 = 1000.;
            for input in &mut inputs {
                input.time += LEAD_MS;
            }
            inputs.splice(
                0..0,
                [
                    Input::new(0., "linked", true),
                    Input::new(39., "linked", false),
                ],
            );
            until += LEAD_MS;
        }
        // Use the free-practice buttons, allowing time for hit stop on the bag.
        if key == SkillKey::new(1, 2, 17) {
            inputs = vec![
                Input::new(0., "jump", true),
                Input::new(50., "jump", false),
                Input::new(220., "A", true),
                Input::new(280., "A", false),
                Input::new(520., "A", true),
                Input::new(575., "A", false),
            ];
        }
        if key == SkillKey::new(1, 2, 84) {
            inputs = vec![
                Input::new(0., "right", true),
                Input::new(45., "right", false),
                Input::new(90., "right", true),
                Input::new(205., "X", true),
                Input::new(250., "X", false),
                Input::new(460., "X", true),
                Input::new(505., "X", false),
                Input::new(590., "right", false),
            ];
        }
        if key.job == 0 && key.id == 17 && s.is_legacy() {
            inputs = vec![Input::new(0., "jump", true), Input::new(50., "jump", false)];
            for time in [155., 480., 805.] {
                inputs.extend([
                    Input::new(time, "X", true),
                    Input::new(time + 45., "X", false),
                ]);
            }
        }
        Ok(Self {
            key,
            options,
            inputs,
            until,
        })
    }
    pub fn variant(&self) -> u32 {
        self.options["variant"].as_u64().unwrap_or(0) as u32
    }
    pub fn all() -> impl Iterator<Item = Result<Self, ScenarioError>> {
        six_profession_catalog()
            .skills()
            .flat_map(|s| (0..s.controls().tags.len() as u32).map(move |v| Self::new(s.key(), v)))
    }
}
