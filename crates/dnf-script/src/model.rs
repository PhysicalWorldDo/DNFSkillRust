use dnf_core::Box6;

use crate::ast::{Block, Value};
use crate::lexer::Span;
use crate::parser::ParseError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptKind {
    Motion,
    Attack,
    Skill,
    Object,
    Sound,
    Character,
    Room,
    Layer,
}

impl ScriptKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Motion => "motion",
            Self::Attack => "attack",
            Self::Skill => "skill",
            Self::Object => "object",
            Self::Sound => "sound",
            Self::Character => "character",
            Self::Room => "room",
            Self::Layer => "layer",
        }
    }
}

/// 115us graphic effect IDs, also carried by numeric flash markers.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Normal = 0,
    Dodge = 1,
    Additive = 2,
}

impl BlendMode {
    /// ANI/ALS and character layers use the same client effect names.
    pub fn from_graphic_effect(name: &str) -> Option<Self> {
        match name {
            "NONE" => Some(Self::Normal),
            "LINEARDODGE" => Some(Self::Additive),
            "DODGE" => Some(Self::Dodge),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlipMode {
    #[default]
    None,
    Horizontal,
    Vertical,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameImage {
    pub path: String,
    pub index: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EventScript {
    pub tag: String,
    pub args: Vec<Value>,
    pub fields: Vec<EventScript>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameScript {
    pub index: u32,
    pub duration_ms: f32,
    pub images: Vec<FrameImage>,
    /// Palette for fixed images. Avatar layers carry their own palette.
    pub palette: u32,
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub rotation_rad: f32,
    pub alpha: f32,
    pub blend: BlendMode,
    pub flip: FlipMode,
    pub attack_boxes: Vec<Box6>,
    pub damage_boxes: Vec<Box6>,
    pub events: Vec<EventScript>,
}

impl FrameScript {
    /// Converted ANI files retain both the original short tag and the
    /// qualified spelling. Read either without rewriting event provenance.
    pub fn image_property(&self, name: &str) -> Option<&[Value]> {
        self.events
            .iter()
            .find(|event| event.tag.strip_prefix("image property: ") == Some(name))
            .or_else(|| self.events.iter().find(|event| event.tag == name))
            .map(|event| event.args.as_slice())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerScript {
    pub name: String,
    pub order: i32,
    pub layer_id: Option<i32>,
    /// -1 is an explicit source marker and must not be coerced to frame 0.
    pub start_frame: i32,
    pub follow: String,
    pub clip: String,
    pub kind: String,
    pub args: Vec<Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MotionScript {
    pub id: String,
    pub schema: u32,
    pub source: Option<String>,
    pub source_sha256: Option<String>,
    pub frames: Vec<FrameScript>,
    pub layers: Vec<LayerScript>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttackScript {
    pub id: String,
    pub schema: u32,
    pub source: Option<String>,
    pub properties: Vec<EventScript>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterLayer {
    pub name: String,
    pub order: i32,
    pub kind: i32,
    pub alpha: u8,
    pub image: String,
    pub palette: u32,
    pub effect: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterScript {
    pub id: String,
    pub schema: u32,
    pub job: u32,
    pub weapon: String,
    pub body_pattern: String,
    pub outfit: Option<String>,
    pub layers: Vec<CharacterLayer>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomAnimation {
    pub motion: String,
    pub layer: String,
    pub position: [f32; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomScript {
    pub id: String,
    pub schema: u32,
    pub canvas: [u32; 2],
    pub view_scale: f32,
    pub crop: [f32; 2],
    pub tile_width: u32,
    pub row_height: f32,
    pub tile_origin_y: f32,
    pub tile_frames: u32,
    pub tile_image: String,
    pub extension_image: String,
    pub extension_copies: u32,
    pub extension_height: u32,
    pub source_size: [u32; 2],
    pub animations: Vec<RoomAnimation>,
}

pub(crate) fn header_identity(block: &Block) -> Result<(String, u32), ParseError> {
    let id = block
        .header
        .first()
        .and_then(Value::as_str)
        .ok_or_else(|| ParseError::new(block.span, "块头需要字符串标识"))?
        .to_string();
    let schema = match block.header.get(1).and_then(Value::as_word) {
        Some("schema") => block
            .header
            .get(2)
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .ok_or_else(|| ParseError::new(block.span, "schema 后需要正整数版本"))?
            as u32,
        _ => return Err(ParseError::new(block.span, "块头第二项必须是 schema 版本")),
    };
    Ok((id, schema))
}

fn one_value<'a>(values: &'a [Value], span: Span, what: &str) -> Result<&'a Value, ParseError> {
    if values.len() != 1 {
        return Err(ParseError::new(span, format!("{what} 需要正好一个值")));
    }
    Ok(&values[0])
}

fn string_field(block: &Block, key: &str) -> Result<Option<String>, ParseError> {
    let Some(field) = block.fields.iter().find(|f| f.key == key) else {
        return Ok(None);
    };
    let value = one_value(&field.values, field.span, key)?;
    let value = value
        .as_str()
        .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要字符串")))?;
    Ok(Some(value.to_string()))
}

fn i32_field(block: &Block, key: &str) -> Result<Option<i32>, ParseError> {
    let Some(field) = block.fields.iter().find(|f| f.key == key) else {
        return Ok(None);
    };
    one_value(&field.values, field.span, key)?
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .map(Some)
        .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要 32 位整数")))
}

fn u32_field(block: &Block, key: &str) -> Result<Option<u32>, ParseError> {
    let Some(field) = block.fields.iter().find(|f| f.key == key) else {
        return Ok(None);
    };
    one_value(&field.values, field.span, key)?
        .as_i64()
        .and_then(|v| u32::try_from(v).ok())
        .map(Some)
        .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要非负整数")))
}

fn unit_f32_field(block: &Block, key: &str, unit: &str) -> Result<Option<f32>, ParseError> {
    let Some(field) = block.fields.iter().find(|f| f.key == key) else {
        return Ok(None);
    };
    let value = one_value(&field.values, field.span, key)?;
    if value.unit() != Some(unit) {
        return Err(ParseError::new(
            field.span,
            format!("{key} 的单位必须是 {unit}"),
        ));
    }
    value
        .as_f64()
        .map(|v| Some(v as f32))
        .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要数字")))
}

fn two_values(
    block: &Block,
    key: &str,
    unit: Option<&str>,
) -> Result<Option<[f32; 2]>, ParseError> {
    let Some(field) = block.fields.iter().find(|f| f.key == key) else {
        return Ok(None);
    };
    if field.values.len() != 2 {
        return Err(ParseError::new(field.span, format!("{key} 需要两个数字")));
    }
    let mut out = [0.0f32; 2];
    for (i, value) in field.values.iter().enumerate() {
        if let Some(wanted) = unit
            && value.unit() != Some(wanted)
        {
            return Err(ParseError::new(
                field.span,
                format!("{key} 的单位必须是 {wanted}"),
            ));
        }
        out[i] = value
            .as_f64()
            .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要数字")))?
            as f32;
    }
    Ok(Some(out))
}

fn frame_from_block(block: &Block) -> Result<FrameScript, ParseError> {
    let index = block
        .header
        .first()
        .and_then(Value::as_i64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| ParseError::new(block.span, "frame 块头需要非负整数帧号"))?;
    let duration_ms = unit_f32_field(block, "time", "ms")?
        .filter(|v| *v >= 0.0)
        .ok_or_else(|| ParseError::new(block.span, "frame 需要非负的 time 毫秒值"))?;
    let mut frame = FrameScript {
        index,
        duration_ms,
        scale: [1.0, 1.0],
        alpha: 1.0,
        ..Default::default()
    };
    for field in &block.fields {
        match field.key.as_str() {
            "time" => {}
            "palette" => frame.palette = u32_field(block, "palette")?.unwrap_or_default(),
            "image" => {
                if field.values.len() != 2 {
                    return Err(ParseError::new(field.span, "image 需要路径和帧号"));
                }
                let path = field.values[0]
                    .as_str()
                    .ok_or_else(|| ParseError::new(field.span, "image 路径需要字符串"))?
                    .to_string();
                let index = field.values[1]
                    .as_i64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| ParseError::new(field.span, "image 帧号需要非负整数"))?;
                frame.images.push(FrameImage { path, index });
            }
            "offset" => {
                frame.offset = two_values(block, "offset", Some("px"))?
                    .ok_or_else(|| ParseError::new(field.span, "offset 缺值"))?;
            }
            "scale" => {
                frame.scale = two_values(block, "scale", None)?
                    .ok_or_else(|| ParseError::new(field.span, "scale 缺值"))?;
            }
            "rotation" => {
                let value = one_value(&field.values, field.span, "rotation")?;
                let number = value
                    .as_f64()
                    .ok_or_else(|| ParseError::new(field.span, "rotation 需要数字"))?;
                frame.rotation_rad = match value.unit() {
                    Some("rad") => number as f32,
                    Some("deg") => (number * std::f64::consts::PI / 180.0) as f32,
                    _ => {
                        return Err(ParseError::new(
                            field.span,
                            "rotation 的单位必须是 rad 或 deg",
                        ));
                    }
                };
            }
            "alpha" => {
                let value = one_value(&field.values, field.span, "alpha")?
                    .as_f64()
                    .ok_or_else(|| ParseError::new(field.span, "alpha 需要数字"))?;
                if !(0.0..=1.0).contains(&value) {
                    return Err(ParseError::new(field.span, "alpha 必须在 0 到 1 之间"));
                }
                frame.alpha = value as f32;
            }
            "blend" => {
                frame.blend = match one_value(&field.values, field.span, "blend")?.as_word() {
                    Some("normal") => BlendMode::Normal,
                    Some("additive") => BlendMode::Additive,
                    Some("dodge") => BlendMode::Dodge,
                    _ => {
                        return Err(ParseError::new(
                            field.span,
                            "blend 只能是 normal、additive 或 dodge",
                        ));
                    }
                };
            }
            "flip" => {
                frame.flip = match one_value(&field.values, field.span, "flip")?.as_word() {
                    Some("none") => FlipMode::None,
                    Some("horizontal") => FlipMode::Horizontal,
                    Some("vertical") => FlipMode::Vertical,
                    Some("both") => FlipMode::Both,
                    _ => return Err(ParseError::new(field.span, "flip 值无效")),
                };
            }
            "hitbox" | "damagebox" => {
                let key = field.key.as_str();
                frame.attack_boxes.extend(if key == "hitbox" {
                    box_field_single(field)?
                } else {
                    Vec::new()
                });
                frame.damage_boxes.extend(if key == "damagebox" {
                    box_field_single(field)?
                } else {
                    Vec::new()
                });
            }
            "event" => {
                let (tag, args) = parse_event(&field.values, field.span)?;
                if matches!(tag.as_str(), "flip type" | "image property: flip type") {
                    frame.flip = match args.first().and_then(Value::as_str) {
                        Some("HORIZON") => FlipMode::Horizontal,
                        Some("VERTICAL") => FlipMode::Vertical,
                        Some("ALL") => FlipMode::Both,
                        Some("NONE") => FlipMode::None,
                        _ => frame.flip,
                    };
                }
                frame.events.push(EventScript {
                    tag,
                    args,
                    fields: Vec::new(),
                });
            }
            key => {
                return Err(ParseError::new(
                    field.span,
                    format!("动作帧出现未知字段 {key}"),
                ));
            }
        }
    }
    for child in &block.blocks {
        if child.kind != "event" {
            return Err(ParseError::new(
                child.span,
                format!("frame 里不能出现 {} 块", child.kind),
            ));
        }
        let tag = child
            .header
            .first()
            .and_then(Value::as_str)
            .ok_or_else(|| ParseError::new(child.span, "event 块头需要字符串标签"))?
            .to_string();
        let mut fields = Vec::new();
        for field in &child.fields {
            if field.key != "field" {
                return Err(ParseError::new(
                    field.span,
                    format!("event 块只接受 field，得到 {}", field.key),
                ));
            }
            let (name, args) = parse_event(&field.values, field.span)?;
            fields.push(EventScript {
                tag: name,
                args,
                fields: Vec::new(),
            });
        }
        if !child.blocks.is_empty() {
            return Err(ParseError::new(child.span, "event 块暂不支持多层嵌套"));
        }
        frame.events.push(EventScript {
            tag,
            args: Vec::new(),
            fields,
        });
    }
    // Converted motions retain the original graphic effect as a frame event.
    if frame.blend == BlendMode::Normal
        && let Some(blend) = frame
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.tag.as_str(),
                    "graphic effect" | "image property: graphic effect"
                )
            })
            .find_map(|e| BlendMode::from_graphic_effect(e.args.first()?.as_str()?))
    {
        frame.blend = blend;
    }
    Ok(frame)
}

fn box_field_single(field: &crate::ast::Field) -> Result<Vec<Box6>, ParseError> {
    if field.values.len() != 6 {
        return Err(ParseError::new(field.span, "体积需要六个数"));
    }
    let mut numbers = [0.0f32; 6];
    for (i, value) in field.values.iter().enumerate() {
        if value.unit().is_some_and(|u| u != "px") {
            return Err(ParseError::new(field.span, "体积单位只能是 px"));
        }
        numbers[i] = value
            .as_f64()
            .ok_or_else(|| ParseError::new(field.span, "体积需要数字"))?
            as f32;
    }
    Ok(vec![Box6::from_array(numbers)])
}

fn parse_event(values: &[Value], span: Span) -> Result<(String, Vec<Value>), ParseError> {
    let Some(tag) = values.first().and_then(Value::as_str) else {
        return Err(ParseError::new(span, "event 需要字符串标签"));
    };
    Ok((tag.to_string(), values[1..].to_vec()))
}

fn layer_from_block(block: &Block) -> Result<LayerScript, ParseError> {
    let name = block
        .header
        .first()
        .and_then(Value::as_str)
        .ok_or_else(|| ParseError::new(block.span, "layer 块头需要字符串名"))?
        .to_string();
    let clip = string_field(block, "clip")?
        .ok_or_else(|| ParseError::new(block.span, "layer 需要 clip"))?;
    let mut layer = LayerScript {
        name,
        clip,
        follow: "actor".to_string(),
        ..Default::default()
    };
    for field in &block.fields {
        match field.key.as_str() {
            "clip" => {}
            "order" => {
                layer.order = i32_field(block, "order")?
                    .ok_or_else(|| ParseError::new(field.span, "order 缺值"))?;
            }
            "layer-id" => layer.layer_id = i32_field(block, "layer-id")?,
            "start-frame" => {
                layer.start_frame = i32_field(block, "start-frame")?
                    .filter(|&frame| frame >= -1)
                    .ok_or_else(|| ParseError::new(field.span, "start-frame 需要 -1 或非负整数"))?;
            }
            "follow" => {
                layer.follow = one_value(&field.values, field.span, "follow")?
                    .as_word()
                    .ok_or_else(|| ParseError::new(field.span, "follow 需要标识"))?
                    .to_string();
                if !matches!(layer.follow.as_str(), "actor" | "world") {
                    return Err(ParseError::new(field.span, "follow 只能是 actor 或 world"));
                }
            }
            "kind" => {
                layer.kind = one_value(&field.values, field.span, "kind")?
                    .as_word()
                    .ok_or_else(|| ParseError::new(field.span, "kind 需要标识"))?
                    .to_string();
            }
            "args" => {
                layer.args = field.values.clone();
            }
            key => {
                return Err(ParseError::new(
                    field.span,
                    format!("layer 出现未知字段 {key}"),
                ));
            }
        }
    }
    Ok(layer)
}

impl MotionScript {
    pub fn from_block(block: &Block) -> Result<Self, ParseError> {
        let (id, schema) = header_identity(block)?;
        let mut script = MotionScript {
            id,
            schema,
            source: string_field(block, "source")?,
            source_sha256: string_field(block, "source-sha256")?,
            ..Default::default()
        };
        for field in &block.fields {
            if !matches!(field.key.as_str(), "source" | "source-sha256") {
                return Err(ParseError::new(
                    field.span,
                    format!("motion 顶层出现未知字段 {}", field.key),
                ));
            }
        }
        for child in &block.blocks {
            match child.kind.as_str() {
                "frame" => script.frames.push(frame_from_block(child)?),
                "layer" => script.layers.push(layer_from_block(child)?),
                other => {
                    return Err(ParseError::new(
                        child.span,
                        format!("motion 里不能出现 {other} 块"),
                    ));
                }
            }
        }
        script.frames.sort_by_key(|f| f.index);
        for (i, frame) in script.frames.iter().enumerate() {
            if frame.index as usize != i {
                return Err(ParseError::new(
                    block.span,
                    format!("帧号必须从 0 连续递增，位置 {i} 却是 {}", frame.index),
                ));
            }
        }
        Ok(script)
    }
}

impl AttackScript {
    pub fn from_block(block: &Block) -> Result<Self, ParseError> {
        let (id, schema) = header_identity(block)?;
        let mut script = AttackScript {
            id,
            schema,
            source: string_field(block, "source")?,
            ..Default::default()
        };
        for field in &block.fields {
            match field.key.as_str() {
                "source" => {}
                "property" => {
                    let (tag, args) = parse_event(&field.values, field.span)?;
                    script.properties.push(EventScript {
                        tag,
                        args,
                        fields: Vec::new(),
                    });
                }
                key => {
                    return Err(ParseError::new(
                        field.span,
                        format!("attack 出现未知字段 {key}"),
                    ));
                }
            }
        }
        if !block.blocks.is_empty() {
            return Err(ParseError::new(block.span, "attack 暂不接受子块"));
        }
        Ok(script)
    }
}

impl CharacterScript {
    pub fn from_block(block: &Block) -> Result<Self, ParseError> {
        let (id, schema) = header_identity(block)?;
        let mut script = CharacterScript {
            id,
            schema,
            job: u32_field(block, "job")?
                .ok_or_else(|| ParseError::new(block.span, "character 需要 job"))?,
            weapon: string_field(block, "weapon")?
                .ok_or_else(|| ParseError::new(block.span, "character 需要 weapon"))?,
            body_pattern: string_field(block, "body-pattern")?
                .ok_or_else(|| ParseError::new(block.span, "character 需要 body-pattern"))?,
            outfit: string_field(block, "outfit")?,
            layers: Vec::new(),
        };
        for field in &block.fields {
            if !matches!(
                field.key.as_str(),
                "job" | "weapon" | "body-pattern" | "outfit"
            ) {
                return Err(ParseError::new(
                    field.span,
                    format!("character 出现未知字段 {}", field.key),
                ));
            }
        }
        for child in &block.blocks {
            if child.kind != "layer" {
                return Err(ParseError::new(
                    child.span,
                    format!("character 里不能出现 {} 块", child.kind),
                ));
            }
            let name = child
                .header
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| ParseError::new(child.span, "character layer 需要字符串名"))?
                .to_string();
            let mut layer = CharacterLayer {
                name,
                kind: 0,
                alpha: 255,
                ..Default::default()
            };
            for field in &child.fields {
                match field.key.as_str() {
                    "order" => {
                        layer.order = i32_field(child, "order")?
                            .ok_or_else(|| ParseError::new(field.span, "layer order 缺值"))?;
                    }
                    "kind" => {
                        layer.kind = i32_field(child, "kind")?
                            .ok_or_else(|| ParseError::new(field.span, "layer kind 缺值"))?;
                    }
                    "alpha" => {
                        let alpha = one_value(&field.values, field.span, "alpha")?
                            .as_i64()
                            .filter(|v| (0..=255).contains(v))
                            .ok_or_else(|| {
                                ParseError::new(field.span, "alpha 需要 0 到 255 的整数")
                            })?;
                        layer.alpha = alpha as u8;
                    }
                    "image" => {
                        layer.image = string_field(child, "image")?
                            .ok_or_else(|| ParseError::new(field.span, "layer image 缺值"))?;
                    }
                    "palette" => layer.palette = u32_field(child, "palette")?.unwrap_or_default(),
                    "effect" => layer.effect = string_field(child, "effect")?,
                    key => {
                        return Err(ParseError::new(
                            field.span,
                            format!("character layer 出现未知字段 {key}"),
                        ));
                    }
                }
            }
            if layer.image.is_empty() {
                return Err(ParseError::new(child.span, "character layer 需要 image"));
            }
            if !child.blocks.is_empty() {
                return Err(ParseError::new(child.span, "character layer 不能再嵌套块"));
            }
            script.layers.push(layer);
        }
        script.layers.sort_by_key(|layer| layer.order);
        Ok(script)
    }
}

impl RoomScript {
    pub fn from_block(block: &Block) -> Result<Self, ParseError> {
        let (id, schema) = header_identity(block)?;
        let required = |message: &str, span| ParseError::new(span, message);
        let mut script = RoomScript {
            id,
            schema,
            canvas: u32_pair_field(block, "canvas")?
                .ok_or_else(|| required("room 需要 canvas", block.span))?,
            view_scale: float_field(block, "view-scale")?
                .ok_or_else(|| required("room 需要 view-scale", block.span))?,
            crop: pair_float_field(block, "crop")?
                .ok_or_else(|| required("room 需要 crop", block.span))?,
            tile_width: u32_field(block, "tile-width")?
                .ok_or_else(|| required("room 需要 tile-width", block.span))?,
            row_height: float_field(block, "row-height")?
                .ok_or_else(|| required("room 需要 row-height", block.span))?,
            tile_origin_y: float_field(block, "tile-origin-y")?
                .ok_or_else(|| required("room 需要 tile-origin-y", block.span))?,
            tile_frames: u32_field(block, "tile-frames")?
                .ok_or_else(|| required("room 需要 tile-frames", block.span))?,
            tile_image: string_field(block, "tile-image")?
                .ok_or_else(|| required("room 需要 tile-image", block.span))?,
            extension_image: string_field(block, "extension-image")?
                .ok_or_else(|| required("room 需要 extension-image", block.span))?,
            extension_copies: u32_field(block, "extension-copies")?
                .ok_or_else(|| required("room 需要 extension-copies", block.span))?,
            extension_height: u32_field(block, "extension-height")?
                .ok_or_else(|| required("room 需要 extension-height", block.span))?,
            source_size: u32_pair_field(block, "source-size")?
                .ok_or_else(|| required("room 需要 source-size", block.span))?,
            animations: Vec::new(),
        };
        const ALLOWED: &[&str] = &[
            "canvas",
            "view-scale",
            "crop",
            "tile-width",
            "row-height",
            "tile-origin-y",
            "tile-frames",
            "tile-image",
            "extension-image",
            "extension-copies",
            "extension-height",
            "source-size",
        ];
        for field in &block.fields {
            if !ALLOWED.contains(&field.key.as_str()) {
                return Err(ParseError::new(
                    field.span,
                    format!("room 出现未知字段 {}", field.key),
                ));
            }
        }
        for child in &block.blocks {
            if child.kind != "animation" {
                return Err(ParseError::new(
                    child.span,
                    format!("room 里不能出现 {} 块", child.kind),
                ));
            }
            let motion = child
                .header
                .first()
                .and_then(Value::as_str)
                .ok_or_else(|| ParseError::new(child.span, "room animation 需要动作路径"))?
                .to_string();
            let layer = string_field(child, "layer")?
                .ok_or_else(|| ParseError::new(child.span, "room animation 需要 layer"))?;
            let position = triple_float_field(child, "position")?
                .ok_or_else(|| ParseError::new(child.span, "room animation 需要 position"))?;
            for field in &child.fields {
                if !matches!(field.key.as_str(), "layer" | "position") {
                    return Err(ParseError::new(
                        field.span,
                        format!("room animation 出现未知字段 {}", field.key),
                    ));
                }
            }
            if !child.blocks.is_empty() {
                return Err(ParseError::new(child.span, "room animation 不能再嵌套块"));
            }
            script.animations.push(RoomAnimation {
                motion,
                layer,
                position,
            });
        }
        Ok(script)
    }
}

fn float_field(block: &Block, key: &str) -> Result<Option<f32>, ParseError> {
    let Some(field) = block.fields.iter().find(|field| field.key == key) else {
        return Ok(None);
    };
    one_value(&field.values, field.span, key)?
        .as_f64()
        .map(|value| Some(value as f32))
        .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要数字")))
}

fn u32_pair_field(block: &Block, key: &str) -> Result<Option<[u32; 2]>, ParseError> {
    let Some(field) = block.fields.iter().find(|field| field.key == key) else {
        return Ok(None);
    };
    if field.values.len() != 2 {
        return Err(ParseError::new(field.span, format!("{key} 需要两个整数")));
    }
    let mut out = [0u32; 2];
    for (index, value) in field.values.iter().enumerate() {
        out[index] = value
            .as_i64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要两个非负整数")))?;
    }
    Ok(Some(out))
}

fn pair_float_field(block: &Block, key: &str) -> Result<Option<[f32; 2]>, ParseError> {
    let Some(field) = block.fields.iter().find(|field| field.key == key) else {
        return Ok(None);
    };
    if field.values.len() != 2 {
        return Err(ParseError::new(field.span, format!("{key} 需要两个数字")));
    }
    let mut out = [0.0f32; 2];
    for (index, value) in field.values.iter().enumerate() {
        out[index] = value
            .as_f64()
            .map(|value| value as f32)
            .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要数字")))?;
    }
    Ok(Some(out))
}

fn triple_float_field(block: &Block, key: &str) -> Result<Option<[f32; 3]>, ParseError> {
    let Some(field) = block.fields.iter().find(|field| field.key == key) else {
        return Ok(None);
    };
    if field.values.len() != 3 {
        return Err(ParseError::new(field.span, format!("{key} 需要三个数字")));
    }
    let mut out = [0.0f32; 3];
    for (index, value) in field.values.iter().enumerate() {
        out[index] = value
            .as_f64()
            .map(|value| value as f32)
            .ok_or_else(|| ParseError::new(field.span, format!("{key} 需要数字")))?;
    }
    Ok(Some(out))
}
