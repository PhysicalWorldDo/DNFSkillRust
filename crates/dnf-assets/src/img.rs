use std::borrow::Cow;
use std::io::Read;
use std::sync::Arc;

use flate2::read::ZlibDecoder;
use thiserror::Error;

pub const FMT_ARGB1555: i32 = 0x0e;
pub const FMT_ARGB4444: i32 = 0x0f;
pub const FMT_ARGB8888: i32 = 0x10;
pub const FMT_LINK: i32 = 0x11;
pub const FMT_DXT1: i32 = 0x12;
pub const FMT_DXT3: i32 = 0x13;
pub const FMT_DXT5: i32 = 0x14;
pub const FMT_BC7: i32 = 0x18;

pub const COMPRESS_NONE: i32 = 0x05;
pub const COMPRESS_ZLIB: i32 = 0x06;
pub const COMPRESS_DDS_ZLIB: i32 = 0x07;

const IMG_MAGIC_NEW: &[u8] = b"Neople Img File\0";
const IMG_MAGIC_OLD: &[u8] = b"Neople Image File\0";

#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("{0}")]
pub struct ImgError(pub String);

impl ImgError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

#[derive(Clone, Debug)]
pub struct SpriteFrameExt {
    pub keep: i32,
    pub sprite_index: i32,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub rotate: i32,
}

#[derive(Clone, Debug)]
pub struct ImgFrame<D = Vec<u8>> {
    pub format: i32,
    pub compress: i32,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub canvas_width: i32,
    pub canvas_height: i32,
    pub declared_size: i32,
    pub link_index: Option<i32>,
    pub data: D,
    pub sprite_ext: Option<SpriteFrameExt>,
}

#[derive(Clone, Debug)]
pub struct ImgSprite<D = Vec<u8>> {
    pub keep: i32,
    pub format: i32,
    pub index: i32,
    pub data_size: i32,
    pub raw_size: i32,
    pub width: i32,
    pub height: i32,
    pub data: D,
}

#[derive(Clone, Debug)]
pub struct ImgFile<D = Vec<u8>> {
    pub version: i32,
    pub keep: i32,
    pub images_size: i32,
    pub frames: Vec<ImgFrame<D>>,
    pub palettes: Vec<Vec<[u8; 4]>>,
    pub sprites: Vec<ImgSprite<D>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedPixels {
    pub width: u32,
    pub height: u32,
    /// Straight RGBA8, row-major, top-left origin.
    pub rgba: Vec<u8>,
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn tell(&self) -> usize {
        self.at
    }

    fn seek(&mut self, at: usize) {
        self.at = at;
    }

    fn read(&mut self, n: usize) -> Result<&'a [u8], ImgError> {
        let end = self
            .at
            .checked_add(n)
            .ok_or_else(|| ImgError::new("IMG offset overflow"))?;
        let out = self.data.get(self.at..end).ok_or_else(|| {
            ImgError::new(format!("IMG 数据截断：需要 {n} 字节，偏移 {}", self.at))
        })?;
        self.at = end;
        Ok(out)
    }

