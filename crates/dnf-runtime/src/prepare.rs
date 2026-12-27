use dnf_core::SkillKey;
use dnf_script::{BlendMode, LoadError, MotionScript, ScriptSet, Value, model::EventScript};
use dnf_sim::{
    Clip, ClipFrame,
    media::{AttackTable, Cue, Library, Marker, Motion, Sound},
    rule::ObjectDrawRule,
};
use std::{collections::BTreeSet, path::Path, sync::Arc};

fn flash_marker(frame: i32, event: &EventScript) -> Option<Marker> {
    let field = |name| {
        event
            .fields
            .iter()
            .find(|f| f.tag == name)
            .map(|f| f.args.as_slice())
    };
    if field("option type").is_some() {
        return None;
    }
    let first = |name| field(name)?.first();
    let duration = |name| {
        let value = first(name)?.as_i64()?;
        i32::try_from(value)
            .ok()
            .filter(|&ms| ms >= 0)
            .map(f64::from)
    };
    let byte = |value: &Value| u8::try_from(value.as_i64()?).ok().map(f64::from);
    let times = [
        duration("in time")?,
        duration("stay time")?,
        duration("out time")?,
    ];
    if times == [0.; 3] {
        return None;
    }
    let [r, g, b] = field("rgb")? else {
        return None;
    };
    let top = match first("layer")?.as_str()? {
        "[bottom]" => 0.,
        "[top]" => 1.,
        _ => return None,
    };
    let blend = BlendMode::from_graphic_effect(first("effect")?.as_str()?)?;
    let owner_speed = first("apply master speed")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        != 0;
    Some(Marker {
        frame,
        tag: event.tag.clone(),
        values: vec![
            times[0],
            times[1],
            times[2],
            byte(first("max alpha")?)?,
            byte(r)?,
            byte(g)?,
            byte(b)?,
            top,
            f64::from(blend as u8),
            f64::from(u8::from(owner_speed)),
        ],
    })
}

/// The renderer and every session share one read-only set of converted data.
pub struct Media {
    pub scripts: Arc<ScriptSet>,
}

impl Media {
    /// Shared path for interactive practice, capture and full-catalog replay.
    pub fn embedded() -> Result<Self, LoadError> {
        Ok(Self::new(Arc::new(ScriptSet::embedded_professions()?)))
    }

    /// Explicit legacy directory for comparisons against an old conversion.
    pub fn load(dir: &Path) -> Result<Self, LoadError> {
        Ok(Self::new(Arc::new(ScriptSet::load_with_job_assets(dir)?)))
    }
    pub fn new(scripts: Arc<ScriptSet>) -> Self {
        Self { scripts }
    }
    pub fn resolve(&self, key: SkillKey, name: &str) -> Option<&MotionScript> {
        let skill = self.scripts.skills.get(&key)?;
        if let Some(path) = skill.motions.get(name) {
            return self.scripts.motion(path);
        }
        if name.ends_with(".ani") {
            return self.scripts.motion(name);
        }
        let suffix = format!("/{name}.ani");
        let path = skill.clips.iter().find(|p| p.ends_with(&suffix))?;
        self.scripts.motion(path)
    }

    fn visible<'a>(&'a self, m: &'a MotionScript, stack: &mut BTreeSet<&'a str>) -> bool {
        if stack.len() >= 9 || !stack.insert(&m.id) {
            return false;
        }
        let found = m.frames.iter().any(|frame| {
            frame.alpha > 0. && frame.images.iter().any(|image| !image.path.is_empty())
        }) || m.layers.iter().any(|layer| {
            usize::try_from(layer.start_frame).is_ok_and(|i| i < m.frames.len())
                && self
                    .scripts
                    .motion(&layer.clip)
                    .is_some_and(|child| self.visible(child, stack))
        });
        stack.remove(m.id.as_str());
        found
    }
    fn child_cues(
        &self,
        m: &MotionScript,
        clock: &Clip,
        rate: f64,
        offset: f64,
        depth: usize,
        cues: &mut Vec<Cue>,
    ) {
        if depth > 8 {
            return;
        }
        for layer in &m.layers {
            if layer.kind.contains("create-draw-only") {
                continue;
            }
            let Some(parent) = usize::try_from(layer.start_frame)
                .ok()
                .and_then(|i| clock.frames.get(i))
            else {
                continue;
            };
            let Some(child) = self.scripts.motion(&layer.clip) else {
                continue;
            };
            if child.layers.is_empty()
                && !child.frames.iter().any(|f| {
                    f.events
                        .iter()
                        .any(|e| matches!(e.tag.as_str(), "play sound" | "play sound option"))
                })
            {
                continue;
            }
            let Some(child_clock) = convert_clip(child, rate) else {
                continue;
            };
            let start = offset + parent.start_ms;
            collect_cues(child, &child_clock, start, cues);
            self.child_cues(child, &child_clock, rate, start, depth + 1, cues);
        }
    }
}

