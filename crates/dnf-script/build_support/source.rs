//! Compile directory sources to the original schema 1 grammar. Only the build
//! and source tests need the directory syntax. No paths go into the output.
use crate::{Block, Field, SkillScript, Value, parse_document};
use anyhow::{Context, Result, bail, ensure};
use dnf_core::{ProfessionKey, SkillKey};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Namespace {
    Scene,
    Legacy,
    Extension,
}

pub fn files(root: &Path) -> Result<Vec<PathBuf>> {
    fn collect(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let ty = item.file_type()?;
            ensure!(
                !ty.is_symlink(),
                "unexpected link {}",
                item.path().display()
            );
            if ty.is_dir() {
                collect(&item.path(), paths)?;
            } else if item.path().extension().is_some_and(|s| s == "dnfscript") {
                paths.push(item.path());
            }
        }
        Ok(())
    }
    let mut paths = vec![];
    collect(root, &mut paths)?;
    paths.sort();
    Ok(paths)
}

/// Extract exact block text (including original numbers and strings) with the
/// parser's line numbers. Each top-level definition starts on its own line.
pub fn visit(text: &str, mut f: impl FnMut(Namespace, Block, &str) -> Result<()>) -> Result<()> {
    let (header, body) = text.split_once('\n').context("missing namespace")?;
    let ns = match header {
        "namespace scene" => Namespace::Scene,
        "namespace legacy" => Namespace::Legacy,
        "namespace extension" => Namespace::Extension,
        _ => bail!("invalid namespace {header:?}"),
    };
    let doc = parse_document(body)?;
    ensure!(!doc.blocks.is_empty(), "empty script");
    let offsets: Vec<_> = std::iter::once(0)
        .chain(body.match_indices('\n').map(|(pos, _)| pos + 1))
        .collect();
    let mut blocks = doc.blocks.into_iter().peekable();
    while let Some(block) = blocks.next() {
        let start = offsets[block.span.line - 1];
        let end = blocks
            .peek()
            .map_or(body.len(), |next| offsets[next.span.line - 1]);
        ensure!(
            start < end && block.span.column == 1,
            "top-level block must start at column 1"
        );
        ensure!(
            matches!(block.header.as_slice(), [Value::String(id), Value::Word(schema), Value::Number(v)]
            if !id.is_empty() && schema=="schema" && v.raw=="1"),
            "invalid {} header at {}",
            block.kind,
            block.span
        );
        f(ns, block, &body[start..end])?;
    }
    Ok(())
}

fn skill_key(s: &str) -> Result<SkillKey> {
    let key: SkillKey = s.parse()?;
    ensure!(
        key.to_string() == s && (key.branch > 0 || key.job == 9),
        "invalid key {s}"
    );
    Ok(key)
}
fn profession_key(s: &str) -> Result<ProfessionKey> {
    Ok(skill_key(&format!("{s}:0"))?.profession())
}

fn fields(out: &mut String, rows: &[Field]) -> Result<()> {
    for row in rows {
        write!(out, "  {}", row.key)?;
        for value in &row.values {
            match value {
                Value::String(s) => write!(out, " {s:?}")?,
                Value::Number(v) => write!(out, " {}", v.raw)?,
                _ => bail!("invalid {} field", row.key),
            }
        }
        out.push('\n');
    }
    Ok(())
}

#[derive(Default)]
pub struct Bindings {
    skills: BTreeMap<SkillKey, Block>,
    professions: BTreeMap<ProfessionKey, (Namespace, Block)>,
    slots: BTreeMap<ProfessionKey, Block>,
}

pub struct Expanded {
    pub legacy: String,
    pub extension: String,
    pub forms: BTreeMap<SkillKey, (String, u32)>,
    /// Only the newer, branch-indexed professions reference a CHR slot table.
    pub slot_owners: BTreeMap<ProfessionKey, ProfessionKey>,
}

impl Bindings {
    pub fn add(&mut self, ns: Namespace, block: Block) -> Result<()> {
        ensure!(ns != Namespace::Scene, "bindings in scene namespace");
        let id = block.header[0]
            .as_str()
            .context("missing source id")?
            .to_owned();
        let unique = match block.kind.as_str() {
            "skill" => self.skills.insert(skill_key(&id)?, block).is_none(),
            "profession" => self
                .professions
                .insert(profession_key(&id)?, (ns, block))
                .is_none(),
            "slots" => {
                ensure!(
                    ns == Namespace::Extension
                        && block.blocks.is_empty()
                        && block
                            .fields
                            .iter()
                            .all(|f| matches!(f.key.as_str(), "motion" | "attack")),
                    "invalid slots {id}"
                );
                self.slots.insert(profession_key(&id)?, block).is_none()
            }
            _ => bail!("unknown binding {}", block.kind),
        };
        ensure!(unique, "duplicate definition {id}");
        Ok(())
    }