    fn i16(&mut self) -> Result<i16, ImgError> {
        let b = self.read(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Result<i32, ImgError> {
        let b = self.read(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

fn checked_pixels(width: i32, height: i32) -> Result<usize, ImgError> {
    if width <= 0 || height <= 0 {
        return Err(ImgError::new(format!("无效 IMG 尺寸 {width}x{height}")));
    }
    (width as usize)
        .checked_mul(height as usize)
        .filter(|n| *n <= usize::MAX / 4)
        .ok_or_else(|| ImgError::new("IMG 像素数溢出"))
}

fn pixel_size(format: i32) -> usize {
    match format {
        FMT_ARGB1555 | FMT_ARGB4444 => 2,
        FMT_ARGB8888 => 4,
        _ => 0,
    }
}

fn real_size(format: i32, width: i32, height: i32) -> Result<usize, ImgError> {
    let mut size = pixel_size(format);
    if size == 0 {
        size = 2;
    }
    checked_pixels(width, height)?
        .checked_mul(size)
        .ok_or_else(|| ImgError::new("IMG 原始数据大小溢出"))
}

fn read_palette(c: &mut Cursor<'_>) -> Result<Vec<[u8; 4]>, ImgError> {
    let count = c.i32()?;
    if !(0..=256).contains(&count) {
        return Err(ImgError::new(format!("无效调色板数量 {count}")));
    }
    let mut palette = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let b = c.read(4)?;
        palette.push([b[0], b[1], b[2], b[3]]);
    }
    Ok(palette)
}

fn read_frame_body<D: Default>(c: &mut Cursor<'_>, format: i32) -> Result<ImgFrame<D>, ImgError> {
    let compress = c.i32()?;
    let width = c.i32()?;
    let height = c.i32()?;
    let declared_size = c.i32()?;
    let x = c.i32()?;
    let y = c.i32()?;
    let canvas_width = c.i32()?;
    let canvas_height = c.i32()?;
    if declared_size < 0 {
        return Err(ImgError::new(format!(
            "IMG 帧数据大小为负：{declared_size}"
        )));
    }
    Ok(ImgFrame {
        format,
        compress,
        width,
        height,
        x,
        y,
        canvas_width,
        canvas_height,
        declared_size,
        link_index: None,
        data: D::default(),
        sprite_ext: None,
    })
}

impl ImgFile {
    pub fn parse(data: &[u8]) -> Result<Self, ImgError> {
        Self::parse_payloads(data)
    }
}

// A retained icon atlas owns its data. One-shot decodes can instead borrow
// every payload from the read-only NPK for the duration of the call.
impl<D: AsRef<[u8]>> ImgFile<D> {
    pub(crate) fn parse_payloads<'a>(data: &'a [u8]) -> Result<Self, ImgError>
    where
        D: Default + From<&'a [u8]>,
    {
        Self::parse_index(data, |range| data[range].into())
    }

    /// Retain checked payload ranges in a read-only mapping, or materialize
    /// borrowed/owned payloads for stand-alone readers through the same parser.
    pub(crate) fn parse_index(
        data: &[u8],
        payload: impl Fn(std::ops::Range<usize>) -> D,
    ) -> Result<Self, ImgError>
    where
        D: Default,
    {
        let mut c = Cursor::new(data);
        let mut images_size = 0;
        if data.starts_with(IMG_MAGIC_NEW) {
            c.seek(IMG_MAGIC_NEW.len());
            images_size = c.i32()?;
        } else if data.starts_with(IMG_MAGIC_OLD) {
            c.seek(IMG_MAGIC_OLD.len());
            let _ = c.i16()?;
        } else {
            return Err(ImgError::new("IMG magic 无效"));
        }
        let keep = c.i32()?;
        let version = c.i32()?;
        let count = c.i32()?;
        if !(0..=65535).contains(&count) {
            return Err(ImgError::new(format!("无效 IMG 帧数 {count}")));
        }
        if !matches!(version, 1 | 2 | 4 | 5 | 6) {
            return Err(ImgError::new(format!("不支持的 IMG 版本 {version}")));
        }
        let mut img = ImgFile {
            version,
            keep,
            images_size,
            frames: Vec::with_capacity(count as usize),
            palettes: Vec::new(),
            sprites: Vec::new(),
        };

        if version == 1 {
            return parse_v1(c, img, count, payload);
        }

        match version {
            4 => img.palettes.push(read_palette(&mut c)?),
            5 => {
                let sprite_count = c.i32()?;
                let _file_size_v5 = c.i32()?;
                if !(0..=65535).contains(&sprite_count) {
                    return Err(ImgError::new(format!(
                        "无效 IMG sprite 数量 {sprite_count}"
                    )));
                }
                img.palettes.push(read_palette(&mut c)?);
                for _ in 0..sprite_count {
                    let values = [
                        c.i32()?,
                        c.i32()?,
                        c.i32()?,
                        c.i32()?,
                        c.i32()?,
                        c.i32()?,
                        c.i32()?,
                    ];
                    if values[3] < 0 || values[4] < 0 {
                        return Err(ImgError::new("Ver5 sprite 数据大小为负"));
                    }
                    img.sprites.push(ImgSprite {
                        keep: values[0],
                        format: values[1],
                        index: values[2],
                        data_size: values[3],
                        raw_size: values[4],
                        width: values[5],
                        height: values[6],
                        data: D::default(),
                    });
                }
            }
            6 => {
                let palette_count = c.i32()?;
                if !(0..=256).contains(&palette_count) {
                    return Err(ImgError::new(format!("无效调色板组数量 {palette_count}")));
                }
                for _ in 0..palette_count {
                    img.palettes.push(read_palette(&mut c)?);
                }
            }
            _ => {}
        }

        let header_start = c.tell();
        let mut data_start = if img.images_size > 0 {
            header_start
                .checked_add(img.images_size as usize)
                .ok_or_else(|| ImgError::new("IMG dataStart 溢出"))?
        } else {
            usize::MAX
        };
        for _ in 0..count {
            let format = c.i32()?;
            if format == FMT_LINK {
                let frame = ImgFrame {
                    format,
                    compress: 0,
                    width: 0,
                    height: 0,
                    x: 0,
                    y: 0,
                    canvas_width: 0,
                    canvas_height: 0,
                    declared_size: 0,
                    link_index: Some(c.i32()?),
                    data: D::default(),
                    sprite_ext: None,
                };
                img.frames.push(frame);
                continue;
            }
            let mut frame = read_frame_body(&mut c, format)?;
            if version == 5 && frame.compress == COMPRESS_DDS_ZLIB {
                let v = [
                    c.i32()?,
                    c.i32()?,
                    c.i32()?,
                    c.i32()?,
                    c.i32()?,
                    c.i32()?,
                    c.i32()?,
                ];
                frame.sprite_ext = Some(SpriteFrameExt {
                    keep: v[0],
                    sprite_index: v[1],
                    left: v[2],
                    top: v[3],
                    right: v[4],
                    bottom: v[5],
                    rotate: v[6],
                });
            }
            img.frames.push(frame);
        }
        if data_start == usize::MAX {
            data_start = c.tell();
        }
        if data_start < c.tell() || data_start > data.len() {
            return Err(ImgError::new(format!(
                "IMG 数据段偏移无效：{data_start}，头部结束于 {}",
                c.tell()
            )));
        }

        let mut pos = data_start;
        for sprite in &mut img.sprites {
            let end = pos
                .checked_add(sprite.data_size as usize)
                .ok_or_else(|| ImgError::new("sprite 数据范围溢出"))?;
            data.get(pos..end)
                .ok_or_else(|| ImgError::new("Ver5 sprite 数据截断"))?;
            sprite.data = payload(pos..end);
            pos = end;
        }
        for frame in &mut img.frames {
            if frame.format == FMT_LINK || frame.compress == COMPRESS_DDS_ZLIB {
                continue;
            }
            let size = if frame.compress == COMPRESS_NONE {
                real_size(frame.format, frame.width, frame.height)?
            } else {
                frame.declared_size as usize
            };
            let end = pos
                .checked_add(size)
                .ok_or_else(|| ImgError::new("IMG 帧数据范围溢出"))?;
            data.get(pos..end).ok_or_else(|| {
                ImgError::new(format!("IMG 帧数据截断，偏移 {pos} 需要 {size} 字节"))
            })?;
            frame.data = payload(pos..end);
            pos = end;
        }
        img.resolve_link_metadata();
        Ok(img)
    }

    fn resolve(&self, index: usize) -> Result<(usize, &ImgFrame<D>), ImgError> {
        let mut current = index;
        let mut seen = Vec::new();
        loop {
            let frame = self
                .frames
                .get(current)
                .ok_or_else(|| ImgError::new(format!("IMG 帧号越界 {index}")))?;
            if frame.format != FMT_LINK {
                return Ok((current, frame));
            }
            if seen.contains(&current) {
                return Err(ImgError::new(format!("IMG 帧链接成环，起点 {index}")));
            }
            seen.push(current);
            current = frame
                .link_index
                .and_then(|v| usize::try_from(v).ok())
                .filter(|v| *v < self.frames.len())
                .ok_or_else(|| ImgError::new(format!("IMG 帧链接越界，帧 {current}")))?;
        }
    }

    fn resolve_link_metadata(&mut self) {
        let len = self.frames.len();
        for i in 0..len {
            if self.frames[i].format != FMT_LINK {
                continue;
            }
            let Ok((resolved, _)) = self.resolve(i) else {
                continue;
            };
            // A resolved target is a non-link. Borrow both headers without
            // cloning the target's entire compressed payload.
            let [f, target] = self.frames.get_disjoint_mut([i, resolved]).unwrap();
            f.compress = target.compress;
            f.width = target.width;
            f.height = target.height;
            f.x = target.x;
            f.y = target.y;
            f.canvas_width = target.canvas_width;
            f.canvas_height = target.canvas_height;
            f.declared_size = target.declared_size;
        }
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame_meta(&self, index: usize, palette_index: usize) -> Result<FrameMeta, ImgError> {
        let (_, f) = self.resolve(index)?;
        let _ = palette_index;
        Ok(FrameMeta {
            width: f.width.max(0) as u32,
            height: f.height.max(0) as u32,
            x: f.x,
            y: f.y,
            canvas_width: if f.canvas_width > 0 {
                f.canvas_width as u32
            } else {
                f.width.max(0) as u32
            },
            canvas_height: if f.canvas_height > 0 {
                f.canvas_height as u32
            } else {
                f.height.max(0) as u32
            },
            format: f.format,
            compress: f.compress,
        })
    }

    /// Decode one frame to straight RGBA8, before placing it on its IMG canvas.
    pub fn decode_frame(
        &self,
        index: usize,
        palette_index: usize,
    ) -> Result<DecodedPixels, ImgError> {
        self.decode_with(index, palette_index, |_, sprite| {
            Self::decode_atlas(sprite).map(Arc::new)
        })
    }

    fn decode_with(
        &self,
        index: usize,
        palette_index: usize,
        atlas: impl FnOnce(usize, &ImgSprite<D>) -> Result<Arc<DecodedPixels>, ImgError>,
    ) -> Result<DecodedPixels, ImgError> {
        let (resolved, f) = self.resolve(index)?;
        checked_pixels(f.width, f.height)?;
        let payload = f.data.as_ref();
        if payload.is_empty() {
            if f.compress == COMPRESS_DDS_ZLIB {
                if let Some(ext) = &f.sprite_ext {
                    let id = ext.sprite_index as usize;
                    let sprite = self.sprites.get(id).ok_or_else(|| {
                        ImgError::new(format!(
                            "IMG 帧 {resolved} 的 sprite 索引越界：{}",
                            ext.sprite_index
                        ))
                    })?;
                    let pixels = atlas(id, sprite)?;
                    return Self::crop_atlas(resolved, f, ext, &pixels);
                }
            }
            return Err(ImgError::new(format!("IMG 帧 {resolved} 没有像素数据")));
        }
        let indexed = f.format == FMT_ARGB1555
            && f.compress == COMPRESS_ZLIB
            && !self.palettes.is_empty()
            && (self.version != 5 || !self.palettes[0].is_empty());
        let raw = if f.compress == COMPRESS_ZLIB || f.compress == COMPRESS_DDS_ZLIB {
            if is_oodle(payload) {
                // Newer clients keep the legacy compression flag. Indexed
                // frames store a single palette index per pixel.
                let size = if indexed {
                    checked_pixels(f.width, f.height)?
                } else if pixel_size(f.format) != 0 {
                    real_size(f.format, f.width, f.height)?
                } else {
                    return Err(ImgError::new(format!(
                        "IMG 帧 {resolved} 缺少 Oodle 解压后的 DDS 大小"
                    )));
                };
                Cow::Owned(decompress_oodle(payload, size)?)
            } else {
                Cow::Owned(decompress_zlib(payload)?)
            }
        } else {
            Cow::Borrowed(payload)
        };
        let (rgba, width, height) = if matches!(f.format, FMT_DXT1 | FMT_DXT3 | FMT_DXT5 | FMT_BC7)
        {
            if f.format == FMT_BC7 {
                return Err(ImgError::new(format!(
                    "IMG 帧 {resolved} 使用 BC7，此解码路径尚未实现"
                )));
            }
            decode_dds(&raw)?
        } else if indexed {
            let palette = self
                .palettes
                .get(palette_index)
                .ok_or_else(|| ImgError::new(format!("调色板索引越界 {palette_index}")))?;
            let count = checked_pixels(f.width, f.height)?;
            let rgba = palette_decode(palette, &raw, count)?;
            (rgba, f.width as u32, f.height as u32)
        } else {
            let rgba = pixel_to_rgba(&raw, f.width, f.height, f.format)?;
            (rgba, f.width as u32, f.height as u32)
        };
        Ok(DecodedPixels {
            width,
            height,
            rgba,
        })
    }

    pub(crate) fn decode_atlas(sprite: &ImgSprite<D>) -> Result<DecodedPixels, ImgError> {
        let payload = sprite.data.as_ref();
        let raw = if payload.starts_with(b"DDS ") {
            Cow::Borrowed(payload)
        } else if is_oodle(payload) {
            Cow::Owned(decompress_oodle(payload, sprite.raw_size as usize)?)
        } else {
            Cow::Owned(decompress_zlib(payload)?)
        };
        if raw.len() != sprite.raw_size as usize {
            return Err(ImgError::new(format!(
                "sprite 数据长度 {} 与声明 raw_size {} 不符",
                raw.len(),
                sprite.raw_size
            )));
        }
        let (full, sw, sh) = match sprite.format {
            FMT_ARGB1555 | FMT_ARGB4444 | FMT_ARGB8888 => (
                pixel_to_rgba(&raw, sprite.width, sprite.height, sprite.format)?,
                sprite.width as usize,
                sprite.height as usize,
            ),
            FMT_BC7 => {
                return Err(ImgError::new(format!(
                    "IMG 图集 {} 使用 BC7，此解码路径尚未实现",
                    sprite.index
                )));
            }
            _ => {
                let (rgba, w, h) = decode_dds(&raw)?;
                (rgba, w as usize, h as usize)
            }
        };
        Ok(DecodedPixels {
            width: sw as u32,
            height: sh as u32,
            rgba: full,
        })
    }

    fn crop_atlas(
        resolved: usize,
        frame: &ImgFrame<D>,
        ext: &SpriteFrameExt,
        atlas: &DecodedPixels,
    ) -> Result<DecodedPixels, ImgError> {
        let (sw, sh, full) = (atlas.width as usize, atlas.height as usize, &atlas.rgba);
        let clamp = |value: i32, high: i32| value.clamp(0, high) as usize;
        let l = clamp(ext.left, sw as i32);
        let t = clamp(ext.top, sh as i32);
        let r = clamp(ext.right, sw as i32);
        let b = clamp(ext.bottom, sh as i32);
        if r <= l || b <= t {
            return Err(ImgError::new(format!(
                "IMG 帧 {resolved} 的 sprite 裁剪无效：{l},{t}..{r},{b}"
            )));
        }
        let w = r - l;
        let h = b - t;
        let mut out = vec![0u8; w * h * 4];
        if ext.rotate == 1 && w == frame.height as usize && h == frame.width as usize {
            for y in 0..w {
                for x in 0..h {
                    let from = ((t + x) * sw + l + w - 1 - y) * 4;
                    let to = (y * h + x) * 4;
                    out[to..to + 4].copy_from_slice(&full[from..from + 4]);
                }
            }
            return Ok(DecodedPixels {
                width: h as u32,
                height: w as u32,
                rgba: out,
            });
        }
        for row in 0..h {
            let src = ((t + row) * sw + l) * 4;
            let dst = row * w * 4;
            out[dst..dst + w * 4].copy_from_slice(&full[src..src + w * 4]);
        }
        Ok(DecodedPixels {
            width: w as u32,
            height: h as u32,
            rgba: out,
        })
    }

    /// Decode and place a frame onto its declared IMG canvas.
    pub fn render_frame(
        &self,
        index: usize,
        palette_index: usize,
    ) -> Result<CanvasImage, ImgError> {
        self.render_with(index, palette_index, |_, sprite| {
            Self::decode_atlas(sprite).map(Arc::new)
        })
    }

    pub(crate) fn render_with(
        &self,
        index: usize,
        palette_index: usize,
        atlas: impl FnOnce(usize, &ImgSprite<D>) -> Result<Arc<DecodedPixels>, ImgError>,
    ) -> Result<CanvasImage, ImgError> {
        let (_, f) = self.resolve(index)?;
        // V4 avatar sheets can mark a hidden layer with a 1x1 crop whose
        // left edge equals the canvas width. The four placeholder bytes
        // are not a complete zlib stream. Clipping leaves no visible pixels.
        // Keep decode_frame strict for callers that request the raw crop.
        if self.version == 4
            && f.format == FMT_ARGB1555
            && f.compress == COMPRESS_ZLIB
            && f.data.as_ref().len() == 4
            && (f.width, f.height, f.x, f.y) == (1, 1, f.canvas_width, 0)
            && f.canvas_width > 0
            && f.canvas_height > 0
        {
            return Ok(CanvasImage {
                width: f.canvas_width as u32,
                height: f.canvas_height as u32,
                rgba: vec![0; checked_pixels(f.canvas_width, f.canvas_height)? * 4],
                frame: self.frame_meta(index, palette_index)?,
            });
        }
        let decoded = self.decode_with(index, palette_index, atlas)?;
        let canvas_width = if f.canvas_width > 0 {
            f.canvas_width as u32
        } else {
            decoded.width
        };
        let canvas_height = if f.canvas_height > 0 {
            f.canvas_height as u32
        } else {
            decoded.height
        };
        let rgba = if f.x == 0
            && f.y == 0
            && (canvas_width, canvas_height) == (decoded.width, decoded.height)
        {
            decoded.rgba
        } else {
            let mut rgba = vec![0u8; canvas_width as usize * canvas_height as usize * 4];
            let sx = (-i64::from(f.x)).max(0) as usize;
            let tx = f.x.max(0) as usize;
            let len = (decoded.width as usize)
                .saturating_sub(sx)
                .min((canvas_width as usize).saturating_sub(tx));
            if len != 0 {
                for sy in 0..decoded.height {
                    let ty = f.y as i64 + sy as i64;
                    if ty < 0 || ty >= canvas_height as i64 {
                        continue;
                    }
                    let src = (sy as usize * decoded.width as usize + sx) * 4;
                    let dst = (ty as usize * canvas_width as usize + tx) * 4;
                    rgba[dst..dst + len * 4].copy_from_slice(&decoded.rgba[src..src + len * 4]);
                }
            }
            rgba
        };
        Ok(CanvasImage {
            width: canvas_width,
            height: canvas_height,
            rgba,
            frame: FrameMeta {
                width: decoded.width,
                height: decoded.height,
                x: f.x,
                y: f.y,
                canvas_width,
                canvas_height,
                format: f.format,
                compress: f.compress,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameMeta {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub format: i32,
    pub compress: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanvasImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub frame: FrameMeta,
}

fn parse_v1<'a, D>(
    mut c: Cursor<'a>,
    mut img: ImgFile<D>,
    count: i32,
    payload: impl Fn(std::ops::Range<usize>) -> D,
) -> Result<ImgFile<D>, ImgError>
where
    D: Default + AsRef<[u8]>,
{
    for _ in 0..count {
        let format = c.i32()?;
        if format == FMT_LINK {
            img.frames.push(ImgFrame {
                format,
                compress: 0,
                width: 0,
                height: 0,
                x: 0,
                y: 0,
                canvas_width: 0,
                canvas_height: 0,
                declared_size: 0,
                link_index: Some(c.i32()?),
                data: D::default(),
                sprite_ext: None,
            });
            continue;
        }
        let mut frame = read_frame_body(&mut c, format)?;
        let size = if frame.compress == COMPRESS_NONE {
            real_size(frame.format, frame.width, frame.height)?
        } else {
            frame.declared_size as usize
        };
        let start = c.tell();
        c.read(size)?;
        frame.data = payload(start..c.tell());
        img.frames.push(frame);
    }
    img.resolve_link_metadata();
    Ok(img)
}

fn is_oodle(data: &[u8]) -> bool {
    matches!(data, [0x8c | 0xcc, _, ..])
}

fn decompress_oodle(data: &[u8], size: usize) -> Result<Vec<u8>, ImgError> {
    // The decoder needs a fixed output buffer. Bound allocations from
    // untrusted frame dimensions or an atlas's declared size.
    if !(1..=256 * 1024 * 1024).contains(&size) {
        return Err(ImgError::new(format!("无效的 IMG Oodle 解压大小 {size}")));
    }
    let mut out = vec![0; size];
    let written = oozextract::Extractor::new()
        .read_from_slice(data, &mut out)
        .map_err(|e| ImgError::new(format!("IMG Oodle 解压失败：{e}")))?;
    if written != size {
        return Err(ImgError::new(format!(
            "IMG Oodle 解压长度 {written} 与预期 {size} 不符"
        )));
    }
    Ok(out)
}

fn decompress_zlib(data: &[u8]) -> Result<Vec<u8>, ImgError> {
    if data.is_empty() {
        return Err(ImgError::new("空的 zlib 数据"));
    }
    fn inflate(input: impl Read) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        ZlibDecoder::new(input).read_to_end(&mut out).ok()?;
        Some(out)
    }
    if data[0] == 0x78 {
        if let Some(out) = inflate(data) {
            return Ok(out);
        }
    } else if let Some(found) = data.iter().rposition(|b| *b == 0x78) {
        // Legacy streams may have the zlib prefix at the end.
        if let Some(out) = inflate(data[found..].chain(data)) {
            return Ok(out);
        }
        if let Some(header) = data.get(found..found + 2)
            && let Some(out) = inflate(header.chain(data))
        {
            return Ok(out);
        }
    }
    Err(ImgError::new("IMG zlib 数据无法解压"))
}

fn palette_decode(palette: &[[u8; 4]], indices: &[u8], count: usize) -> Result<Vec<u8>, ImgError> {
    if indices.len() < count {
        return Err(ImgError::new(format!(
            "调色板索引截断：{} < {count}",
            indices.len()
        )));
    }
    let mut out = vec![0u8; count * 4];
    if palette.is_empty() {
        return Ok(out);
    }
    for (i, index) in indices.iter().take(count).enumerate() {
        let color = palette[*index as usize % palette.len()];
        out[i * 4..i * 4 + 4].copy_from_slice(&color);
    }
    Ok(out)
}

fn pixel_to_rgba(raw: &[u8], width: i32, height: i32, format: i32) -> Result<Vec<u8>, ImgError> {
    let count = checked_pixels(width, height)?;
    let size = pixel_size(format);
    if size == 0 {
        return Err(ImgError::new(format!(
            "不是可直接解码的像素格式：0x{format:02x}"
        )));
    }
    if raw.len() < count * size {
        return Err(ImgError::new(format!(
            "像素数据截断：{} < {}",
            raw.len(),
            count * size
        )));
    }
    let mut out = vec![0u8; count * 4];
    for i in 0..count {
        let o = i * 4;
        match format {
            FMT_ARGB1555 => {
                let (v0, v1) = (raw[i * 2], raw[i * 2 + 1]);
                let b = v0 & 0x1f;
                let g = (v0 >> 5) | ((v1 & 3) << 3);
                let r = (v1 >> 2) & 0x1f;
                out[o] = (r << 3) | (r >> 2);
                out[o + 1] = (g << 3) | (g >> 2);
                out[o + 2] = (b << 3) | (b >> 2);
                out[o + 3] = if v1 & 0x80 != 0 { 255 } else { 0 };
            }
            FMT_ARGB4444 => {
                let (v0, v1) = (raw[i * 2], raw[i * 2 + 1]);
                out[o] = (v1 & 0xf) << 4;
                out[o + 1] = v0 & 0xf0;
                out[o + 2] = (v0 & 0xf) << 4;
                out[o + 3] = v1 & 0xf0;
            }
            FMT_ARGB8888 => {
                let (b, g, r, a) = (raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]);
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = a;
            }
            _ => unreachable!(),
        }
    }
    Ok(out)
}

fn rgb565(v: u16) -> [u8; 3] {
    let r = ((v >> 11) & 0x1f) as u8;
    let g = ((v >> 5) & 0x3f) as u8;
    let b = (v & 0x1f) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    ]
}

fn color_table(c0: u16, c1: u16, dxt1: bool) -> [[u8; 4]; 4] {
    let a = rgb565(c0);
    let b = rgb565(c1);
    let mut t = [
        [a[0], a[1], a[2], 255],
        [b[0], b[1], b[2], 255],
        [0, 0, 0, 255],
        [0, 0, 0, 255],
    ];
    if dxt1 && c0 <= c1 {
        for k in 0..3 {
            t[2][k] = ((a[k] as u16 + b[k] as u16) / 2) as u8;
        }
        // BC1 three-color blocks reserve selector 3 for transparent pixels.
        t[3] = [0; 4];
    } else {
        for k in 0..3 {
            t[2][k] = ((2 * a[k] as u16 + b[k] as u16) / 3) as u8;
            t[3][k] = ((a[k] as u16 + 2 * b[k] as u16) / 3) as u8;
        }
    }
    t
}

fn dxt_dimensions(
    data: &[u8],
    width: usize,
    height: usize,
    block_bytes: usize,
) -> Result<(usize, usize), ImgError> {
    if width == 0 || height == 0 {
        return Err(ImgError::new("无效 DXT 尺寸"));
    }
    let bw = (width + 3) / 4;
    let bh = (height + 3) / 4;
    let need = bw
        .checked_mul(bh)
        .and_then(|n| n.checked_mul(block_bytes))
        .ok_or_else(|| ImgError::new("DXT 数据大小溢出"))?;
    if data.len() < need {
        return Err(ImgError::new(format!(
            "DXT 块数据截断：{} < {need}",
            data.len()
        )));
    }
    Ok((bw, bh))
}

fn put_block(
    out: &mut [u8],
    width: usize,
    height: usize,
    bx: usize,
    by: usize,
    colors: &[[u8; 4]; 4],
    bits: u32,
    alphas: Option<&[u8; 16]>,
) {
    for p in 0..16 {
        let row = by * 4 + p / 4;
        let col = bx * 4 + p % 4;
        if row >= height || col >= width {
            continue;
        }
        let mut color = colors[((bits >> (p * 2)) & 3) as usize];
        if let Some(a) = alphas {
            color[3] = a[p];
        }
        let at = (row * width + col) * 4;
        out[at..at + 4].copy_from_slice(&color);
    }
}

fn decode_dxt1(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, ImgError> {
    let (bw, bh) = dxt_dimensions(data, width, height, 8)?;
    let mut out = vec![0u8; width * height * 4];
    let mut at = 0;
    for y in 0..bh {
        for x in 0..bw {
            let c0 = u16::from_le_bytes([data[at], data[at + 1]]);
            let c1 = u16::from_le_bytes([data[at + 2], data[at + 3]]);
            let bits = u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]);
            at += 8;
            put_block(
                &mut out,
                width,
                height,
                x,
                y,
                &color_table(c0, c1, true),
                bits,
                None,
            );
        }
    }
    Ok(out)
}

fn decode_dxt3(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, ImgError> {
    let (bw, bh) = dxt_dimensions(data, width, height, 16)?;
    let mut out = vec![0u8; width * height * 4];
    let mut at = 0;
    for y in 0..bh {
        for x in 0..bw {
            let c0 = u16::from_le_bytes([data[at], data[at + 1]]);
            let c1 = u16::from_le_bytes([data[at + 2], data[at + 3]]);
            let bits = u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]);
            let mut alpha = [0u8; 16];
            for p in 0..16 {
                let row =
                    u16::from_le_bytes([data[at + 8 + (p / 4) * 2], data[at + 9 + (p / 4) * 2]]);
                let n = ((row >> ((p % 4) * 4)) & 15) as u8;
                alpha[p] = n | (n << 4);
            }
            at += 16;
            put_block(
                &mut out,
                width,
                height,
                x,
                y,
                &color_table(c0, c1, false),
                bits,
                Some(&alpha),
            );
        }
    }
    Ok(out)
}

fn decode_dxt5(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>, ImgError> {
    let (bw, bh) = dxt_dimensions(data, width, height, 16)?;
    let mut out = vec![0u8; width * height * 4];
    let mut at = 0;
    for y in 0..bh {
        for x in 0..bw {
            let a0 = data[at];
            let a1 = data[at + 1];
            let mut table = [0u8; 8];
            table[0] = a0;
            table[1] = a1;
            if a0 > a1 {
                for i in 2..8 {
                    table[i] =
                        (((8 - i) as u16 * a0 as u16 + (i - 1) as u16 * a1 as u16) / 7) as u8;
                }
            } else {
                for i in 2..6 {
                    table[i] =
                        (((6 - i) as u16 * a0 as u16 + (i - 1) as u16 * a1 as u16) / 5) as u8;
                }
                table[6] = 0;
                table[7] = 255;
            }
            let mut alpha_bits = 0u64;
            for i in 0..6 {
                alpha_bits |= (data[at + 2 + i] as u64) << (8 * i);
            }
            let c0 = u16::from_le_bytes([data[at + 8], data[at + 9]]);
            let c1 = u16::from_le_bytes([data[at + 10], data[at + 11]]);
            let bits =
                u32::from_le_bytes([data[at + 12], data[at + 13], data[at + 14], data[at + 15]]);
            let mut alpha = [0u8; 16];
            for p in 0..16 {
                alpha[p] = table[((alpha_bits >> (p * 3)) & 7) as usize];
            }
            at += 16;
            put_block(
                &mut out,
                width,
                height,
                x,
                y,
                &color_table(c0, c1, false),
                bits,
                Some(&alpha),
            );
        }
    }
    Ok(out)
}

fn decode_dds(data: &[u8]) -> Result<(Vec<u8>, u32, u32), ImgError> {
    if data.len() < 128 || &data[..4] != b"DDS " {
        return Err(ImgError::new("DDS 头部无效或截断"));
    }
    let header = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if header != 124 {
        return Err(ImgError::new("DDS 头长度不是 124"));
    }
    let height = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
    let width = u32::from_le_bytes([data[16], data[17], data[18], data[19]]) as usize;
    let payload = data
        .get(4 + header..)
        .ok_or_else(|| ImgError::new("DDS 像素负载缺失"))?;
    let fourcc = &data[84..88];
    let rgba = match fourcc {
        b"DXT1" => decode_dxt1(payload, width, height)?,
        b"DXT3" => decode_dxt3(payload, width, height)?,
        b"DXT5" => decode_dxt5(payload, width, height)?,
        b"DX10" => {
            return Err(ImgError::new("DDS DX10/BC7 解码尚未实现"));
        }
        _ => {
            return Err(ImgError::new(format!(
                "不支持的 DDS FourCC {:?}",
                String::from_utf8_lossy(fourcc)
            )));
        }
    };
    Ok((rgba, width as u32, height as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(bytes: &mut Vec<u8>, values: &[i32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    fn compressed(raw: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        flate2::read::ZlibEncoder::new(raw, flate2::Compression::default())
            .read_to_end(&mut bytes)
            .unwrap();
        bytes
    }

    #[test]
    fn oodle_stored_frame_keeps_pixel_layout_and_rejects_truncation() {
        // A stored Kraken block carrying two synthetic ARGB1555 pixels.
        let data = [0xcc, 0x0c, 0x00, 0xfc, 0x1f, 0x80];
        let mut img = IMG_MAGIC_NEW.to_vec();
        fields(&mut img, &[36, 0, 2, 1]);
        fields(
            &mut img,
            &[FMT_ARGB1555, COMPRESS_ZLIB, 2, 1, 6, 0, 0, 2, 1],
        );
        img.extend(data);
        let frame = ImgFile::parse(&img).unwrap().decode_frame(0, 0).unwrap();
        assert_eq!(frame.rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
        assert!(decompress_oodle(&data[..4], 4).is_err());
        assert!(decompress_oodle(&data, usize::MAX).is_err());
    }

    #[test]
    fn mapped_frames_keep_links_clipping_and_full_payload_validation() {
        for version in [1, 2] {
            let mut data = IMG_MAGIC_NEW.to_vec();
            fields(&mut data, &[88, 0, version, 4]);
            fields(
                &mut data,
                &[FMT_ARGB8888, COMPRESS_NONE, 2, 1, 8, -1, 0, 2, 1],
            );
            let first = [0, 0, 0, 255, 3, 2, 1, 255];
            if version == 1 {
                data.extend(first);
            }
            fields(&mut data, &[FMT_LINK, 2, FMT_LINK, 0]);
            fields(
                &mut data,
                &[FMT_ARGB8888, COMPRESS_NONE, 1, 1, 4, 0, 0, 1, 1],
            );
            if version == 2 {
                data.extend(first);
            }
            data.extend([4, 5, 6, 7]);
            let img = ImgFile::<&[u8]>::parse_payloads(&data).unwrap();
            let owned = ImgFile::parse(&data).unwrap();
            assert!(data.as_ptr_range().contains(&img.frames[0].data.as_ptr()));
            assert_eq!(img.frames[1].width, 2);
            assert_eq!(
                img.render_frame(1, 0).unwrap().rgba,
                [1, 2, 3, 255, 0, 0, 0, 0]
            );
            assert_eq!(img.render_frame(3, 0).unwrap().rgba, [6, 5, 4, 7]);
            for i in 0..4 {
                assert_eq!(img.render_frame(i, 0), owned.render_frame(i, 0));
            }
            data.pop();
            assert_eq!(
                ImgFile::<&[u8]>::parse_payloads(&data).unwrap_err(),
                ImgFile::parse(&data).unwrap_err()
            );
        }
    }

    #[test]
    fn mapped_atlas_returns_owned_rotated_pixels() {
        let bytes = compressed(&[3, 2, 1, 255, 6, 5, 4, 128]);
        let mut data = IMG_MAGIC_NEW.to_vec();
        fields(&mut data, &[64, 0, 5, 1, 1, 0, 0]);
        fields(
            &mut data,
            &[0, FMT_ARGB8888, 0, bytes.len() as i32, 8, 2, 1],
        );
        fields(
            &mut data,
            &[FMT_ARGB8888, COMPRESS_DDS_ZLIB, 1, 2, 0, 0, 0, 1, 2],
        );
        fields(&mut data, &[0, 0, 0, 0, 2, 1, 1]);
        let offset = data.len();
        data.extend(bytes);
        let view = ImgFile::<&[u8]>::parse_payloads(&data).unwrap();
        assert_eq!(view.sprites[0].data.as_ptr(), data[offset..].as_ptr());
        let canvas = view.render_frame(0, 0).unwrap();
        let owned = ImgFile::parse(&data).unwrap();
        drop(data);
        assert_eq!(canvas.rgba, [4, 5, 6, 128, 1, 2, 3, 255]);
        assert_eq!(owned.render_frame(0, 0).unwrap(), canvas);
    }

    #[test]
    fn mapped_palette_preserves_selection_and_rotated_zlib_header() {
        let mut bytes = compressed(&[0]);
        bytes.rotate_left(2);
        let mut data = IMG_MAGIC_NEW.to_vec();
        fields(&mut data, &[36, 0, 6, 1, 2, 1, 1, 1, 2]);
        fields(
            &mut data,
            &[
                FMT_ARGB1555,
                COMPRESS_ZLIB,
                1,
                1,
                bytes.len() as i32,
                0,
                0,
                1,
                1,
            ],
        );
        data.extend(bytes);
        let view = ImgFile::<&[u8]>::parse_payloads(&data).unwrap();
        assert_eq!(view.render_frame(0, 0).unwrap().rgba, [1, 0, 0, 0]);
        assert_eq!(view.render_frame(0, 1).unwrap().rgba, [2, 0, 0, 0]);
        assert!(view.render_frame(0, 2).is_err());
    }

    #[test]
    fn off_canvas_equipment_marker_is_empty_but_visible_corruption_still_fails() {
        let mut data = IMG_MAGIC_NEW.to_vec();
        for field in [
            36,
            0,
            4,
            1,
            1,
            0,
            FMT_ARGB1555,
            COMPRESS_ZLIB,
            1,
            1,
            4,
            3,
            0,
            3,
            5,
        ] {
            data.extend_from_slice(&field.to_le_bytes());
        }
        data.extend_from_slice(&[0x78, 0x9c, 0x8d, 0x92]);
        let mut img = ImgFile::parse(&data).unwrap();
        assert!(img.decode_frame(0, 0).is_err());
        let canvas = img.render_frame(0, 0).unwrap();
        assert_eq!((canvas.width, canvas.height, canvas.frame.x), (3, 5, 3));
        assert_eq!(canvas.rgba, vec![0; 3 * 5 * 4]);
        img.frames[0].x = 2;
        assert!(img.render_frame(0, 0).is_err());
    }

    #[test]
    fn decodes_argb8888_as_rgba() {
        let raw = [3, 2, 1, 255];
        let rgba = pixel_to_rgba(&raw, 1, 1, FMT_ARGB8888).unwrap();
        assert_eq!(rgba, [1, 2, 3, 255]);
    }

    #[test]
    fn decodes_argb4444_and_1555() {
        let rgba = pixel_to_rgba(&[0xf0, 0xaf], 1, 1, FMT_ARGB4444).unwrap();
        assert_eq!(rgba, [0xf0, 0xf0, 0, 0xa0]);
        let rgba = pixel_to_rgba(&[0xff, 0x7f], 1, 1, FMT_ARGB1555).unwrap();
        assert_eq!(rgba, [255, 255, 255, 0]);
    }

    #[test]
    fn decodes_dxt1_solid_block() {
        // c0 = pure red, c1 = pure blue, all indices zero -> red.
        let mut block = vec![0x00, 0xf8, 0x1f, 0x00, 0, 0, 0, 0];
        let rgba = decode_dxt1(&block, 4, 4).unwrap();
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
        block[0] = 0;
        assert!(decode_dxt1(&block[..4], 4, 4).is_err());
    }

    #[test]
    fn dxt1_transparency_depends_on_the_selector_and_endpoint_order() {
        // Select 0, 1, 2, 3 across the first row. Actual black stays opaque.
        let block = [0, 0, 0xff, 0xff, 0xe4, 0, 0, 0];
        let rgba = decode_dxt1(&block, 4, 4).unwrap();
        assert_eq!(&rgba[..4], &[0, 0, 0, 255]);
        assert_eq!(&rgba[8..12], &[127, 127, 127, 255]);
        assert_eq!(&rgba[12..16], &[0, 0, 0, 0]);

        // Equal endpoints still allow transparency. Four-color BC1 and
        // the color blocks used with separate alpha never use that rule.
        assert_eq!(color_table(0, 0, true)[3], [0; 4]);
        assert_eq!(color_table(0xffff, 0, true)[3], [85, 85, 85, 255]);
        assert_eq!(color_table(0, 0xffff, false)[3], [170, 170, 170, 255]);
    }
}