pub fn convert_clip(m: &MotionScript, rate: f64) -> Option<Clip> {
    clip_with_lifetime(m, rate, None)
}

fn clip_with_lifetime(m: &MotionScript, rate: f64, life_ms: Option<f64>) -> Option<Clip> {
    if !rate.is_finite() || rate <= 0. {
        return None;
    }
    let mut end = 0.;
    let mut looped = false;
    let frames = m
        .frames
        .iter()
        .map(|f| {
            let start_ms = end;
            end += f64::from(f.duration_ms);
            looped |= f.events.iter().any(|e| e.tag == "loop");
            ClipFrame {
                frame: f.index as i32,
                start_ms,
                end_ms: end,
                attack_boxes: f
                    .attack_boxes
                    .iter()
                    .map(|b| [b.x, b.y, b.z, b.width, b.depth, b.height])
                    .collect(),
                has_screen_events: f.events.iter().any(|e| !e.fields.is_empty()),
            }
        })
        .collect();
    let mut clip = Clip::new(&m.id, frames, looped)?;
    if end == 0. {
        // The single-frame hitbox and a zero-delay costume change both
        // expire at the measured world time. In Death Crisis the actor
        // advances from -1 to the last frame before the first draw. Keep
        // earlier delays at zero. Do not extend multi-frame attack/event
        // tracks or layers without their own timing evidence.
        if clip.frames.len() > 1 && !instant_costume_pose(m) {
            return None;
        }
        let life = life_ms.filter(|v| v.is_finite() && *v > 0.)?;
        clip.frames.last_mut()?.end_ms = life;
        clip.duration_ms = life;
        return Some(clip);
    }
    if end <= 0. {
        return None;
    }
    if rate == 1. {
        Some(clip)
    } else {
        clip.at_rate_until(rate, life_ms)
    }
}

fn instant_costume_pose(m: &MotionScript) -> bool {
    let Some([image]) = m.frames.first().map(|f| f.images.as_slice()) else {
        return false;
    };
    image.path.contains("%04d")
        && m.layers.is_empty()
        && m.frames.iter().enumerate().all(|(index, frame)| {
            frame.index as usize == index
                && frame.duration_ms == 0.
                && frame.alpha > 0.
                && matches!(frame.images.as_slice(), [part] if part.path == image.path)
                && frame.events.is_empty()
                && frame.attack_boxes.is_empty()
                && frame.damage_boxes.is_empty()
        })
}

fn collect_cues(m: &MotionScript, clock: &Clip, offset: f64, cues: &mut Vec<Cue>) {
    for (f, frame) in m.frames.iter().zip(&clock.frames) {
        for e in &f.events {
            if matches!(e.tag.as_str(), "play sound" | "play sound option")
                && let Some(key) = e.args.first().and_then(Value::as_str)
            {
                cues.push(Cue {
                    time: offset + frame.start_ms,
                    key: key.into(),
                });
            }
        }
    }
}

fn automatic_draw(layer: &dnf_script::LayerScript, frame: i32) -> bool {
    layer.start_frame == frame && layer.kind.contains("create-draw-only")
}

