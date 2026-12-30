//! Local bindings between a qualified skill, character slots, object tracks
//! and sound cues. The scripts contain no combat instructions or trial results.
use crate::{Block, Field, ParseError, Value, model::header_identity};
use dnf_core::SkillKey;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct SkillScript {
    pub key: SkillKey,
    pub source: String,
    pub motions: Arc<BTreeMap<String, String>>,
    pub attacks: Arc<BTreeMap<String, String>>,
    pub clips: Vec<String>,
    pub objects: Vec<u32>,
    pub voices: Vec<String>,
    pub effects: Vec<String>,
    pub cues: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct ObjectScript {
    pub id: u32,
    pub source: String,
    pub motions: Vec<String>,
    pub attacks: Vec<String>,
    pub sounds: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct SoundScript {
    pub id: String,
    pub file: Option<String>,
    /// A source animation requests a tag absent from the sound database.
    pub unresolved: Option<String>,
    pub choices: Vec<(Option<String>, u32)>,
    pub voice: bool,
    /// Preserve VOICE identity while sharing the character effects gain.
    pub mix_with_effects: bool,
    pub program: Option<String>,
    pub total: Option<u32>,
    pub members: Vec<String>,
    pub sequential: bool,
    pub duplicate_limit: Option<u32>,
    pub ignore_3d: bool,
}

fn identity(b: &Block, kind: &str) -> Result<String, ParseError> {
    let (s, version) = header_identity(b)?;
    if b.kind != kind || version != 1 || b.header.len() != 3 || s.is_empty() || !b.blocks.is_empty()
    {
        return Err(ParseError::new(
            b.span,
            format!("{kind} 仅支持 schema 1 和非嵌套字段"),
        ));
    }
    Ok(s)
}

fn invalid(f: &Field) -> ParseError {
    ParseError::new(f.span, format!("字段 {} 未知、格式错误或重复", f.key))
}

fn string(f: &Field) -> Result<String, ParseError> {
    match f.values.as_slice() {
        [Value::String(s)] if !s.is_empty() => Ok(s.clone()),
        _ => Err(invalid(f)),
    }
}

fn number(v: &Value) -> Option<u32> {
    v.as_i64().filter(|_| v.unit().is_none())?.try_into().ok()
}

fn bind(map: &mut BTreeMap<String, String>, f: &Field) -> Result<(), ParseError> {
    if let [Value::String(k), Value::String(v)] = f.values.as_slice()
        && !k.is_empty()
        && !v.is_empty()
        && map.insert(k.clone(), v.clone()).is_none()
    {
        return Ok(());
    }
    Err(invalid(f))
}

impl SkillScript {
    /// CHR slots belong to an actor, not to an individual skill. Share the
    /// maps rather than duplicating hundreds of strings for each SKL.
    pub(crate) fn profession(b: &Block) -> Result<Vec<Self>, ParseError> {
        let (id, version) = header_identity(b)?;
        if version != 1 || b.header.len() != 3 || b.blocks.is_empty() {
            return Err(ParseError::new(
                b.span,
                "profession 需要 schema 1 和技能子块",
            ));
        }
        let mut motions = BTreeMap::new();
        let mut attacks = BTreeMap::new();
        for f in &b.fields {
            match f.key.as_str() {
                "motion" => bind(&mut motions, f)?,
                "attack" => bind(&mut attacks, f)?,
                _ => return Err(invalid(f)),
            }
        }
        let (motions, attacks) = (Arc::new(motions), Arc::new(attacks));
        b.blocks
            .iter()
            .map(|child| {
                let mut s = Self::from_block(child)?;
                if id != format!("{}:{}", s.key.job, s.key.branch)
                    || !s.motions.is_empty()
                    || !s.attacks.is_empty()
                {
                    return Err(ParseError::new(child.span, "技能职业不匹配或覆盖了共享槽"));
                }
                s.motions = Arc::clone(&motions);
                s.attacks = Arc::clone(&attacks);
                Ok(s)
            })
            .collect()
    }

    pub fn from_block(b: &Block) -> Result<Self, ParseError> {
        let key = identity(b, "skill")?
            .parse()
            .map_err(|_| ParseError::new(b.span, "技能键需要 job:branch:id"))?;
        let mut s = Self {
            key,
            source: String::new(),
            motions: Arc::default(),
            attacks: Arc::default(),
            clips: vec![],
            objects: vec![],
            voices: vec![],
            effects: vec![],
            cues: BTreeMap::new(),
        };
        for f in &b.fields {
            match f.key.as_str() {
                "source" if s.source.is_empty() => s.source = string(f)?,
                "motion" => bind(Arc::make_mut(&mut s.motions), f)?,
                "attack" => bind(Arc::make_mut(&mut s.attacks), f)?,
                "cue" => bind(&mut s.cues, f)?,
                "clip" => s.clips.push(string(f)?),
                "object" if f.values.len() == 1 => s
                    .objects
                    .push(number(&f.values[0]).ok_or_else(|| invalid(f))?),
                "voice" => s.voices.push(string(f)?),
                "effect" => s.effects.push(string(f)?),
                _ => return Err(invalid(f)),
            }
        }
        if s.source.is_empty() {
            return Err(ParseError::new(b.span, "技能缺少来源"));
        }
        Ok(s)
    }
}

impl ObjectScript {
    pub fn from_block(b: &Block) -> Result<Self, ParseError> {
        let id = identity(b, "object")?
            .parse()
            .map_err(|_| ParseError::new(b.span, "对象需要数字 ID"))?;
        let mut s = Self {
            id,
            source: String::new(),
            motions: vec![],
            attacks: vec![],
            sounds: vec![],
        };
        for f in &b.fields {
            match f.key.as_str() {
                "source" if s.source.is_empty() => s.source = string(f)?,
                "motion" => s.motions.push(string(f)?),
                "attack" => s.attacks.push(string(f)?),
                "sound" => s.sounds.push(string(f)?),
                _ => return Err(invalid(f)),
            }
        }
        if s.source.is_empty() {
            return Err(ParseError::new(b.span, "对象缺少来源"));
        }
        Ok(s)
    }
}

impl SoundScript {
    pub fn from_block(b: &Block) -> Result<Self, ParseError> {
        let mut s = Self {
            id: identity(b, "sound")?,
            ..Default::default()
        };
        for f in &b.fields {
            match f.key.as_str() {
                "unresolved" if b.fields.len() == 1 => s.unresolved = Some(string(f)?),
                "file" | "voice" if s.file.is_none() => {
                    s.voice = f.key == "voice";
                    s.file = Some(string(f)?);
                }
                "program" if s.program.is_none() => s.program = Some(string(f)?),
                "sequential" if !s.sequential && f.values.is_empty() => s.sequential = true,
                "ignore-3d" if !s.ignore_3d && f.values.is_empty() => s.ignore_3d = true,
                "mix-with-effects" if !s.mix_with_effects && f.values.is_empty() => {
                    s.mix_with_effects = true;
                }
                "duplicate-limit" if s.duplicate_limit.is_none() && f.values.len() == 1 => {
                    s.duplicate_limit = Some(
                        number(&f.values[0])
                            .filter(|v| *v > 0)
                            .ok_or_else(|| invalid(f))?,
                    );
                }
                "total" if s.total.is_none() && f.values.len() == 1 => {
                    s.total = Some(
                        number(&f.values[0])
                            .filter(|v| *v > 0)
                            .ok_or_else(|| invalid(f))?,
                    )
                }
                "member" => s.members.push(string(f)?),
                "choice" => {
                    let [k, v] = f.values.as_slice() else {
                        return Err(invalid(f));
                    };
                    let cue = match k {
                        Value::String(name) => Some(name.clone()),
                        Value::Word(w) if w == "null" => None,
                        _ => return Err(invalid(f)),
                    };
                    s.choices.push((cue, number(v).ok_or_else(|| invalid(f))?))
                }
                _ => return Err(invalid(f)),
            }
        }
        if [
            s.file.is_some(),
            s.unresolved.is_some(),
            !s.choices.is_empty(),
            !s.members.is_empty(),
        ]
        .into_iter()
        .filter(|f| *f)
        .count()
            != 1
        {
            return Err(ParseError::new(b.span, "音效需要且仅支持一种来源"));
        }
        if s.sequential && (s.choices.is_empty() || s.program.is_some()) {
            return Err(ParseError::new(b.span, "顺序播放需要独立的候选组"));
        }
        if (s.ignore_3d || s.duplicate_limit.is_some()) && s.file.is_none() {
            return Err(ParseError::new(b.span, "空间声和重叠限制只支持音频文件"));
        }
        if s.mix_with_effects && !s.voice {
            return Err(ParseError::new(b.span, "混用音效增益只支持语音文件"));
        }
        Ok(s)
    }
}
