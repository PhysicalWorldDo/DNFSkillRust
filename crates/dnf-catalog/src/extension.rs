//! Source-attributed, append-only registrations. Input files deliberately have
//! no legacy digest, review, raw cases or kind-source fields.
use crate::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    schema: u32,
    source: String,
    professions: Vec<Profession>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profession {
    job: u32,
    branch: u32,
    slug: String,
    name: String,
    skills: Vec<Skill>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Skill {
    skill: u32,
    name: String,
    #[serde(default)]
    original: String,
    kind: SkillKind,
    action: Option<i32>,
    // Accept an explicit null for missing preset data, not an omitted field.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    level: Option<u32>,
    required: u32,
    maximum: u32,
    path: String,
    icon: Option<(String, u32)>,
    window_ms: Option<u32>,
    #[serde(default)]
    cooldown: Vec<u32>,
    #[serde(default)]
    cost: Vec<u32>,
    #[serde(default)]
    objects: Vec<u32>,
    #[serde(default)]
    manifest: Map<String, Value>,
    source: Option<String>,
    controls: Option<Controls>,
    scenarios: Option<Vec<Value>>,
}

impl Skill {
    fn record(self, job: u32, branch: u32, source: &str) -> SkillRecord {
        let (cases_schema, cases) = match self.scenarios {
            None => (CaseSchema::Unrecorded, Value::Null),
            Some(rows) => (CaseSchema::Scenarios, json!({ "scenarios": rows })),
        };
        SkillRecord {
            job,
            branch,
            skill: self.skill,
            name: self.name,
            original: self.original,
            kind: self.kind,
            kind_source: KindSource::ClientIndex,
            action: self.action,
            level: self.level.unwrap_or_default(),
            required: self.required,
            maximum: self.maximum,
            path: self.path,
            icon: self.icon.unwrap_or_default(),
            window_ms: self.window_ms,
            cooldown: self.cooldown,
            cost: self.cost,
            objects: self.objects,
            manifest: Value::Object(self.manifest),
            registration: Some(Registration {
                source: self.source.unwrap_or_else(|| source.to_owned()),
                level_known: self.level.is_some(),
                controls: self.controls,
            }),
            cases_schema,
            cases,
            hashes: None,
            source_dir: String::new(),
            legacy_status: String::new(),
        }
    }
}

impl SkillCatalog {
    /// Append named JSON batches as one transaction. A later batch can supply
    /// the target of an earlier batch's linked skill. No key can be replaced.
    pub fn with_extensions(mut self, batches: &[(&str, &str)]) -> Result<Self, CatalogError> {
        self.validate()?;
        for &(file, text) in batches {
            let batch: Batch = serde_json::from_str(text)
                .map_err(|e| CatalogError::Json(format!("{file}: {e}")))?;
            if batch.schema != 1 || batch.source.trim().is_empty() || batch.professions.is_empty() {
                return Err(CatalogError::Registration(format!(
                    "{file}: expected schema 1, a source and professions"
                )));
            }
            for p in batch.professions {
                let (job, branch) = (p.job, p.branch);
                if p.skills.is_empty() {
                    return Err(CatalogError::Registration(format!(
                        "{file}: empty profession {job}:{branch}"
                    )));
                }
                let skills = p
                    .skills
                    .into_iter()
                    .map(|s| s.record(job, branch, &batch.source));
                match self
                    .professions
                    .iter_mut()
                    .find(|r| (r.job, r.branch) == (job, branch))
                {
                    Some(existing) => {
                        if existing.slug != p.slug || existing.name != p.name {
                            return Err(CatalogError::Registration(format!(
                                "{file}: conflicting identity for {job}:{branch}"
                            )));
                        }
                        existing.skills.extend(skills);
                    }
                    None => self.professions.push(ProfessionCatalog {
                        job,
                        branch,
                        slug: p.slug,
                        name: p.name,
                        skills: skills.collect(),
                    }),
                }
            }
            self.schema = EXTENDED_CATALOG_SCHEMA;
        }
        self.validate()?;
        Ok(self)
    }
}

impl ProfessionCatalog {
    pub(crate) fn validate_registrations(
        &self,
        start: usize,
        seen: &mut BTreeSet<SkillKey>,
    ) -> Result<(), CatalogError> {
        // 115us advancement slots plus the CN female Priest's fifth branch.
        // Dark Knight uses branch zero. Paramedic is valid even without a
        // 7142 preset. Creator is outside this lab.
        let valid = matches!(
            (self.job, self.branch),
            (0 | 2 | 3 | 5 | 8 | 11 | 14 | 16, 1..=5)
                | (1 | 4 | 6 | 7 | 12 | 13 | 15, 1..=4)
                | (9, 0)
        );
        if !valid
            || self.slug.trim().is_empty()
            || self.name.trim().is_empty()
            || self.skills.is_empty()
        {
            return Err(CatalogError::Registration(format!(
                "invalid profession {}:{} {:?}",
                self.job, self.branch, self.slug
            )));
        }
        for skill in &self.skills[start..] {
            let key = skill.key();
            if !seen.insert(key) {
                return Err(CatalogError::DuplicateSkill(key));
            }
            if let Err(reason) = self.check_skill(skill) {
                return Err(CatalogError::SkillField {
                    key,
                    message: reason.into(),
                });
            }
        }
        Ok(())
    }

    fn check_skill(&self, skill: &SkillRecord) -> Result<(), &'static str> {
        let entry = skill.registration.as_ref().ok_or("missing registration")?;
        if (skill.job, skill.branch) != (self.job, self.branch)
            || skill.name.trim().is_empty()
            || skill.path.trim().is_empty()
            || entry.source.trim().is_empty()
            || !skill.manifest.is_object()
        {
            return Err("invalid identity or missing source");
        }
        if skill.hashes.is_some()
            || !skill.source_dir.is_empty()
            || !skill.legacy_status.is_empty()
            || skill.kind_source != KindSource::ClientIndex
        {
            return Err("registration cannot claim legacy provenance");
        }
        if skill.level > skill.maximum || (!entry.level_known && skill.level != 0) {
            return Err("invalid learned level");
        }
        if !skill.icon.0.is_empty() && !skill.icon.0.to_ascii_lowercase().ends_with(".img") {
            return Err("invalid icon reference");
        }
        if let Some(controls) = &entry.controls {
            self.check_controls(controls)?;
        }
        self.check_linked_active(skill)?;
        match skill.cases_schema {
            CaseSchema::Unrecorded if skill.cases.is_null() => Ok(()),
            CaseSchema::Scenarios => {
                let rows = skill.cases["scenarios"]
                    .as_array()
                    .ok_or("missing scenarios")?;
                if rows.is_empty() || rows.len() != skill.controls().tags.len() {
                    return Err("expected one scenario per variant");
                }
                for (variant, row) in rows.iter().enumerate() {
                    check_scenario(row, variant)?;
                }
                Ok(())
            }
            _ => Err("invalid registration cases"),
        }
    }

    fn check_controls(&self, c: &Controls) -> Result<(), &'static str> {
        let count = c.tags.len();
        if c.selected as usize >= count
            || c.notes.len() != count
            || c.tags.iter().any(|tag| tag.trim().is_empty())
            || !c.speed.is_finite()
            || c.speed <= 0.
            || c.demo.as_ref().is_some_and(|ids| ids.len() != count)
            || matches!(&c.related, Some(Related::Variants(ids)) if ids.len() != count)
        {
            return Err("inconsistent controls, variant count or speed");
        }
        for id in c.primary.iter().chain(c.demo.iter().flatten()) {
            if self
                .find(*id)
                .is_none_or(|s| s.kind != SkillKind::Active || s.is_linked_active())
            {
                return Err("demonstration must name an independent active of the same profession");
            }
        }
        for variant in 0..count {
            if c.linked(variant as u32)
                .is_some_and(|id| self.find(id).is_none())
            {
                return Err("missing linked skill in this profession");
            }
        }
        Ok(())
    }
}

fn check_scenario(row: &Value, variant: usize) -> Result<(), &'static str> {
    let options = &row["options"];
    let until = row["until"].as_f64().ok_or("missing scenario duration")?;
    let inputs = row["inputs"].as_array().ok_or("missing scenario inputs")?;
    if row["type"]
        .as_str()
        .is_none_or(|name| name.trim().is_empty())
        || !options.is_object()
        || options
            .get("variant")
            .is_some_and(|v| v.as_u64() != Some(variant as u64))
        || until <= 0.
        || inputs.is_empty()
    {
        return Err("invalid scenario type, variant, duration or inputs");
    }
    let mut previous = 0.;
    for input in inputs {
        let (time, key, down) = if input.is_array() {
            (&input[0], &input[1], &input[2])
        } else {
            (&input["time"], &input["key"], &input["down"])
        };
        let time = time.as_f64().ok_or("missing input time")?;
        if !(previous..=until).contains(&time)
            || key.as_str().is_none_or(|key| key.trim().is_empty())
            || !down.is_boolean()
        {
            return Err("invalid or out-of-order scenario input");
        }
        previous = time;
    }
    Ok(())
}