    pub fn expand(self) -> Result<Expanded> {
        let mut result = Expanded {
            legacy: String::new(),
            extension: String::new(),
            forms: BTreeMap::new(),
            slot_owners: BTreeMap::new(),
        };
        let mut targets = BTreeMap::new();
        let mut used_slots = BTreeSet::new();
        for (actor, (ns, mut p)) in self.professions {
            ensure!(p.blocks.is_empty(), "profession uses bind fields");
            let mut shared = vec![];
            let mut slots = None;
            let mut bindings = BTreeMap::new();
            for field in std::mem::take(&mut p.fields) {
                match (field.key.as_str(), field.values.as_slice()) {
                    ("slots", [Value::String(id)])
                        if ns == Namespace::Extension && slots.is_none() =>
                    {
                        let owner = profession_key(id)?;
                        ensure!(owner.job == actor.job, "foreign slots {id}");
                        used_slots.insert(owner);
                        result.slot_owners.insert(actor, owner);
                        slots = Some(
                            &self
                                .slots
                                .get(&owner)
                                .with_context(|| format!("missing slots {id}"))?
                                .fields,
                        );
                    }
                    ("bind", [Value::String(key), Value::String(rep), Value::Number(n)]) => {
                        let (key, rep) = (skill_key(key)?, skill_key(rep)?);
                        ensure!(
                            key.profession() == actor && key.job == rep.job && key.id == rep.id,
                            "foreign binding {key} -> {rep}"
                        );
                        ensure!(
                            bindings.insert(key, (rep, n.raw.parse::<u32>()?)).is_none(),
                            "duplicate binding {key}"
                        );
                    }
                    ("cue" | "motion" | "attack", _) if ns == Namespace::Legacy => {
                        shared.push(field)
                    }
                    _ => bail!("bad profession field {} at {}", field.key, field.span),
                }
            }
            ensure!(!bindings.is_empty(), "empty profession {actor:?}");
            let nested = ns == Namespace::Extension;
            if nested {
                shared.extend_from_slice(
                    slots.with_context(|| format!("missing slots for {actor:?}"))?,
                );
                writeln!(
                    result.extension,
                    "profession \"{}:{}\" schema 1 {{",
                    actor.job, actor.branch
                )?;
                fields(&mut result.extension, &shared)?;
                p.fields = shared.clone();
            }
            for (key, (rep, forms)) in bindings {
                targets.insert(key, rep);
                let mut skill = self
                    .skills
                    .get(&rep)
                    .with_context(|| format!("{key}: missing skill {rep}"))?
                    .clone();
                skill.header[0] = Value::String(key.to_string());
                for patch in std::mem::take(&mut skill.blocks) {
                    ensure!(
                        patch.kind == "for"
                            && !patch.header.is_empty()
                            && patch.blocks.is_empty()
                            && patch.fields.iter().all(|f| f.key != "source"),
                        "bad specialization of {rep}"
                    );
                    let mut keys = BTreeSet::new();
                    for id in &patch.header {
                        let k = skill_key(id.as_str().context("expected specialization key")?)?;
                        ensure!(
                            keys.insert(k) && k.job == rep.job && k.id == rep.id,
                            "invalid specialization {k}"
                        );
                    }
                    if keys.contains(&key) {
                        skill.fields.extend(patch.fields)
                    }
                }
                if !nested {
                    skill.fields.extend_from_slice(&shared)
                }
                let s = SkillScript::from_block(&skill).with_context(|| format!("skill {key}"))?;
                result.forms.insert(key, (s.source, forms));
                let out = if nested {
                    &mut result.extension
                } else {
                    &mut result.legacy
                };
                writeln!(out, "skill \"{key}\" schema 1 {{")?;
                fields(out, &skill.fields)?;
                out.push_str("}\n");
                if nested {
                    p.blocks.push(skill)
                }
            }
            if nested {
                result.extension.push_str("}\n");
                // Reuse runtime validation including protection of shared slots.
                let skills = SkillScript::profession(&p)?;
                // The actor maps are shared by all children of this profession.
                let first = &skills[0];
                for alias in ["idle", "move", "dash", "rest"] {
                    ensure!(
                        first.motions.contains_key(alias),
                        "missing {alias} motion slot for {actor:?}"
                    );
                }
                ensure!(
                    !first.attacks.is_empty(),
                    "missing attack slots for {actor:?}"
                );
            }
        }
        ensure!(used_slots.len() == self.slots.len(), "unreferenced slots");
        for (rep, skill) in self.skills {
            ensure!(
                targets.get(&rep) == Some(&rep),
                "orphan representative {rep}"
            );
            for id in skill.blocks.iter().flat_map(|b| &b.header) {
                let key = skill_key(id.as_str().context("expected specialization key")?)?;
                ensure!(
                    targets.get(&key) == Some(&rep),
                    "orphan specialization {key}"
                );
            }
        }
        for (key, rep) in targets {
            if key.job == 0 && matches!(key.id, 17 | 31) {
                let expected = if key.id == 31 && key.branch == 3 {
                    3
                } else {
                    1
                };
                ensure!(
                    rep.branch == expected,
                    "wrong common version {key} -> {rep}"
                );
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"namespace extension
slots "2:1" schema 1 {
 motion "idle" "stay.ani"
 motion "move" "move.ani"
 motion "dash" "dash.ani"
 motion "rest" "rest.ani"
 attack "1" "attack.atk"
}
profession "2:1" schema 1 {
 slots "2:1"
 bind "2:1:3" "2:1:3" 1
}
profession "2:2" schema 1 {
 slots "2:1"
 bind "2:2:3" "2:1:3" 0
}
skill "2:1:3" schema 1 {
 source "skill/gunner/a.skl"
 clip "a.ani"
 for "2:2:3" { cue "weapon" "gun" }
}
"#;
    fn compile(text: &str) -> Result<Expanded> {
        let mut bindings = Bindings::default();
        visit(text, |ns, b, _| bindings.add(ns, b))?;
        bindings.expand()
    }
    #[test]
    fn specialization_is_local_and_slots_survive() {
        let result = compile(DATA).unwrap();
        let docs = parse_document(&result.extension).unwrap();
        let skills: Vec<_> = docs
            .blocks
            .iter()
            .flat_map(|p| SkillScript::profession(p).unwrap())
            .collect();
        assert_eq!(skills[0].clips, skills[1].clips);
        assert_eq!(skills[1].motions["idle"], "stay.ani");
        assert_eq!(skills[1].cues["weapon"], "gun");
        assert!(skills[0].cues.is_empty());
        assert_eq!(result.forms[&SkillKey::new(2, 2, 3)].1, 0);
        assert_eq!(
            result.slot_owners[&ProfessionKey::new(2, 2)],
            ProfessionKey::new(2, 1)
        );
    }

    #[test]
    fn ranger_must_bind_complete_slots_even_if_another_branch_uses_them() {
        // The launcher still references the table after the ranger loses it.
        let orphan = DATA.replacen(" slots \"2:1\"\n", "", 1);
        assert!(compile(&orphan).is_err());
        for line in [
            " motion \"idle\" \"stay.ani\"",
            " motion \"move\" \"move.ani\"",
            " motion \"dash\" \"dash.ani\"",
            " motion \"rest\" \"rest.ani\"",
            " attack \"1\" \"attack.atk\"",
        ] {
            assert!(compile(&DATA.replace(line, "")).is_err(), "{line}");
        }
    }

    #[test]
    fn reject_missing_duplicate_or_foreign_bindings() {
        for (old, new) in [
            ("slots \"2:1\"\n", "slots \"2:3\"\n"),
            ("slots \"2:1\"\n", "slots \"1:1\"\n"),
            ("skill \"2:1:3\"", "skill \"2:3:3\""),
            ("bind \"2:2:3\"", "bind \"2:1:3\""),
            ("for \"2:2:3\"", "for \"2:3:3\""),
            ("cue \"weapon\"", "motion \"weapon\""),
            ("\"2:1:3\" 1", "\"2:1:3\" 4294967296"),
            ("2:2:3", "2:2:4294967296"),
            ("\"2:1:3\" 1", "\"2:1:3\" 1\n bind \"2:1:3\" \"2:1:3\" 1"),
            ("schema 1", "schema 4294967297"),
        ] {
            assert!(compile(&DATA.replace(old, new)).is_err(), "{new}");
        }
        assert!(compile(&format!("{DATA}skill \"2:1:3\" schema 1 {{}}\n")).is_err());
    }

    #[test]
    fn berserker_bloodlust_must_keep_its_own_version() {
        let common = DATA
            .replace("2:1:3", "0:1:31")
            .replace("2:2:3", "0:3:31")
            .replace("2:1", "0:1")
            .replace("2:2", "0:3");
        assert!(compile(&common).is_err());
        compile(&common.replace(":31", ":17")).unwrap();
    }

    #[test]
    fn directory_order_and_block_boundaries_are_stable() {
        let paths = files(Path::new("tests/fixtures")).unwrap();
        assert!(paths.len() >= 2 && paths.is_sorted());
        let mut text = String::new();
        visit(DATA, |_, _, raw| {
            text.push_str(raw);
            Ok(())
        })
        .unwrap();
        assert_eq!(text, DATA.split_once('\n').unwrap().1);
    }
}

#[cfg(test)]
mod migration {
    use super::*;
    use crate::{
        AttackScript, CharacterScript, MotionScript, ObjectScript, RoomScript, ScriptSet,
        SoundScript,
    };

    #[test]
    fn dark_knight_uses_branch_zero() {
        assert!(skill_key("9:0:1").is_ok());
        assert!(skill_key("0:0:1").is_err());
    }

    /// Re-run against the preserved import without linking to a local path.
    #[test]
    #[ignore = "requires the archived v1 import in DNF_LEGACY_SCRIPTS_ROOT"]
    fn compare_directory_sources() -> Result<()> {
        let root = PathBuf::from(
            std::env::var_os("DNF_LEGACY_SCRIPTS_ROOT").context("missing legacy root")?,
        );
        let scene = ScriptSet::load_dir(&root.join("scripts"))?;
        let jobs = ScriptSet::load_with_job_assets(&root.join("professions/scripts"))?;
        let mut seen = BTreeSet::new();
        let mut bindings = Bindings::default();
        let mut totals = BTreeMap::new();
        for path in files(Path::new("../../scripts"))? {
            visit(&fs::read_to_string(&path)?, |ns, block, _| {
                let set = if ns == Namespace::Scene {
                    &scene
                } else {
                    &jobs
                };
                let id = block.header[0].as_str().unwrap();
                ensure!(
                    seen.insert((ns == Namespace::Scene, block.kind.clone(), id.to_owned())),
                    "duplicate {} {id}",
                    block.kind
                );
                *totals.entry(block.kind.clone()).or_insert(0) += 1;
                match block.kind.as_str() {
                    "motion" => ensure!(
                        Some(&MotionScript::from_block(&block)?) == set.motion(id),
                        "motion {id}"
                    ),
                    "attack" => ensure!(
                        Some(&AttackScript::from_block(&block)?) == set.attack(id),
                        "attack {id}"
                    ),
                    "room" => ensure!(
                        Some(&RoomScript::from_block(&block)?) == set.room(id),
                        "room {id}"
                    ),
                    "character" => ensure!(
                        Some(&CharacterScript::from_block(&block)?) == set.character(id),
                        "character {id}"
                    ),
                    "object" => assert_eq!(
                        format!("{:?}", ObjectScript::from_block(&block)?),
                        format!("{:?}", set.objects[&id.parse::<u32>()?]),
                        "object {id}"
                    ),
                    "sound" => assert_eq!(
                        format!("{:?}", SoundScript::from_block(&block)?),
                        format!("{:?}", set.sounds[id]),
                        "sound {id}"
                    ),
                    _ => bindings.add(ns, block)?,
                }
                Ok(())
            })
            .with_context(|| path.display().to_string())?;
        }
        let out = bindings.expand()?;
        let mut keys = BTreeSet::new();
        for doc in [&out.legacy, &out.extension] {
            for block in parse_document(doc)?.blocks {
                let skills = if block.kind == "profession" {
                    SkillScript::profession(&block)?
                } else {
                    vec![SkillScript::from_block(&block)?]
                };
                for skill in skills {
                    ensure!(keys.insert(skill.key), "duplicate skill {}", skill.key);
                    assert_eq!(
                        format!("{skill:?}"),
                        format!("{:?}", jobs.skills[&skill.key]),
                        "{}",
                        skill.key
                    );
                }
            }
        }
        eprintln!("matched {totals:?} and {} expanded keys", keys.len());
        assert_eq!(keys.len(), jobs.skills.len());
        for kind in [
            crate::ScriptKind::Motion,
            crate::ScriptKind::Attack,
            crate::ScriptKind::Character,
            crate::ScriptKind::Object,
            crate::ScriptKind::Sound,
            crate::ScriptKind::Room,
        ] {
            assert_eq!(totals[kind.as_str()], scene.count(kind) + jobs.count(kind));
        }
        Ok(())
    }
}
