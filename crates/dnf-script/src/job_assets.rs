use crate::{LoadError, MotionScript, ParseError, Span, parse_document};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

mod embedded;
pub(crate) use embedded::embedded_text;

/// Resolve the relative ANI spelling recorded by the role observer. Original
/// DS/AT directories are significant. Never search by basename across jobs.
pub fn actor_motion_path(job: u32, raw: &str) -> Option<String> {
    let folder = match job {
        0 | 9 | 11 => "swordman",
        1 | 7 => "fighter",
        2 | 5 => "gunner",
        3 | 8 => "mage",
        4 | 14 => "priest",
        6 => "thief",
        12 => "knight",
        13 => "demoniclancer",
        15 => "gunblader",
        16 => "archer",
        _ => return None,
    };
    let path = raw.trim().replace('\\', "/").to_ascii_lowercase();
    let path = path.trim_start_matches('/');
    if path.contains([':', '\0']) || !path.ends_with(".ani") {
        return None;
    }
    let mut parts = match path.split('/').next()? {
        "character" | "common" | "passiveobject" | "monster" => vec![],
        _ => vec!["character", folder],
    };
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    match parts.as_slice() {
        ["character" | "common" | "passiveobject" | "monster", _, ..] => Some(parts.join("/")),
        _ => None,
    }
}

#[derive(Debug)]
struct Entry {
    offset: u64,
    size: usize,
    layers: usize,
    motion: OnceLock<Option<Box<MotionScript>>>,
}

#[derive(Debug)]
enum Source {
    File(Mutex<File>),
    Embedded(embedded::Groups<'static>),
}

#[derive(Debug)]
struct Index {
    path: PathBuf,
    source: Source,
    entries: BTreeMap<String, Entry>,
    layers: usize,
}

/// Each indexed byte range is one schema 1 motion. Both source types
/// memoize individual parses, including failed ones.
#[derive(Clone, Debug, Default)]
pub(crate) struct JobMotions(Option<Arc<Index>>);

impl JobMotions {
    pub fn embedded(original: &BTreeMap<String, MotionScript>) -> Result<Self, LoadError> {
        embedded::index(original).map(|index| Self(Some(Arc::new(index))))
    }

    pub fn open(root: &Path, original: &BTreeMap<String, MotionScript>) -> Result<Self, LoadError> {
        let table = root.join("motions.tsv");
        let path = root.join("motions.dnfscript");
        let io = |p: &Path| {
            let path = p.to_owned();
            move |source| LoadError::Io { path, source }
        };
        let text = fs::read_to_string(&table).map_err(io(&table))?;
        let file = File::open(&path).map_err(io(&path))?;
        let bytes = file.metadata().map_err(io(&path))?.len();
        let mut entries = BTreeMap::new();
        let mut layers = 0usize;
        let mut offset = 0u64;
        for (line, row) in text.lines().enumerate() {
            let invalid = || LoadError::Syntax {
                path: table.clone(),
                source: ParseError::new(
                    Span {
                        line: line + 1,
                        column: 1,
                    },
                    "增量动作索引无效、重复或越界",
                ),
            };
            let mut columns = row.split('\t');
            let id = columns.next().ok_or_else(invalid)?;
            let size = columns
                .next()
                .and_then(|v| v.parse::<usize>().ok())
                .ok_or_else(invalid)?;
            let count = columns
                .next()
                .and_then(|v| v.parse().ok())
                .ok_or_else(invalid)?;
            if !id.ends_with(".ani")
                || id.contains('\\')
                || id.starts_with('/')
                || id != id.to_ascii_lowercase()
                || columns.next().is_some()
                || !(1..=16 * 1024 * 1024).contains(&size)
                || original.contains_key(id)
            {
                return Err(invalid());
            }
            let entry = Entry {
                offset,
                size,
                layers: count,
                motion: OnceLock::new(),
            };
            if entries.insert(id.to_owned(), entry).is_some() {
                return Err(invalid());
            }
            layers = layers.checked_add(count).ok_or_else(invalid)?;
            offset = offset.checked_add(size as u64).ok_or_else(invalid)?;
        }
        if offset != bytes {
            return Err(io(&path)(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "增量动作文件长度与索引不符",
            )));
        }
        Ok(Self(Some(Arc::new(Index {
            path,
            source: Source::File(Mutex::new(file)),
            entries,
            layers,
        }))))
    }
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .flat_map(|index| index.entries.keys().map(String::as_str))
    }
    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |index| index.entries.len())
    }
    pub fn layers(&self) -> usize {
        self.0.as_ref().map_or(0, |index| index.layers)
    }
    pub fn get(&self, id: &str) -> Option<&MotionScript> {
        let index = self.0.as_ref()?;
        let entry = index.entries.get(id)?;
        entry
            .motion
            .get_or_init(|| match index.read(id, entry) {
                Ok(m) => Some(Box::new(m)),
                Err(error) => {
                    eprintln!("{} ({id}): {error}", index.path.display());
                    None
                }
            })
            .as_deref()
    }
}