impl Library for Media {
    fn has_image(&self, key: SkillKey, name: &str) -> bool {
        self.resolve(key, name)
            .is_some_and(|m| self.visible(m, &mut BTreeSet::new()))
    }
    fn damage_boxes(&self, path: &str, frame: i32) -> Vec<[f64; 6]> {
        self.scripts
            .motion(path)
            .and_then(|m| m.frames.get(frame as usize))
            .map(|f| {
                f.damage_boxes
                    .iter()
                    .map(|b| [b.x, b.y, b.z, b.width, b.depth, b.height].map(f64::from))
                    .collect()
            })
            .unwrap_or_default()
    }
    fn motion(&self, key: SkillKey, name: &str, rate: f64) -> Option<Motion> {
        self.timed_motion(key, name, rate, None)
    }
    fn timed_motion(
        &self,
        key: SkillKey,
        name: &str,
        rate: f64,
        life_ms: Option<f64>,
    ) -> Option<Motion> {
        let m = self.resolve(key, name)?;
        let clock = clip_with_lifetime(m, rate, life_ms)?;
        let mut cues = Vec::new();
        collect_cues(m, &clock, 0., &mut cues);
        self.child_cues(m, &clock, rate, 0., 0, &mut cues);
        cues.sort_by(|a, b| a.time.total_cmp(&b.time));
        let markers = m
            .frames
            .iter()
            .flat_map(|f| {
                f.events
                    .iter()
                    .filter(|e| !matches!(e.tag.as_str(), "play sound" | "play sound option"))
                    .filter_map(|e| {
                        if e.tag == "flash" {
                            return flash_marker(f.index as i32, e);
                        }
                        Some(Marker {
                            frame: f.index as i32,
                            tag: if e.tag == "offset" {
                                e.args
                                    .first()
                                    .and_then(Value::as_str)
                                    .unwrap_or("offset")
                                    .to_owned()
                            } else {
                                e.tag.clone()
                            },
                            values: e
                                .args
                                .iter()
                                .filter_map(Value::as_f64)
                                .chain(
                                    e.fields
                                        .iter()
                                        .flat_map(|f| f.args.iter().filter_map(Value::as_f64)),
                                )
                                .collect(),
                        })
                    })
            })
            .collect();
        Some(Motion {
            clock,
            cues,
            markers,
        })
    }
    fn draws(&self, path: &str, frame: i32) -> Vec<dnf_sim::rule::Effect> {
        let Some(m) = self.scripts.motion(path) else {
            return Vec::new();
        };
        m.layers
            .iter()
            .filter(|layer| automatic_draw(layer, frame))
            .map(|layer| {
                let arg = |i: usize| layer.args.get(i).and_then(Value::as_f64).unwrap_or(0.);
                let mut effect = dnf_sim::rule::Effect::new(&layer.clip).at(arg(0), arg(1), arg(2));
                effect.depth = if layer.kind.contains("bottom") {
                    -3
                } else if arg(1) < 0. {
                    -1
                } else {
                    1
                };
                // Invisible Sword Cut places this draw on the floor. Its ANI
                // uses a ground sentinel where a normal layer supplies height.
                if layer.clip == "character/swordman/effect/animation/invisibleswordcut/startfloor_00.ani"
                    && effect.offset[2] == -10000.
                {
                    effect.offset[2] = 0.;
                    effect.depth = -3;
                }
                effect.follow = layer.kind.contains("follow-parent");
                effect.bound = layer.kind.contains("auto-remove-state");
                // Fatal Blood changes motion within action 143. Its eye flash
                // completes across both the miss and hit continuations.
                if layer.clip == "character/swordman/effect/animation/fatalblood/vp/body/fatalbloodvpbodyeyelight_00.ani" {
                    effect.bound = false;
                }
                if layer.kind.contains("no-apply-speed") {
                    effect.rate = Some(1.);
                }
                // The converted ANI omits this motion's SKILL AUTO SCALE
                // property. The VP1 floor draw uses the observed 130% size.
                if layer.clip == "character/swordman/effect/animation/bloodboom/vp/vpbloodboomendbottom_00.ani" {
                    effect.scale = 1.3;
                }
                effect
            })
            .collect()
    }
    fn object_draw_index(&self, key: SkillKey, rule: ObjectDrawRule<'_>) -> Option<usize> {
        let skill = self.scripts.skills.get(&key)?;
        let object = self.scripts.objects.get(&rule.object)?;
        let original = |path: &str| {
            let motion = self.resolve(key, path)?;
            (dnf_script::actor_motion_path(key.job, path).as_deref() == Some(path)
                && motion.id == path
                && motion.source.as_deref() == Some(path))
            .then_some(motion)
        };
        let parent = original(rule.parent)?;
        original(rule.child)?;
        let frame = usize::try_from(rule.frame).ok()?;
        if skill.key != key
            || !skill.objects.contains(&rule.object)
            || object.id != rule.object
            || !object.motions.iter().any(|path| path == rule.parent)
            || parent.frames.get(frame)?.index as usize != frame
        {
            return None;
        }
        // The ALS slot is the original rule index, before filtering type 0
        // children. Require the exported order and exact unflagged rule too.
        let layer = parent.layers.get(rule.slot)?;
        let order = i32::try_from(rule.slot).ok()?;
        if layer.order != order
            || parent.layers.iter().filter(|l| l.order == order).count() != 1
            || layer.name != format!("layer{order}")
            || layer.kind != "create-draw-only-object"
            || layer.follow != "actor"
            || layer.layer_id.is_some()
            || layer.start_frame != rule.frame
            || layer.clip != rule.child
            || layer.args.len() != rule.args.len()
            || !layer.args.iter().zip(rule.args).all(|(arg, expected)| {
                expected.is_finite() && arg.unit().is_none() && arg.as_f64() == Some(expected)
            })
        {
            return None;
        }
        Some(
            parent.layers[..rule.slot]
                .iter()
                .filter(|l| automatic_draw(l, rule.frame))
                .count(),
        )
    }
    fn table(&self, key: SkillKey, name: &str) -> Option<AttackTable> {
        let s = self.scripts.skills.get(&key)?;
        let path = s.attacks.get(name).map_or(name, String::as_str);
        let script = self.scripts.attack(path)?;
        let get = |tag: &str| {
            script
                .properties
                .iter()
                .take_while(|e| e.tag != "pvp")
                .find(|e| e.tag == tag)
                .map(|e| e.args.as_slice())
        };
        let num = |k: &str| get(k)?.first()?.as_f64();
        let text = |k: &str| get(k)?.first()?.as_str();
        let hit = get("no blood")
            .or_else(|| get("blood"))
            .or_else(|| get("hit info")?.get(2..))
            .unwrap_or_default();
        Some(AttackTable {
            path: script.id.clone(),
            sound: text("hit wav")
                .or_else(|| text("hit info"))
                .filter(|s| !s.is_empty() && !s.starts_with('['))
                .map(str::to_owned),
            pause: hit.first().and_then(Value::as_f64).filter(|v| *v >= 0.),
            stagger: hit.get(1).and_then(Value::as_f64).filter(|v| *v >= 0.),
            damage_bonus: num("damage bonus").unwrap_or(0.),
            launch: num("lift up").unwrap_or(0.),
            push: num("push aside").unwrap_or(0.),
            physical: get("physic").is_some(),
            down: get("down").is_some(),
            no_reaction: num("weapon damage apply") == Some(0.),
        })
    }
    fn object_motion(&self, id: u32, index: usize) -> Option<&str> {
        self.scripts
            .objects
            .get(&id)?
            .motions
            .get(index)
            .map(String::as_str)
    }
    fn object_attack(&self, id: u32, index: usize) -> Option<&str> {
        self.scripts
            .objects
            .get(&id)?
            .attacks
            .get(index)
            .map(String::as_str)
    }
    fn object_cue(&self, id: u32) -> Option<&str> {
        self.scripts
            .objects
            .get(&id)?
            .sounds
            .first()
            .map(String::as_str)
    }
    fn cue(&self, key: SkillKey, name: &str, index: usize) -> Option<&str> {
        let s = self.scripts.skills.get(&key)?;
        match name {
            "voice" => s.voices.get(index),
            "effect" => s.effects.get(index),
            _ => s.cues.get(name),
        }
        .map(String::as_str)
    }
    fn sound(&self, key: &str, roll: u32) -> Option<Sound<'_>> {
        let s = self.scripts.sounds.get(key)?;
        let keys = if !s.choices.is_empty() {
            let mut sum = 0u64;
            s.choices
                .iter()
                .find(|(_, w)| {
                    sum += u64::from(*w);
                    u64::from(roll) < sum
                })
                .and_then(|(k, _)| k.as_deref())
                .into_iter()
                .collect()
        } else {
            s.members.iter().map(String::as_str).collect()
        };
        Some(Sound {
            voice: s.voice,
            keys,
            file: s.file.as_deref(),
            weight: s.total.unwrap_or(100),
            program: s.program.as_deref(),
            random: !s.choices.is_empty(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_core::Box6;
    use dnf_script::model::{FrameImage, FrameScript, LayerScript};

    #[test]
    fn image_check_follows_only_reachable_nontransparent_layers() {
        let mut set = ScriptSet::default();
        let mut root = MotionScript {
            id: "root".into(),
            frames: vec![FrameScript::default()],
            layers: vec![LayerScript {
                clip: "child".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut child = MotionScript {
            id: "child".into(),
            frames: vec![FrameScript {
                images: vec![FrameImage {
                    path: "visible.img".into(),
                    index: 0,
                }],
                alpha: 1.,
                ..Default::default()
            }],
            ..Default::default()
        };
        set.motions.insert("child".into(), child.clone());
        let media = Media::new(Arc::new(set));
        assert!(media.visible(&root, &mut BTreeSet::new()));
        root.layers[0].start_frame = 1;
        assert!(!media.visible(&root, &mut BTreeSet::new()));
        child.frames[0].alpha = 0.;
        assert!(!media.visible(&child, &mut BTreeSet::new()));
        child.frames[0].alpha = 1.;
        child.frames[0].images[0].path.clear();
        assert!(!media.visible(&child, &mut BTreeSet::new()));
    }

    #[test]
    fn zero_delay_costume_sequence_holds_only_the_last_pose_until_recovery() {
        // The 2:1:338 terminal ANI advances directly from -1 to 1. Its
        // two frame delays are zero and the actor recovers 5.481 ms later.
        let mut m = MotionScript {
            id: "character/gunner/animation/deathcrisisend_body.ani".into(),
            frames: [194, 193]
                .into_iter()
                .enumerate()
                .map(|(i, index)| FrameScript {
                    index: i as u32,
                    images: vec![FrameImage {
                        path: "Character/Gunner/Equipment/Avatar/skin/gn_body%04d.img".into(),
                        index,
                    }],
                    alpha: 1.,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        assert!(convert_clip(&m, 1.).is_none());
        for speed in [1., 1.5] {
            let clock = clip_with_lifetime(&m, speed, Some(5.481)).unwrap();
            assert_eq!(clock.duration_ms, 5.481);
            assert_eq!(clock.frames[0].end_ms, 0.);
            assert_eq!(clock.frame_at(0., false).unwrap().frame, 1);
            assert_eq!(clock.frame_at(5.48, false).unwrap().frame, 1);
            assert!(clock.frame_at(5.481, false).is_none());
        }
        for invalid in [f64::NAN, f64::INFINITY, -1., 0.] {
            assert!(clip_with_lifetime(&m, 1., Some(invalid)).is_none());
        }
        m.frames[1].attack_boxes.push(Box6::from_array([1.; 6]));
        assert!(clip_with_lifetime(&m, 1., Some(5.481)).is_none());
        m.frames[1].attack_boxes.clear();
        m.layers.push(LayerScript::default());
        assert!(clip_with_lifetime(&m, 1., Some(5.481)).is_none());
        m.layers.clear();
        m.frames[1].images[0].path = "effect.img".into();
        assert!(clip_with_lifetime(&m, 1., Some(5.481)).is_none());
    }

    #[test]
    fn single_zero_delay_box_requires_a_measured_lifetime() {
        let bounds = [-390., -100., -135., 723., 227., 417.];
        let mut m = MotionScript {
            frames: vec![FrameScript {
                attack_boxes: vec![Box6::from_array(bounds)],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(convert_clip(&m, 1.).is_none());
        for invalid in [f64::NAN, f64::INFINITY, -1., 0.] {
            assert!(clip_with_lifetime(&m, 1., Some(invalid)).is_none());
            assert!(clip_with_lifetime(&m, invalid, Some(10.)).is_none());
        }
        let clip = clip_with_lifetime(&m, 1.8, Some(1005.966)).unwrap();
        assert_eq!(clip.duration_ms, 1005.966);
        assert_eq!(clip.frame_at(1005., false).unwrap().attack_boxes, [bounds]);
        assert!(clip.frame_at(1005.966, false).is_none());
        m.frames.push(FrameScript::default());
        assert!(clip_with_lifetime(&m, 1., Some(100.)).is_none());
        m.frames[1].duration_ms = 32.;
        assert_eq!(
            clip_with_lifetime(&m, 2., Some(190.)).unwrap().duration_ms,
            16.
        );
    }
}
