use crate::{ObjectScript, SkillScript, SoundScript};
use dnf_core::SkillKey;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::job_assets::{JobMotions, embedded_text};
use crate::model::{AttackScript, CharacterScript, MotionScript, RoomScript, ScriptKind};
use crate::parser::{ParseError, parse_document};

#[derive(Debug)]
pub enum LoadError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Syntax {
        path: PathBuf,
        source: ParseError,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Syntax { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Clone, Debug, Default)]
pub struct ScriptSet {
    /// Eager scripts only (scene and explicit text loads). Profession packs
    /// keep their frames in the index. Use motion_ids() and motion() for both.
    pub motions: BTreeMap<String, MotionScript>,
    pub attacks: BTreeMap<String, AttackScript>,
    pub characters: BTreeMap<String, CharacterScript>,
    pub skills: BTreeMap<SkillKey, SkillScript>,
    pub objects: BTreeMap<u32, ObjectScript>,
    pub sounds: BTreeMap<String, SoundScript>,
    pub rooms: BTreeMap<String, RoomScript>,
    job_motions: JobMotions,
}

fn key(id: &str) -> String {
    id.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

impl ScriptSet {
    /// Compatibility scene, with its own identifiers and no profession index.
    pub fn embedded_scene() -> Result<Self, LoadError> {
        let mut set = Self::default();
        set.add_text(Path::new("embedded/scene.dnfscript"), &embedded_text(0)?)?;
        Ok(set)
    }

    /// Load all bindings and the motion directory. No motion frames are
    /// decompressed until requested through motion().
    pub fn embedded_professions() -> Result<Self, LoadError> {
        let mut set = Self::default();
        set.add_text(
            Path::new("embedded/professions.dnfscript"),
            &embedded_text(1)?,
        )?;
        set.add_text(
            Path::new("embedded/extensions.dnfscript"),
            &embedded_text(2)?,
        )?;
        set.job_motions = JobMotions::embedded(&set.motions)?;
        Ok(set)
    }

    pub fn load_dir(root: &Path) -> Result<Self, LoadError> {
        let mut set = Self::default();
        set.add_dir(root)?;
        Ok(set)
    }

    /// Load the original profession scripts and an optional local extension.
    /// Keep load_dir isolated so historical snapshot checks still cover exactly
    /// their original files.
    pub fn load_with_job_assets(root: &Path) -> Result<Self, LoadError> {
        let mut set = Self::load_dir(root)?;
        if root.ends_with("professions/scripts") {
            let extra = root.parent().unwrap().parent().unwrap().join("job-assets");
            if extra.try_exists().map_err(|source| LoadError::Io {
                path: extra.clone(),
                source,
            })? {
                set.add_dir(&extra.join("scripts"))?;
                set.job_motions = JobMotions::open(&extra, &set.motions)?;
            }
        }
        Ok(set)
    }

    fn add_dir(&mut self, root: &Path) -> Result<(), LoadError> {
        let mut files = Vec::new();
        collect(root, &mut files)?;
        files.sort();
        for path in files {
            if path.extension().and_then(|v| v.to_str()) != Some("dnfscript") {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|source| LoadError::Io {
                path: path.clone(),
                source,
            })?;
            self.add_text(&path, &text)?;
        }
        Ok(())
    }

    fn add_text(&mut self, path: &Path, text: &str) -> Result<(), LoadError> {
        let doc = parse_document(text).map_err(|source| LoadError::Syntax {
            path: path.to_owned(),
            source,
        })?;
        for block in doc.blocks {
            let err = |source| LoadError::Syntax {
                path: path.to_owned(),
                source,
            };
            macro_rules! insert {
                ($table:ident,$ty:ty,$id:expr) => {{
                    let script = <$ty>::from_block(&block).map_err(err)?;
                    let id = ($id)(&script);
                    if self.$table.insert(id.clone(), script).is_some() {
                        return Err(err(ParseError::new(
                            block.span,
                            format!("{} 脚本 {id} 重复", block.kind),
                        )));
                    }
                }};
            }
            match block.kind.as_str() {
                "motion" => insert!(motions, MotionScript, |s: &MotionScript| key(&s.id)),
                "attack" => insert!(attacks, AttackScript, |s: &AttackScript| key(&s.id)),
                "character" => insert!(characters, CharacterScript, |s: &CharacterScript| key(
                    &s.id
                )),
                "room" => insert!(rooms, RoomScript, |s: &RoomScript| key(&s.id)),
                "skill" => insert!(skills, SkillScript, |s: &SkillScript| s.key),
                "profession" => {
                    for skill in SkillScript::profession(&block).map_err(err)? {
                        let id = skill.key;
                        if self.skills.insert(id, skill).is_some() {
                            return Err(err(ParseError::new(
                                block.span,
                                format!("skill 脚本 {id} 重复"),
                            )));
                        }
                    }
                }
                "object" => insert!(objects, ObjectScript, |s: &ObjectScript| s.id),
                "sound" => insert!(sounds, SoundScript, |s: &SoundScript| s.id.clone()),
                "layer" => {}
                other => {
                    return Err(err(ParseError::new(
                        block.span,
                        format!("未知脚本块 {other}"),
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn motion(&self, id: &str) -> Option<&MotionScript> {
        let id = key(id);
        self.motions.get(&id).or_else(|| self.job_motions.get(&id))
    }

    /// Includes the additional indexed motions without decoding their frames.
    pub fn motion_ids(&self) -> impl Iterator<Item = &str> {
        self.motions
            .keys()
            .map(String::as_str)
            .chain(self.job_motions.ids())
    }

    pub fn attack(&self, id: &str) -> Option<&AttackScript> {
        self.attacks.get(&key(id))
    }

    pub fn character(&self, id: &str) -> Option<&CharacterScript> {
        self.characters.get(&key(id))
    }

    pub fn room(&self, id: &str) -> Option<&RoomScript> {
        self.rooms.get(&key(id))
    }

    pub fn count(&self, kind: ScriptKind) -> usize {
        match kind {
            ScriptKind::Motion => self.motions.len() + self.job_motions.len(),
            ScriptKind::Attack => self.attacks.len(),
            ScriptKind::Character => self.characters.len(),
            ScriptKind::Room => self.rooms.len(),
            ScriptKind::Skill => self.skills.len(),
            ScriptKind::Sound => self.sounds.len(),
            ScriptKind::Object => self.objects.len(),
            ScriptKind::Layer => {
                self.motions.values().map(|m| m.layers.len()).sum::<usize>()
                    + self.job_motions.layers()
            }
        }
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), LoadError> {
    let read = fs::read_dir(dir).map_err(|source| LoadError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for entry in read {
        let entry = entry.map_err(|source| LoadError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}