impl Index {
    fn read(&self, id: &str, entry: &Entry) -> Result<MotionScript, Box<dyn std::error::Error>> {
        let buf = match &self.source {
            Source::File(file) => {
                let mut buf = vec![0; entry.size];
                let mut file = file.lock().unwrap_or_else(|err| err.into_inner());
                file.seek(SeekFrom::Start(entry.offset))?;
                file.read_exact(&mut buf)?;
                buf
            }
            Source::Embedded(groups) => groups.read(entry)?,
        };
        let doc = parse_document(std::str::from_utf8(&buf)?)?;
        let [block] = doc.blocks.as_slice() else {
            return Err("expected exactly one motion".into());
        };
        let motion = MotionScript::from_block(block)?;
        if block.kind != "motion"
            || motion.schema != 1
            || motion.id != id
            || motion.frames.is_empty()
            || motion.layers.len() != entry.layers
        {
            return Err("motion does not match index".into());
        }
        Ok(motion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScriptSet;

    #[test]
    fn relative_actor_names_keep_their_own_directory() {
        for (job, raw, expected) in [
            (
                2,
                r"Animation\SetRobot.ani",
                "character/gunner/animation/setrobot.ani",
            ),
            (
                5,
                "../Gunner/ATAnimation/Stay.ani",
                "character/gunner/atanimation/stay.ani",
            ),
            (
                9,
                "DSAnimation/Stay.ani",
                "character/swordman/dsanimation/stay.ani",
            ),
            (
                11,
                "ATAnimation/InnerBladeStay.ani",
                "character/swordman/atanimation/innerbladestay.ani",
            ),
            (
                13,
                "/Character/DemonicLancer/Fx.ani",
                "character/demoniclancer/fx.ani",
            ),
            (
                15,
                "PassiveObject/Character/GunBlader/X.ani",
                "passiveobject/character/gunblader/x.ani",
            ),
        ] {
            assert_eq!(actor_motion_path(job, raw).as_deref(), Some(expected));
        }
        assert!(actor_motion_path(10, "Animation/Stay.ani").is_none());
        assert!(actor_motion_path(16, "../../../x.ani").is_none());
        assert!(actor_motion_path(3, r"C:\x.ani").is_none());
        assert!(actor_motion_path(3, "Animation/Stay.atk").is_none());
    }

    #[test]
    fn profession_bindings_cannot_cross_branches_or_override_slots() {
        let src = r#"profession "5:5" schema 1 {
            motion "1" "a.ani"
            motion "actor:21" "a.ani"
            attack "1" "a.atk"
            skill "5:5:4" schema 1 { source "x.skl" }
            skill "5:5:6" schema 1 { source "y.skl" }
        }"#;
        let decode = |text: &str| crate::SkillScript::profession(&parse_document(text)?.blocks[0]);
        let skills = decode(src).unwrap();
        assert_eq!(skills[0].motions["1"], skills[1].motions["actor:21"]);
        assert_eq!(skills[0].attacks["1"], "a.atk");
        assert!(Arc::ptr_eq(&skills[0].motions, &skills[1].motions));
        assert!(decode(&src.replace("5:5:4", "5:4:4")).is_err());
        assert!(decode(&src.replace("actor:21", "1")).is_err());
        assert!(
            decode(&src.replace(
                "source \"x.skl\"",
                "source \"x.skl\"\n motion \"9\" \"b.ani\""
            ))
            .is_err()
        );
    }

    #[test]
    fn embedded_directory_is_lazy_and_clones_share_individual_parses() {
        let motions = JobMotions::embedded(&BTreeMap::new()).unwrap();
        let index = motions.0.as_ref().unwrap();
        let decoded = || {
            index
                .entries
                .values()
                .filter(|e| e.motion.get().is_some())
                .count()
        };
        assert_eq!(motions.ids().count(), motions.len());
        assert!(motions.layers() > 0);
        assert!(motions.get("missing.ani").is_none());
        assert_eq!(decoded(), 0);
        let clone = motions.clone();
        // One clip from the original six professions, one from the extension.
        for (n, id) in [
            "character/swordman/animation/guard.ani",
            "character/fighter/animation/charge.ani",
        ]
        .into_iter()
        .enumerate()
        {
            let first = motions.get(id).unwrap();
            assert_eq!(first.id, id);
            assert!(std::ptr::eq(first, clone.get(id).unwrap()));
            assert_eq!(decoded(), n + 1);
            let entry = &index.entries[id];
            assert!(index.read("other.ani", entry).is_err());
            let incorrect = Entry {
                offset: entry.offset,
                size: entry.size,
                layers: entry.layers + 1,
                motion: OnceLock::new(),
            };
            assert!(index.read(id, &incorrect).is_err());
        }
    }

    #[test]
    #[ignore = "explicit offline audit of all locally prepared job motions"]
    fn audit_job_scripts() {
        let root = PathBuf::from(std::env::var_os("DNF_JOB_AUDIT_ROOT").unwrap());
        let set = ScriptSet::load_dir(&root.join("scripts")).unwrap();
        let motions = JobMotions::open(&root, &set.motions).unwrap();
        let index = motions.0.as_ref().unwrap();
        let mut failures = vec![];
        let mut layers = 0;
        let mut frames = 0;
        for (path, entry) in &index.entries {
            match index.read(path, entry) {
                Ok(m) => {
                    layers += m.layers.len();
                    frames += m.frames.len();
                }
                Err(error) => failures.push(format!("{path}: {error}")),
            }
        }
        eprintln!(
            "{} skills, {} characters, {} motions, {frames} frames, {layers} layers",
            set.skills.len(),
            set.characters.len(),
            index.entries.len()
        );
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(layers, index.layers);
    }
}
