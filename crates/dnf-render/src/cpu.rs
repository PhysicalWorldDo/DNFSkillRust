use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use crate::FrameTransform;
use crate::shader::Shader;
use crate::weapon::{WEAPON_LAYER, WeaponDraw, weapon_draw};
use dnf_assets::{img::CanvasImage, library::ResourceLibrary};
use dnf_script::{BlendMode, CharacterScript, FrameScript, MotionScript};
use thiserror::Error;

pub mod plan;
mod sampling;
use sampling::Sampling;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error(transparent)]
    Library(#[from] dnf_assets::library::LibraryError),
    #[error("frame image path uses a dynamic pattern and cannot be resolved yet: {0}")]
    DynamicImage(String),
    #[error("motion script does not have frame {0}")]
    MissingFrame(u32),
    #[error("cannot write PNG {path}: {source}")]
    Png {
        path: std::path::PathBuf,
        #[source]
        source: png::EncodingError,
    },
    #[error("cannot create PNG {path}: {source}")]
    Create {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaCanvas {
    pub width: u32,
    pub height: u32,
    /// Straight RGBA8, row-major, top-left origin.
    pub rgba: Vec<u8>,
}

impl RgbaCanvas {
    pub fn new(width: u32, height: u32, clear: [u8; 4]) -> Self {
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..width as usize * height as usize {
            rgba.extend_from_slice(&clear);
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    /// Sample in texture coordinates, with the first texel centred on
    /// (0.5, 0.5). Use the same alpha interpolation as a regular sprite.
    pub fn sample_linear(&self, x: f32, y: f32) -> [u8; 4] {
        if self.width == 0 || self.height == 0 {
            return [0; 4];
        }
        sampling::bilinear(&self.rgba, self.width, self.height, x, y, false)
            .map(|v| v.round() as u8)
    }

    /// Apply the ANI HSLCOLOURIZE operation to a composited texture.
    /// The hue is in degrees, saturation and lightness are percentages.
    pub fn colourize_hsl(&mut self, hue: f32, saturation: f32, lightness: f32) {
        Shader::Hsl(hue, saturation, lightness).apply_tinted(
            &mut self.rgba,
            self.width as usize,
            [1.; 3],
        );
    }

    /// A screen-color pass over an opaque room canvas.
    pub fn wash(&mut self, color: [u8; 4], blend: BlendMode) {
        let alpha = u32::from(color[3]);
        if alpha == 0 {
            return;
        }
        let rgb = [color[0], color[1], color[2]].map(u32::from);
        for dst in self.rgba.chunks_exact_mut(4) {
            for (pixel, source) in dst.iter_mut().zip(rgb) {
                let d = u32::from(*pixel);
                let sum = match blend {
                    BlendMode::Normal => source * alpha + d * (255 - alpha),
                    BlendMode::Additive => source * alpha + d * 255,
                    BlendMode::Dodge => d * (source + alpha),
                };
                *pixel = ((sum + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// Compose one ANI frame using the clip's operation order and pivot.
/// Avatar expansion and weapon visibility use the same path as scene draws.
pub fn render_motion_frame(
    library: &ResourceLibrary,
    motion: &MotionScript,
    frame_index: u32,
    width: u32,
    height: u32,
    anchor: [f32; 2],
    facing: i32,
    clear: [u8; 4],
) -> Result<RgbaCanvas, RenderError> {
    render_motion_frame_with_avatar(
        library,
        motion,
        frame_index,
        width,
        height,
        anchor,
        facing,
        clear,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_motion_frame_with_avatar(
    library: &ResourceLibrary,
    motion: &MotionScript,
    frame_index: u32,
    width: u32,
    height: u32,
    anchor: [f32; 2],
    facing: i32,
    clear: [u8; 4],
    avatar: Option<&CharacterScript>,
) -> Result<RgbaCanvas, RenderError> {
    let mut canvas = RgbaCanvas::new(width, height, clear);
    draw_frame(
        &mut Output::Direct(&mut canvas),
        library,
        false,
        motion,
        frame_index,
        anchor,
        facing,
        avatar,
        1.0,
        None,
    )?;
    Ok(canvas)
}

pub struct SceneSprite<'a> {
    pub motion: &'a MotionScript,
    pub frame_index: u32,
    pub transform: Option<FrameTransform>,
    pub anchor: [f32; 2],
    pub facing: i32,
    pub avatar: Option<&'a CharacterScript>,
    /// Extra world-to-canvas scale, e.g. the training room's 51/32 view zoom.
    pub scale: f32,
}

impl SceneSprite<'_> {
    /// Keep the object's local size separate from the view zoom for AUTO.
    pub fn with_object_scale(mut self, scale: f32) -> Self {
        if scale != 1.
            && let Some(frame) = self
                .motion
                .frames
                .iter()
                .find(|f| f.index == self.frame_index)
        {
            let pose = self
                .transform
                .get_or_insert_with(|| FrameTransform::original(frame));
            pose.draw.object_scale = scale;
        }
        self
    }
}

/// Compose several motion frames into one clear canvas in caller-given order.
/// This is still the CPU reference path; gameplay decides the sprites and
/// their anchors, this function only draws them.
pub fn render_scene(
    library: &ResourceLibrary,
    width: u32,
    height: u32,
    clear: [u8; 4],
    sprites: &[SceneSprite<'_>],
) -> Result<RgbaCanvas, RenderError> {
    let mut canvas = RgbaCanvas::new(width, height, clear);
    draw_sprites(&mut canvas, library, sprites)?;
    Ok(canvas)
}

pub fn draw_sprites(
    canvas: &mut RgbaCanvas,
    library: &ResourceLibrary,
    sprites: &[SceneSprite<'_>],
) -> Result<(), RenderError> {
    let workers = row_workers(sprites.len(), canvas.height);
    if workers < 2 {
        return draw_sprites_range(&mut Output::Direct(canvas), library, sprites, false);
    }
    draw_sprites_parallel(canvas, library, sprites, workers)
}

// The original CPU row partitions affect f32 sample positions. Keep this
// decision shared with the GPU even though its workgroup layout is unrelated.
const CHUNK_ROWS: usize = 64;

fn row_workers(count: usize, height: u32) -> usize {
    if count < 24 || height < CHUNK_ROWS as u32 || std::env::var_os("DNF_RENDER_SERIAL").is_some() {
        return 1;
    }
    std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .min(8)
}

/// Opt in only for a child of a verified RX-78 cast. Standalone previews
/// and ordinary batches may share the same texture or even the same ANI.
pub fn draw_rx_overlay(
    canvas: &mut RgbaCanvas,
    library: &ResourceLibrary,
    sprite: &SceneSprite<'_>,
) -> Result<(), RenderError> {
    draw_sprites_range(
        &mut Output::Direct(canvas),
        library,
        std::slice::from_ref(sprite),
        true,
    )
}

fn draw_sprites_range(
    output: &mut Output<'_>,
    library: &ResourceLibrary,
    sprites: &[SceneSprite<'_>],
    allow_rx: bool,
) -> Result<(), RenderError> {
    for sprite in sprites {
        draw_frame(
            output,
            library,
            allow_rx,
            sprite.motion,
            sprite.frame_index,
            sprite.anchor,
            sprite.facing,
            sprite.avatar,
            sprite.scale,
            sprite.transform,
        )?;
    }
    Ok(())
}

/// A single resolution of the ordered layer list serves all row workers.
/// Keep the serial and RX paths immediate, including their partial draws on error.
enum Output<'a> {
    Direct(&'a mut RgbaCanvas),
    Batch(&'a mut Vec<Layer>),
    Gpu(&'a mut Vec<Layer>),
}

struct Layer {
    image: Arc<CanvasImage>,
    frame: FrameScript,
    anchor: [f32; 2],
    facing: f32,
    tint: [f32; 3],
    scale: f32,
    key: Option<ImageKey>,
    clip_at_feet: bool,
    sampling: Sampling,
    effect: Option<plan::TexelEffect>,
    prepared: OnceLock<Prepared>,
}

struct Prepared {
    bounds: (u32, u32, u32, u32),
    premultiplied: Option<Arc<Vec<u8>>>,
}

fn alpha_bounds(
    key: Option<ImageKey>,
    source: &[u8],
    width: u32,
    height: u32,
    tile: Option<dnf_assets::img::FrameMeta>,
) -> (u32, u32, u32, u32) {
    match key {
        Some(key) => cached_alpha_bounds(key.source, source, width, height, tile),
        None => (0, 0, width, height),
    }
}

impl Prepared {
    fn new(
        source: &[u8],
        width: u32,
        height: u32,
        frame: &FrameScript,
        tint: [f32; 3],
        key: Option<ImageKey>,
        linear: bool,
    ) -> Self {
        let bounds = alpha_bounds(key, source, width, height, None);
        // DODGE multiplies straight RGB by the destination. A texture cached
        // for LINEARDODGE would apply source alpha to that term a second time.
        let premultiply = match frame.blend {
            BlendMode::Normal => frame.alpha != 1.0 || tint != [1.0; 3],
            BlendMode::Additive => true,
            BlendMode::Dodge => false,
        };
        // Linear filtering reads the original texels and modulates after sampling.
        let premultiplied = (!linear && premultiply).then(|| match key {
            Some(key) => cached_premultiply_source(key.premultiplied, source, tint, frame.alpha),
            None => Arc::new(premultiply_source(source, tint, frame.alpha)),
        });
        Self {
            bounds,
            premultiplied,
        }
    }
}

impl Layer {
    fn prepare(&self) -> &Prepared {
        self.prepared.get_or_init(|| {
            Prepared::new(
                &self.image.rgba,
                self.image.width,
                self.image.height,
                &self.frame,
                self.tint,
                self.key,
                self.sampling.linear(),
            )
        })
    }
}

struct Surface<'a> {
    width: u32,
    height: u32,
    rgba: &'a mut [u8],
}

impl Surface<'_> {
    fn clipped(mut self, clip_at_feet: bool, feet: f32) -> Self {
        self.height = clipped_height(self.height, clip_at_feet, feet);
        self
    }
}

// Clip in destination coordinates before any local pivot adjustment.
// A pixel belongs above the ground line when its center y + 0.5 < feet.
fn clipped_height(height: u32, clip_at_feet: bool, feet: f32) -> u32 {
    if clip_at_feet {
        height.min((feet - 0.5).ceil() as u32)
    } else {
        height
    }
}

impl<'a> From<&'a mut RgbaCanvas> for Surface<'a> {
    fn from(canvas: &'a mut RgbaCanvas) -> Self {
        Self {
            width: canvas.width,
            height: canvas.height,
            rgba: &mut canvas.rgba,
        }
    }
}

impl Output<'_> {
    #[allow(clippy::too_many_arguments)]
    fn image(
        &mut self,
        mut image: Arc<CanvasImage>,
        frame: &FrameScript,
        anchor: [f32; 2],
        facing: f32,
        mut tint: [f32; 3],
        scale: f32,
        mut key: Option<ImageKey>,
        clip_at_feet: bool,
        sampling: Sampling,
    ) {
        if frame.scale[0] * scale == 0. || frame.scale[1] * scale == 0. || facing == 0. {
            return;
        }
        let sampling = sampling.resolve(frame, image.frame.format, clip_at_feet);
        let mut effect = None;
        if let Some(shader) = sampling.shader
            && !matches!(shader, Shader::Distort(_))
        {
            if matches!(self, Self::Gpu(_)) {
                effect = plan::TexelEffect::resolve(shader, tint);
            }
            if effect.is_none() {
                // CPU reference and shaders that cannot be evaluated exactly on the GPU.
                let img = Arc::make_mut(&mut image);
                if tint == [1.; 3] {
                    shader.apply(&mut img.rgba, img.width as usize);
                } else {
                    shader.apply_tinted(&mut img.rgba, img.width as usize, tint);
                }
                key = None;
            }
            tint = [1.; 3];
        }
        match self {
            Self::Direct(canvas) => draw_image_keyed(
                Surface::from(&mut **canvas).clipped(clip_at_feet, anchor[1]),
                &image.rgba,
                image.width,
                image.height,
                frame,
                anchor,
                facing,
                tint,
                scale,
                key,
                Some(image.frame),
                sampling,
            ),
            Self::Batch(layers) | Self::Gpu(layers) => layers.push(Layer {
                image,
                frame: frame.clone(),
                anchor,
                facing,
                tint,
                scale,
                key,
                clip_at_feet,
                sampling,
                effect,
                prepared: OnceLock::new(),
            }),
        }
    }
}

fn draw_sprites_parallel(
    canvas: &mut RgbaCanvas,
    library: &ResourceLibrary,
    sprites: &[SceneSprite<'_>],
    workers: usize,
) -> Result<(), RenderError> {
    let mut layers = Vec::with_capacity(sprites.len());
    draw_sprites_range(&mut Output::Batch(&mut layers), library, sprites, false)?;
    // Displacement can sample a different worker's rows. Finish every lower
    // layer before taking a snapshot, then resume parallel composition.
    let mut first = 0;
    for (i, layer) in layers.iter().enumerate() {
        if matches!(layer.sampling.shader, Some(Shader::Distort(_))) {
            draw_layers_parallel(canvas, &layers[first..i], workers);
            let img = &layer.image;
            draw_prepared(
                Surface::from(&mut *canvas),
                &img.rgba,
                img.width,
                img.height,
                &layer.frame,
                layer.anchor,
                layer.facing,
                layer.tint,
                layer.scale,
                layer.prepare(),
                Some(img.frame),
                layer.sampling,
            );
            first = i + 1;
        }
    }
    draw_layers_parallel(canvas, &layers[first..], workers);
    Ok(())
}

fn draw_layers_parallel(canvas: &mut RgbaCanvas, layers: &[Layer], workers: usize) {
    let width = canvas.width;
    let pitch = width as usize * 4;
    if pitch == 0 || canvas.height == 0 || layers.is_empty() {
        return;
    }
    let workers = workers.min((canvas.height as usize).div_ceil(CHUNK_ROWS));
    // Give out disjoint slices. Keep exactly the old 64-row coordinate origins:
    // transforming first and subtracting top later changes f32 rounding.
    let chunks = Mutex::new(canvas.rgba.chunks_mut(pitch * CHUNK_ROWS).enumerate());
    let draw = |worker: usize| {
        // Share cold image work even when the global cache is full.
        for layer in layers.iter().skip(worker).step_by(workers) {
            layer.prepare();
        }
        loop {
            let Some((index, rgba)) = chunks.lock().unwrap().next() else {
                break;
            };
            let top = (index * CHUNK_ROWS) as f32;
            let height = (rgba.len() / pitch) as u32;
            for layer in layers {
                let image = &layer.image;
                let anchor = [layer.anchor[0], layer.anchor[1] - top];
                draw_prepared(
                    Surface {
                        width,
                        height,
                        rgba,
                    }
                    .clipped(layer.clip_at_feet, anchor[1]),
                    &image.rgba,
                    image.width,
                    image.height,
                    &layer.frame,
                    anchor,
                    layer.facing,
                    layer.tint,
                    layer.scale,
                    layer.prepare(),
                    Some(image.frame),
                    layer.sampling,
                );
            }
        }
    };
    std::thread::scope(|scope| {
        for worker in 1..workers {
            let draw = &draw;
            scope.spawn(move || draw(worker));
        }
        draw(0);
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_frame(
    output: &mut Output<'_>,
    library: &ResourceLibrary,
    allow_rx: bool,
    motion: &MotionScript,
    frame_index: u32,
    anchor: [f32; 2],
    facing: i32,
    avatar: Option<&CharacterScript>,
    extra_scale: f32,
    transform: Option<FrameTransform>,
) -> Result<(), RenderError> {
    let frame = motion
        .frames
        .iter()
        .find(|f| f.index == frame_index)
        .ok_or(RenderError::MissingFrame(frame_index))?;
    let monochrome_red = allow_rx && rx_overlay(&motion.id, frame);
    let draw = transform.map(|pose| pose.draw).unwrap_or_default();
    let mut sampling = Sampling::read(motion, frame, draw);
    // RX-78 uses a separate, explicitly enabled overlay pass.
    if rx_overlay(&motion.id, frame) {
        sampling.shader = None;
    }
    let mut sampled;
    let (frame, tint) = if let Some(pose) = transform {
        sampled = frame.clone();
        sampled.offset = pose.offset;
        sampled.scale = pose.scale;
        sampled.rotation_rad = pose.angle;
        sampled.alpha = pose.alpha;
        if let Some(blend) = draw.spectrum {
            sampled.blend = blend;
        }
        (&sampled, pose.tint)
    } else {
        (frame, FrameTransform::tint(frame))
    };
    if frame.alpha <= 0.0 {
        return Ok(());
    }
    for image in &frame.images {
        if let Some(avatar) = avatar
            && (media_path(&image.path) == media_path(&avatar.body_pattern)
                // Charge Burst VP1 names a fixed skin, but the 7142 light
                // sword actor uses the same image index on each outfit layer.
                || (motion.id == "character/swordman/animation/chargecrashexvpbody_body.ani"
                    && avatar.job == 0
                    && avatar.weapon == "light"
                    && avatar.id == "training.light"
                    && image.path.eq_ignore_ascii_case(
                        "character/swordman/equipment/avatar/skin/sm_body0001.img",
                    )))
        {
            let weapon = weapon_draw(avatar.job, &motion.id, frame);
            for layer in &avatar.layers {
                let equipped = layer.kind == WEAPON_LAYER;
                if layer.alpha == 0 || (equipped && weapon == WeaponDraw::Hidden) {
                    continue;
                }
                let mut layer_frame = frame.clone();
                layer_frame.alpha *= layer.alpha as f32 / 255.0;
                if let Some(effect) = layer.effect.as_deref()
                    && !matches!(effect, "" | "NONE")
                {
                    layer_frame.blend =
                        BlendMode::from_graphic_effect(effect).ok_or_else(|| {
                            RenderError::DynamicImage(format!(
                                "avatar layer effect {effect} is not implemented in the CPU preview"
                            ))
                        })?;
                }
                let img = library.render_image_frame_shared(
                    &layer.image,
                    image.index as usize,
                    layer.palette as usize,
                )?;
                let cache_key = premultiply_key(
                    &layer.image,
                    image.index as usize,
                    layer.palette,
                    tint,
                    layer_frame.alpha,
                );
                let mut layer_sampling = sampling;
                if equipped && matches!(sampling.shader, Some(Shader::AvatarOverlay(_))) {
                    layer_sampling.shader = Shader::read(frame);
                }
                output.image(
                    img,
                    &layer_frame,
                    anchor,
                    facing as f32,
                    tint,
                    extra_scale,
                    Some(cache_key),
                    equipped && weapon == WeaponDraw::AboveFeet,
                    layer_sampling,
                );
            }
            continue;
        }
        if image.path.contains('%') {
            return Err(RenderError::DynamicImage(image.path.clone()));
        }
        let img = library.render_image_frame_shared(
            &image.path,
            image.index as usize,
            frame.palette as usize,
        )?;
        let (pixels, key) = image_pixels(
            &img.rgba,
            image,
            frame.palette,
            tint,
            frame.alpha,
            monochrome_red,
        );
        let image = match pixels {
            std::borrow::Cow::Borrowed(_) => img,
            std::borrow::Cow::Owned(rgba) => Arc::new(CanvasImage {
                width: img.width,
                height: img.height,
                frame: img.frame,
                rgba,
            }),
        };
        output.image(
            image,
            frame,
            anchor,
            facing as f32,
            tint,
            extra_scale,
            key,
            false,
            sampling,
        );
    }
    Ok(())
}

fn rx_overlay(motion_id: &str, frame: &FrameScript) -> bool {
    if !matches!(
        motion_id,
        "monster/character/atgunner/rx78_ani/boomeffect.ani"
            | "monster/gunner/robot/rx78_ani/boomeffect.ani"
    ) {
        return false;
    }
    let [image] = frame.images.as_slice() else {
        return false;
    };
    matches!(image.index, 10 | 11)
        && image
            .path
            .eq_ignore_ascii_case("monster/gunner/rx78/rx78.img")
        && frame.events.iter().any(|e| {
            e.tag == "image property: graphic effect"
                && e.args.len() == 4
                && e.args.first().and_then(|v| v.as_str()) == Some("MONOCHROME")
                && e.args.get(1).and_then(|v| v.as_i64()) == Some(255)
                && e.args.get(2).and_then(|v| v.as_i64()) == Some(0)
                && e.args.get(3).and_then(|v| v.as_i64()) == Some(0)
        })
}

fn image_pixels<'a>(
    source: &'a [u8],
    image: &dnf_script::FrameImage,
    palette: u32,
    tint: [f32; 3],
    alpha: f32,
    monochrome_red: bool,
) -> (std::borrow::Cow<'a, [u8]>, Option<ImageKey>) {
    use std::borrow::Cow;
    if !monochrome_red {
        let key = premultiply_key(&image.path, image.index as usize, palette, tint, alpha);
        return (Cow::Borrowed(source), Some(key));
    }
    // MONOCHROME replaces RGB, including black pixels. The body and
    // overlay share one IMG. Do not mutate it or cache a red premultiply
    // under the unmodified image's key, even when both opacities match.
    let mut red = source.to_vec();
    for pixel in red.chunks_exact_mut(4) {
        pixel[..3].copy_from_slice(&[255, 0, 0]);
    }
    (Cow::Owned(red), None)
}

fn media_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
fn draw_image(
    canvas: &mut RgbaCanvas,
    source: &[u8],
    source_width: u32,
    source_height: u32,
    frame: &FrameScript,
    anchor: [f32; 2],
    facing: f32,
    tint: [f32; 3],
    extra_scale: f32,
) {
    draw_image_keyed(
        canvas.into(),
        source,
        source_width,
        source_height,
        frame,
        anchor,
        facing,
        tint,
        extra_scale,
        None,
        None,
        Sampling::default(),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_image_keyed(
    canvas: Surface<'_>,
    source: &[u8],
    source_width: u32,
    source_height: u32,
    frame: &FrameScript,
    anchor: [f32; 2],
    facing: f32,
    tint: [f32; 3],
    extra_scale: f32,
    cache_key: Option<ImageKey>,
    tile: Option<dnf_assets::img::FrameMeta>,
    sampling: Sampling,
) {
    let prepared = Prepared::new(
        source,
        source_width,
        source_height,
        frame,
        tint,
        cache_key,
        sampling.linear(),
    );
    draw_prepared(
        canvas,
        source,
        source_width,
        source_height,
        frame,
        anchor,
        facing,
        tint,
        extra_scale,
        &prepared,
        tile,
        sampling,
    );
}

// The raster rectangle, adjusted origin, and inverse transform are shared by
// the CPU compositor and GPU command builder. All values are local to a band.
struct Raster {
    rect: [u32; 4],
    anchor: [f32; 2],
    offset: [f32; 2],
    reflect: [bool; 2],
    distort: Option<f32>,
    step: [f32; 2],
    row_scale: [f32; 2],
    direct: bool,
}

impl Raster {
    fn point_x(&self, x: u32) -> f32 {
        (x as f32 + 0.5 - self.anchor[0]) * self.step[0]
    }

    fn row(&self, y: u32) -> [f32; 2] {
        let oy = y as f32 + 0.5 - self.anchor[1];
        if self.direct {
            return [self.point_x(self.rect[0]), oy * self.row_scale[1]];
        }
        let ox = self.rect[0] as f32 + 0.5 - self.anchor[0];
        [
            self.step[0] * ox - self.row_scale[0] * oy,
            self.step[1] * ox + self.row_scale[1] * oy,
        ]
    }
}

#[allow(clippy::too_many_arguments)]
fn raster(
    width: u32,
    height: u32,
    frame: &FrameScript,
    anchor: [f32; 2],
    facing: f32,
    extra_scale: f32,
    bounds: (u32, u32, u32, u32),
    tile: Option<dnf_assets::img::FrameMeta>,
    sampling: Sampling,
) -> Option<Raster> {
    let [reflect_x, reflect_y] = sampling.reflection(frame.flip);
    let extra_scale = extra_scale * sampling.draw.object_scale;
    let [gx, gy] = sampling.draw.scale.map(|v| v * extra_scale);
    if gx == 0. || gy == 0. || facing == 0. || !gx.is_finite() || !gy.is_finite() {
        return None;
    }
    let mut anchor = anchor;
    let mut offset = frame.offset;
    if sampling.tile_center
        && let Some(tile) = tile
    {
        let pivot = [
            tile.x as f32 + (tile.width / 2) as f32,
            tile.y as f32 + (tile.height / 2) as f32,
        ];
        anchor[0] += facing * gx * (offset[0] + pivot[0]);
        anchor[1] += gy * (offset[1] + pivot[1]);
        offset = [-pivot[0], -pivot[1]];
    }
    if let Some((pos, adjustment)) = sampling.pivot {
        anchor[0] += facing * gx * pos[0];
        anchor[1] += gy * pos[1];
        offset[0] -= adjustment[0];
        offset[1] -= adjustment[1];
    }
    let sx = frame.scale[0] * gx;
    let sy = frame.scale[1] * gy;
    if sx == 0.0 || sy == 0.0 || facing == 0.0 {
        return None;
    }
    let theta = frame.rotation_rad;
    let (sin, cos) = theta.sin_cos();
    // OP0 = S * R, OP1 = R * S. The instance's outer transform never
    // participates in the swap. Use the same matrix for bounds and sampling.
    let a = facing * sx * cos;
    let b = -gy
        * sin
        * if sampling.scale_first {
            frame.scale[0]
        } else {
            frame.scale[1]
        };
    let c = facing
        * gx
        * sin
        * if sampling.scale_first {
            frame.scale[1]
        } else {
            frame.scale[0]
        };
    let d = sy * cos;
    let forward = |x: f32, y: f32| (anchor[0] + a * x + c * y, anchor[1] + b * x + d * y);
    let (bx0, by0, bx1, by1) = bounds;
    if bx0 >= bx1 || by0 >= by1 {
        return None;
    }
    let linear = sampling.linear();
    let margin = if linear { 0.5 } else { 0. };
    let [left, top] = [
        offset[0] + bx0 as f32 - margin,
        offset[1] + by0 as f32 - margin,
    ];
    // FLIP copies the source before its local pivot. Facing and ANI transforms
    // then apply to the full reflected mesh.
    // The half-texel linear margin cannot create a source pixel on the
    // negative side of the pivot. source_pixel rejects this case too.
    if (reflect_x && (left >= 0. || offset[0] >= 0.))
        || (reflect_y && (top >= 0. || offset[1] >= 0.))
    {
        return None;
    }
    let right = if reflect_x {
        -left
    } else {
        offset[0] + bx1 as f32 + margin
    };
    let bottom = if reflect_y {
        -top
    } else {
        offset[1] + by1 as f32 + margin
    };
    let corners = [
        forward(left, top),
        forward(right, top),
        forward(left, bottom),
        forward(right, bottom),
    ];
    let min_x = corners.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
    let max_x = corners
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max);
    let min_y = corners.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let max_y = corners
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max);
    let x0 = (min_x.floor() as i64 - 1).clamp(0, width as i64) as u32;
    let x1 = (max_x.ceil() as i64 + 1).clamp(0, width as i64) as u32;
    let y0 = (min_y.floor() as i64 - 1).clamp(0, height as i64) as u32;
    let y1 = (max_y.ceil() as i64 + 1).clamp(0, height as i64) as u32;

    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let distort = match sampling.shader {
        Some(Shader::Distort(strength)) => Some(strength * extra_scale),
        _ => None,
    };
    let direct = theta == 0. && !linear && distort.is_none();
    let (step, row_scale) = if direct {
        ([1. / (facing * sx), 0.], [0., 1. / sy])
    } else {
        let det = a * d - b * c;
        if det == 0. || !det.is_finite() {
            return None;
        }
        ([d / det, -b / det], [c / det, a / det])
    };
    Some(Raster {
        rect: [x0, y0, x1, y1],
        anchor,
        offset,
        reflect: [reflect_x, reflect_y],
        distort,
        step,
        row_scale,
        direct,
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_prepared(
    canvas: Surface<'_>,
    source: &[u8],
    source_width: u32,
    source_height: u32,
    frame: &FrameScript,
    anchor: [f32; 2],
    facing: f32,
    tint: [f32; 3],
    extra_scale: f32,
    prepared: &Prepared,
    tile: Option<dnf_assets::img::FrameMeta>,
    sampling: Sampling,
) {
    let Some(raster) = raster(
        canvas.width,
        canvas.height,
        frame,
        anchor,
        facing,
        extra_scale,
        prepared.bounds,
        tile,
        sampling,
    ) else {
        return;
    };
    let [x0, y0, x1, y1] = raster.rect;
    let [reflect_x, reflect_y] = raster.reflect;
    let offset = raster.offset;
    let linear = sampling.linear();
    let premultiplied_source = prepared.premultiplied.as_deref();

    let fast_opaque =
        frame.blend == BlendMode::Normal && frame.alpha == 1.0 && tint == [1.0, 1.0, 1.0];
    // Axis-aligned and rotated point samples use the same blend path. The
    // cached RGB contribution is sufficient only for an opaque destination.
    let draw_texel = |dst: &mut [u8], src_at: usize| {
        let src = &source[src_at..src_at + 4];
        if src[3] == 0 {
            return;
        }
        if dst[3] == 255
            && let Some(pixels) = premultiplied_source
        {
            let pre = &pixels[src_at..src_at + 4];
            if frame.blend == BlendMode::Additive {
                for channel in 0..3 {
                    dst[channel] = dst[channel].saturating_add(pre[channel]);
                }
            } else {
                blend_normal_premultiplied(dst, pre);
            }
        } else {
            blend_pixel(dst, src, frame.alpha, tint, frame.blend, fast_opaque);
        }
    };
    let backdrop = raster
        .distort
        .map(|strength| sampling::Backdrop::capture(&canvas, raster.rect, strength));
    if raster.direct {
        // Axis-aligned sprites are the overwhelmingly common case. Precompute
        // the source pixel index per screen column/row instead of doing an
        // inverse float transform and divisions for every destination pixel.
        let cols: Vec<i32> = (x0..x1)
            .map(|x| {
                let u = raster.point_x(x);
                source_pixel(u, offset[0], source_width, reflect_x)
            })
            .collect();
        let rows: Vec<i32> = (y0..y1)
            .map(|y| {
                let v = raster.row(y)[1];
                source_pixel(v, offset[1], source_height, reflect_y)
            })
            .collect();
        for (row_index, &iy) in rows.iter().enumerate() {
            if iy < 0 {
                continue;
            }
            let y = y0 + row_index as u32;
            let source_row = iy as u32 * source_width;
            for (column_index, &ix) in cols.iter().enumerate() {
                if ix < 0 {
                    continue;
                }
                let x = x0 + column_index as u32;
                let src_at = ((source_row + ix as u32) * 4) as usize;
                let at = ((y * canvas.width + x) * 4) as usize;
                draw_texel(&mut canvas.rgba[at..at + 4], src_at);
            }
        }
        return;
    }

    // Rotated/scaled ALS layers are much more common than the plain actor
    // body. Invert once at the left edge and then advance by a constant
    // vector per pixel; this removes two divisions + trig products per pixel.
    let [step_dx, step_dy] = raster.step;
    for y in y0..y1 {
        let [mut local_x, mut local_y] = raster.row(y);
        for x in x0..x1 {
            let (lx, ly) = (local_x, local_y);
            let ix = source_pixel(local_x, offset[0], source_width, reflect_x);
            let iy = source_pixel(local_y, offset[1], source_height, reflect_y);
            local_x += step_dx;
            local_y += step_dy;
            if ix < 0 || iy < 0 {
                continue;
            }
            let src_at = ((iy as u32 * source_width + ix as u32) * 4) as usize;
            if linear || backdrop.is_some() {
                let pixel = if linear {
                    let u = (if reflect_x { -lx.abs() } else { lx }) - offset[0];
                    let v = (if reflect_y { -ly.abs() } else { ly }) - offset[1];
                    sampling::bilinear(
                        source,
                        source_width,
                        source_height,
                        u,
                        v,
                        backdrop.is_some() || frame.blend == BlendMode::Dodge,
                    )
                } else {
                    std::array::from_fn(|i| source[src_at + i] as f32)
                };
                if pixel[3] > 0. {
                    let at = ((y * canvas.width + x) * 4) as usize;
                    let dst = &mut canvas.rgba[at..at + 4];
                    if let Some(scene) = &backdrop {
                        dst.copy_from_slice(scene.sample(x, y, pixel));
                    } else if frame.blend != BlendMode::Normal {
                        blend_sample(dst, pixel, frame.alpha, tint, frame.blend);
                    } else {
                        let rgba = pixel.map(|v| v.round() as u8);
                        blend_pixel(dst, &rgba, frame.alpha, tint, frame.blend, fast_opaque);
                    }
                }
                continue;
            }
            let at = ((y * canvas.width + x) * 4) as usize;
            draw_texel(&mut canvas.rgba[at..at + 4], src_at);
        }
    }
}

#[inline]
fn source_pixel(local: f32, offset: f32, size: u32, reflect: bool) -> i32 {
    let local = if reflect { -local.abs() } else { local };
    let sample = local - offset;
    if sample >= 0.0 && sample < size as f32 {
        // Non-negative, finite samples truncate to the same pixel as floor.
        let pixel = sample as i32;
        if reflect {
            pixel.min((-offset).ceil() as i32 - 1)
        } else {
            pixel
        }
    } else {
        -1
    }
}

static PREMULT_CACHE: OnceLock<Mutex<HashMap<u64, Arc<Vec<u8>>>>> = OnceLock::new();
static ALPHA_BOUNDS_CACHE: OnceLock<Mutex<HashMap<u64, [u32; 4]>>> = OnceLock::new();

/// Cached frame keys include the IMG name but not the directory of its NPK.
pub fn clear_image_caches() {
    if let Some(cache) = PREMULT_CACHE.get() {
        cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    if let Some(cache) = ALPHA_BOUNDS_CACHE.get() {
        cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

fn cached_alpha_bounds(
    key: u64,
    source: &[u8],
    width: u32,
    height: u32,
    tile: Option<dnf_assets::img::FrameMeta>,
) -> (u32, u32, u32, u32) {
    let cache = ALPHA_BOUNDS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&key)
        .copied()
    {
        return (hit[0], hit[1], hit[2], hit[3]);
    }
    let bounds = visible_rect(source, width, height, tile);
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if cache.len() >= 1024 {
        cache.clear();
    }
    cache.insert(key, bounds);
    (bounds[0], bounds[1], bounds[2], bounds[3])
}

fn visible_rect(
    source: &[u8],
    width: u32,
    height: u32,
    tile: Option<dnf_assets::img::FrameMeta>,
) -> [u32; 4] {
    // Real IMG canvases can be much larger than the decoded tile. Its
    // clipped extent is the only place where nonzero alpha is possible.
    let [x0, y0, x1, y1] = tile.map_or([0, 0, width, height], |t| {
        [
            t.x.max(0) as u32,
            t.y.max(0) as u32,
            t.x.saturating_add_unsigned(t.width)
                .max(0)
                .cast_unsigned()
                .min(width),
            t.y.saturating_add_unsigned(t.height)
                .max(0)
                .cast_unsigned()
                .min(height),
        ]
    });
    let mut bounds = [width, height, 0, 0];
    if x0 >= x1 {
        return bounds;
    }
    for y in y0..y1 {
        let start = ((y * width + x0) * 4) as usize;
        let end = ((y * width + x1) * 4) as usize;
        // Only the first and last covered texel of a row affect the bounds.
        let row = source[start..end].chunks_exact(4);
        if let Some(left) = row.clone().position(|p| p[3] != 0) {
            let right = row.rev().position(|p| p[3] != 0).unwrap();
            bounds[0] = bounds[0].min(x0 + left as u32);
            bounds[1] = bounds[1].min(y);
            bounds[2] = bounds[2].max(x1 - right as u32);
            bounds[3] = y + 1;
        }
    }
    bounds
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ImageKey {
    source: u64,
    premultiplied: u64,
}

fn premultiply_key(path: &str, index: usize, palette: u32, tint: [f32; 3], alpha: f32) -> ImageKey {
    fn mix(hash: &mut u64, bytes: &[u8]) {
        for &byte in bytes {
            *hash ^= byte as u64;
            *hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    let mut hash = 0xcbf29ce484222325u64;
    mix(&mut hash, path.as_bytes());
    mix(&mut hash, &index.to_le_bytes());
    mix(&mut hash, &palette.to_le_bytes());
    // Animated tints change the premultiply, never the source alpha bounds.
    let source = hash;
    for channel in tint {
        mix(&mut hash, &channel.to_bits().to_le_bytes());
    }
    mix(&mut hash, &alpha.to_bits().to_le_bytes());
    ImageKey {
        source,
        premultiplied: hash,
    }
}

fn cached_premultiply_source(key: u64, source: &[u8], tint: [f32; 3], alpha: f32) -> Arc<Vec<u8>> {
    let cache = PREMULT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&key)
        .cloned()
    {
        return hit;
    }
    let value = Arc::new(premultiply_source(source, tint, alpha));
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if cache.len() < 1024 {
        cache.insert(key, value.clone());
    }
    value
}

#[inline]
fn premultiply_source(source: &[u8], tint: [f32; 3], alpha: f32) -> Vec<u8> {
    let mut out = vec![0u8; source.len()];
    for (src, dst) in source.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        if src[3] == 0 {
            continue;
        }
        let a = src[3] as f32;
        for channel in 0..3 {
            dst[channel] = (src[channel] as f32 * tint[channel] * a * alpha / 255.0).round() as u8;
        }
        dst[3] = (a * alpha).round() as u8;
    }
    out
}

#[inline]
fn blend_normal_premultiplied(dst: &mut [u8], premultiplied: &[u8]) {
    // Only called for opaque destinations (the room background).
    let source_alpha = premultiplied[3] as u32;
    if source_alpha == 0 {
        return;
    }
    let inverse = 255 - source_alpha;
    for channel in 0..3 {
        let value = premultiplied[channel] as u32 + (dst[channel] as u32 * inverse + 127) / 255;
        dst[channel] = value.min(255) as u8;
    }
}

#[inline]
fn blend_pixel(
    dst: &mut [u8],
    src: &[u8],
    alpha: f32,
    tint: [f32; 3],
    blend: BlendMode,
    fast_opaque: bool,
) {
    let a = src[3] as u32;
    if a == 0 {
        return;
    }
    if fast_opaque && dst[3] == 255 {
        if a == 255 {
            dst[..4].copy_from_slice(&src[..4]);
            return;
        }
        let inv = 255 - a;
        for channel in 0..3 {
            dst[channel] =
                ((src[channel] as u32 * a + dst[channel] as u32 * inv + 127) / 255) as u8;
        }
        return;
    }
    blend_sample(
        dst,
        std::array::from_fn(|i| src[i] as f32),
        alpha,
        tint,
        blend,
    );
}

#[inline]
fn blend_sample(dst: &mut [u8], src: [f32; 4], alpha: f32, tint: [f32; 3], blend: BlendMode) {
    let src_alpha = src[3] / 255.0 * alpha;
    let color: [f32; 3] = std::array::from_fn(|i| src[i] / 255.0 * tint[i]);
    match blend {
        BlendMode::Normal => {
            let dst_a = dst[3] as f32 / 255.0;
            let out_a = src_alpha + dst_a * (1.0 - src_alpha);
            if out_a > 0.0 {
                for channel in 0..3 {
                    let d = dst[channel] as f32 / 255.0;
                    let out = (color[channel] * src_alpha + d * dst_a * (1.0 - src_alpha)) / out_a;
                    dst[channel] = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                dst[3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
        BlendMode::Additive => {
            // 115us LINEARDODGE: SRC_ALPHA, ONE for both color and alpha.
            for channel in 0..3 {
                dst[channel] =
                    (dst[channel] as f32 + color[channel] * src_alpha * 255.).round() as u8;
            }
            dst[3] = (dst[3] as f32 + src_alpha * src_alpha * 255.).round() as u8;
        }
        BlendMode::Dodge => {
            // 115us DODGE: DEST_COLOR, SRC_ALPHA. Alpha uses ONE, INV_SRC_ALPHA.
            for channel in 0..3 {
                dst[channel] = (dst[channel] as f32 * (color[channel] + src_alpha)).round() as u8;
            }
            dst[3] = (dst[3] as f32 + (255 - dst[3]) as f32 * src_alpha).round() as u8;
        }
    }
}

pub fn write_png(path: &Path, canvas: &RgbaCanvas) -> Result<(), RenderError> {
    let file = std::fs::File::create(path).map_err(|source| RenderError::Create {
        path: path.to_path_buf(),
        source,
    })?;
    let mut encoder = png::Encoder::new(file, canvas.width, canvas.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|source| RenderError::Png {
        path: path.to_path_buf(),
        source,
    })?;
    writer
        .write_image_data(&canvas.rgba)
        .map_err(|source| RenderError::Png {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(())
}

fn blend_solid_pixel(canvas: &mut RgbaCanvas, x: u32, y: u32, color: [u8; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let alpha = alpha.min(1.0);
    let at = ((y * canvas.width + x) * 4) as usize;
    let dst = &mut canvas.rgba[at..at + 4];
    let inverse = 1.0 - alpha;
    for channel in 0..3 {
        dst[channel] = (dst[channel] as f32 * inverse + color[channel] as f32 * alpha)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    dst[3] = dst[3].max((alpha * 255.0).round() as u8);
}

/// Procedural golden hit flash from the old stage's `hitBurst`: a radial
/// orange glow plus 13 alternating rays, fading linearly over 190 ms.
/// `center` is the target impact point (canvas pixels), `scale` converts the
/// old 1152-wide logical layout to this canvas (1700/1152 for the lab).
pub fn draw_hit_burst(canvas: &mut RgbaCanvas, center: [f32; 2], struck_ms: f32, scale: f32) {
    visit_hit_burst(
        canvas.width,
        canvas.height,
        center,
        struck_ms,
        scale,
        |x, y, color, alpha| {
            blend_solid_pixel(canvas, x, y, color, alpha);
        },
    );
}

/// Visit the glow and rays in draw order. Pixels touched more than once
/// require successive blends, including rounding after each contribution.
/// Returns the number of glow pixels before the first ray.
pub fn visit_hit_burst(
    width: u32,
    height: u32,
    center: [f32; 2],
    struck_ms: f32,
    scale: f32,
    mut pixel: impl FnMut(u32, u32, [u8; 3], f32),
) -> usize {
    if !(struck_ms >= 0.0 && struck_ms < 190.0) || scale <= 0.0 {
        return 0;
    }
    let fade = 1.0 - struck_ms / 190.0;
    let angle = 0.089 * (1.0 - struck_ms / 230.0) * (struck_ms * 0.054).sin();
    let (sin, cos) = angle.sin_cos();
    let radius = 74.0 * scale;
    let local = [0.0_f32, -67.0 * scale];
    let glow_x = center[0] + cos * local[0] - sin * local[1];
    let glow_y = center[1] + sin * local[0] + cos * local[1];
    let x0 = ((glow_x - radius).floor() as i64).max(0) as u32;
    let x1 = ((glow_x + radius).ceil() as u32).min(width);
    let y0 = ((glow_y - radius).floor() as i64).max(0) as u32;
    let y1 = ((glow_y + radius).ceil() as u32).min(height);
    let mut glow_pixels = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - glow_x;
            let dy = y as f32 + 0.5 - glow_y;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance < radius {
                let alpha = 0.59 * fade * (1.0 - distance / radius);
                pixel(x, y, [255, 174, 64], alpha);
                glow_pixels += 1;
            }
        }
    }

    let tau = std::f32::consts::TAU;
    for i in 0..13 {
        let theta = i as f32 * tau / 13.0;
        let r = scale * (26.0 + struck_ms * 0.25 * (1.0 + 0.2 * (i as f32 * 3.0).sin()));
        let start_local = [theta.cos() * r, -67.0 * scale + theta.sin() * r];
        let end_local = [
            theta.cos() * (r + 11.0 * scale),
            -67.0 * scale + theta.sin() * (r + 11.0 * scale),
        ];
        let transform = |point: [f32; 2]| {
            [
                center[0] + cos * point[0] - sin * point[1],
                center[1] + sin * point[0] + cos * point[1],
            ]
        };
        let a = transform(start_local);
        let b = transform(end_local);
        let color = if i % 2 == 0 {
            [255, 244, 183]
        } else {
            [255, 186, 87]
        };
        let half_width = scale;
        let x0 = ((a[0].min(b[0]) - half_width - 1.0).floor() as i64).max(0) as u32;
        let x1 = ((a[0].max(b[0]) + half_width + 1.0).ceil() as u32).min(width);
        let y0 = ((a[1].min(b[1]) - half_width - 1.0).floor() as i64).max(0) as u32;
        let y1 = ((a[1].max(b[1]) + half_width + 1.0).ceil() as u32).min(height);
        let ab = [b[0] - a[0], b[1] - a[1]];
        let length_squared = ab[0] * ab[0] + ab[1] * ab[1];
        for y in y0..y1 {
            for x in x0..x1 {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let t = if length_squared > 0.0 {
                    (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / length_squared)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dx = p[0] - (a[0] + ab[0] * t);
                let dy = p[1] - (a[1] + ab[1] * t);
                if dx * dx + dy * dy <= half_width * half_width {
                    pixel(x, y, color, fade);
                }
            }
        }
    }
    glow_pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn parallel_rows_match_independent_chunk_origins_and_layer_order() {
        use dnf_assets::img::FrameMeta;
        use dnf_script::FlipMode;

        let (width, height) = (39, 47);
        let pixels = (0..width * height)
            .flat_map(|n| {
                let alpha = [0, 1, 60, 137, 254, 255][n as usize % 6];
                [n as u8, (n * 3) as u8, (n * 11) as u8, alpha]
            })
            .collect();
        let image = Arc::new(CanvasImage {
            width,
            height,
            rgba: pixels,
            frame: FrameMeta {
                width,
                height,
                x: -3,
                y: 2,
                canvas_width: width,
                canvas_height: height,
                format: 0,
                compress: 0,
            },
        });
        let mut layers = Vec::new();
        for i in 0..27 {
            let frame = FrameScript {
                scale: [1.7, 2.1],
                alpha: [1., 0.49, 0.073][i % 3],
                blend: [BlendMode::Normal, BlendMode::Additive, BlendMode::Dodge][i / 3 % 3],
                rotation_rad: [0., 0.31, -0.5, PI / 2.][i % 4],
                flip: [FlipMode::Horizontal, FlipMode::Both, FlipMode::None][i % 3],
                offset: [-21.5, -28.],
                ..Default::default()
            };
            Output::Batch(&mut layers).image(
                image.clone(),
                &frame,
                [47.49999, [63.99999, 128.25, 200.125][i % 3]],
                [1., -1.][i % 2],
                [[1.; 3], [1., 0.1, 0.8]][i % 2],
                1.59375,
                None,
                false,
                Sampling::default(),
            );
        }
        // Reproduce the old independent row buffers, including the partial
        // last chunk. Each row group computes fresh, uncached source pixels.
        let mut base = RgbaCanvas::new(95, 201, [10, 30, 130, 255]);
        for alpha in base.rgba.iter_mut().skip(3).step_by(12) {
            *alpha = 94;
        }
        let mut expected = base.clone();
        let pitch = base.width as usize * 4;
        for (index, rows) in expected.rgba.chunks_mut(64 * pitch).enumerate() {
            let mut chunk = RgbaCanvas {
                width: base.width,
                height: (rows.len() / pitch) as u32,
                rgba: rows.to_vec(),
            };
            for l in &layers {
                draw_image_keyed(
                    (&mut chunk).into(),
                    &l.image.rgba,
                    width,
                    height,
                    &l.frame,
                    [l.anchor[0], l.anchor[1] - (index * 64) as f32],
                    l.facing,
                    l.tint,
                    l.scale,
                    None,
                    Some(l.image.frame),
                    l.sampling,
                );
            }
            rows.copy_from_slice(&chunk.rgba);
        }
        assert!(base.rgba != expected.rgba);
        for workers in [4, 1, 2, 8] {
            let mut actual = base.clone();
            draw_layers_parallel(&mut actual, &layers, workers);
            assert!(actual.rgba == expected.rgba, "workers = {workers}");
            assert!(layers.iter().all(|layer| layer.prepared.get().is_some()));
        }
    }

    #[test]
    fn source_index_matches_floor_at_fractional_and_reflected_edges() {
        for reflect in [false, true] {
            for offset in [-37.5_f32, -8., -0.4, 0., 2.3] {
                for edge in 0..=39 {
                    let bound = offset + edge as f32;
                    for p in [bound.next_down(), bound, bound.next_up(), -bound, f32::NAN] {
                        let sample = (if reflect { -p.abs() } else { p }) - offset;
                        let expected = if !(0.0..39.).contains(&sample) {
                            -1
                        } else if reflect {
                            (sample.floor() as i32).min((-offset).ceil() as i32 - 1)
                        } else {
                            sample.floor() as i32
                        };
                        assert_eq!(source_pixel(p, offset, 39, reflect), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn palettes_have_independent_alpha_bounds_and_premultiplied_pixels() {
        let key = |palette| premultiply_key("outfit.img", 1, palette, [1.; 3], 1.);
        assert_ne!(key(0).source, key(11).source);
        assert_ne!(key(0).premultiplied, key(11).premultiplied);
    }

    #[test]
    fn rx_mask_preserves_coverage_and_never_uses_the_body_cache_key() {
        let image = dnf_script::FrameImage {
            path: "Monster/Gunner/RX78/rx78.img".into(),
            index: 10,
        };
        let rgba = [0, 0, 0, 255, 2, 3, 4, 77, 0, 0, 0, 0];
        let sample = |red| image_pixels(&rgba, &image, 0, [1.; 3], 100. / 255., red);
        let (body, key) = sample(false);
        let (mask, masked_key) = sample(true);
        assert_eq!(masked_key, None);
        assert_eq!(
            key,
            Some(premultiply_key(&image.path, 10, 0, [1.; 3], 100. / 255.))
        );
        assert_eq!(body.as_ptr(), rgba.as_ptr());
        assert_eq!(mask.as_ref(), [255, 0, 0, 255, 255, 0, 0, 77, 255, 0, 0, 0]);
        assert_eq!(sample(false), (body, key));
    }

    #[test]
    fn rx_mask_requires_the_declared_red_child_and_exact_image() {
        use dnf_script::{FrameImage, Value, ast::NumberValue, model::EventScript};
        let n = |value: u8| {
            Value::Number(NumberValue {
                raw: value.to_string(),
                value: value.into(),
                unit: None,
            })
        };
        let mut frame = FrameScript {
            images: vec![FrameImage {
                path: "Monster/Gunner/RX78/rx78.img".into(),
                index: 10,
            }],
            events: vec![EventScript {
                tag: "image property: graphic effect".into(),
                args: vec![Value::String("MONOCHROME".into()), n(255), n(0), n(0)],
                fields: vec![],
            }],
            ..Default::default()
        };
        let male = "monster/gunner/robot/rx78_ani/boomeffect.ani";
        let female = "monster/character/atgunner/rx78_ani/boomeffect.ani";
        assert!(rx_overlay(male, &frame));
        assert!(rx_overlay(female, &frame));
        assert!(!rx_overlay(
            "monster/gunner/robot/rx78_ani/boom.ani",
            &frame
        ));
        frame.images[0].index = 9;
        assert!(!rx_overlay(male, &frame));
        frame.images[0].index = 11;
        assert!(rx_overlay(male, &frame));
        frame.events[0].args[2] = n(255);
        assert!(!rx_overlay(male, &frame));
        frame.events.clear();
        assert!(!rx_overlay(female, &frame));
    }

    #[test]
    fn source_over_compositing_uses_straight_rgba() {
        let mut canvas = RgbaCanvas::new(2, 2, [0, 0, 0, 0]);
        let frame = FrameScript {
            index: 0,
            duration_ms: 10.0,
            scale: [1.0, 1.0],
            alpha: 1.0,
            ..Default::default()
        };
        let src = [
            255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        draw_image(
            &mut canvas,
            &src,
            2,
            2,
            &frame,
            [0.0, 0.0],
            1.0,
            [1.0; 3],
            1.0,
        );
        assert_eq!(&canvas.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&canvas.rgba[4..8], &[0, 255, 0, 255]);
    }

    #[test]
    fn ani_flip_reflects_only_the_source_before_the_pivot() {
        use dnf_script::FlipMode;
        let source: Vec<u8> = (1..=12).flat_map(|red| [red, 0, 0, 255]).collect();
        let render = |flip, facing, offset| {
            let mut canvas = RgbaCanvas::new(4, 3, [0; 4]);
            let frame = FrameScript {
                offset,
                flip,
                scale: [1.; 2],
                alpha: 1.,
                ..Default::default()
            };
            draw_image(
                &mut canvas,
                &source,
                4,
                3,
                &frame,
                [2., 1.],
                facing,
                [1.; 3],
                1.,
            );
            canvas
                .rgba
                .chunks_exact(4)
                .map(|pixel| pixel[0])
                .collect::<Vec<_>>()
        };
        assert_eq!(
            render(FlipMode::Horizontal, 1., [-2., -1.]),
            [1, 2, 2, 1, 5, 6, 6, 5, 9, 10, 10, 9]
        );
        assert_eq!(
            render(FlipMode::Both, 1., [-2., -1.]),
            [1, 2, 2, 1, 1, 2, 2, 1, 0, 0, 0, 0]
        );
        assert_eq!(
            render(FlipMode::Vertical, -1., [-2., -1.]),
            [4, 3, 2, 1, 4, 3, 2, 1, 0, 0, 0, 0]
        );
        assert_eq!(render(FlipMode::Horizontal, 1., [1., -1.]), [0; 12]);
    }

    #[test]
    fn rotation_about_anchor_matches_inverse_sample() {
        let mut canvas = RgbaCanvas::new(8, 8, [0, 0, 0, 0]);
        let frame = FrameScript {
            index: 0,
            duration_ms: 10.0,
            scale: [1.0, 1.0],
            alpha: 1.0,
            rotation_rad: PI / 2.0,
            ..Default::default()
        };
        let src = [255u8, 0, 0, 255];
        draw_image(
            &mut canvas,
            &src,
            1,
            1,
            &frame,
            [4.0, 4.0],
            1.0,
            [1.0; 3],
            1.0,
        );
        let lit: Vec<_> = canvas.rgba.chunks_exact(4).filter(|p| p[3] > 0).collect();
        assert_eq!(lit.len(), 1);
    }

    #[test]
    fn axis_aligned_fast_path_matches_integer_source_over() {
        let mut canvas = RgbaCanvas::new(1, 1, [10, 20, 30, 255]);
        let frame = FrameScript {
            scale: [1.0, 1.0],
            alpha: 1.0,
            ..Default::default()
        };
        let src = [200u8, 100, 50, 128];
        draw_image(
            &mut canvas,
            &src,
            1,
            1,
            &frame,
            [0.0, 0.0],
            1.0,
            [1.0; 3],
            1.0,
        );
        assert_eq!(
            canvas.rgba,
            vec![
                ((200 * 128 + 10 * 127 + 127) / 255) as u8,
                ((100 * 128 + 20 * 127 + 127) / 255) as u8,
                ((50 * 128 + 30 * 127 + 127) / 255) as u8,
                255
            ]
        );
    }

    #[test]
    fn dodge_modes_use_distinct_color_and_alpha_factors() {
        // Tint and opacity yield straight RGBA (102, 170, 0, 85).
        for (blend, rgb, alpha) in [
            (BlendMode::Dodge, [44, 90, 70], 119),
            (BlendMode::Additive, [94, 147, 210], 79),
        ] {
            let mut wash = RgbaCanvas::new(1, 1, [60, 90, 210, 255]);
            wash.wash([102, 170, 0, 85], blend);
            assert_eq!(wash.rgba[..3], rgb);
            for rotation_rad in [0., 0.25] {
                let frame = FrameScript {
                    scale: [1.; 2],
                    alpha: 0.5,
                    blend,
                    rotation_rad,
                    ..Default::default()
                };
                for (background, expected) in [(255, 255), (51, alpha)] {
                    let mut canvas = RgbaCanvas::new(1, 1, [60, 90, 210, background]);
                    draw_image(
                        &mut canvas,
                        &[204, 170, 0, 170],
                        1,
                        1,
                        &frame,
                        [0.; 2],
                        1.,
                        [0.5, 1., 1.],
                        1.,
                    );
                    assert_eq!(canvas.rgba[..3], rgb);
                    assert_eq!(canvas.rgba[3], expected);
                }
            }
        }
    }

    #[test]
    fn axis_aligned_fast_path_preserves_additive_blend() {
        let mut canvas = RgbaCanvas::new(1, 1, [10, 20, 30, 255]);
        let frame = FrameScript {
            scale: [1.0, 1.0],
            alpha: 1.0,
            blend: BlendMode::Additive,
            ..Default::default()
        };
        draw_image(
            &mut canvas,
            &[100u8, 50, 25, 128],
            1,
            1,
            &frame,
            [0.0, 0.0],
            1.0,
            [1.0; 3],
            1.0,
        );
        assert!(canvas.rgba[0] > 10);
        assert!(canvas.rgba[1] > 20);
        assert!(canvas.rgba[2] > 30);
        assert_eq!(canvas.rgba[3], 255);
    }

    #[test]
    fn additive_integer_fast_path_rounds_alpha_contributions() {
        let mut canvas = RgbaCanvas::new(1, 1, [10, 20, 30, 255]);
        let frame = FrameScript {
            scale: [1.0, 1.0],
            alpha: 1.0,
            blend: BlendMode::Additive,
            ..Default::default()
        };
        draw_image(
            &mut canvas,
            &[100u8, 50, 25, 128],
            1,
            1,
            &frame,
            [0.0, 0.0],
            1.0,
            [1.0; 3],
            1.0,
        );
        assert_eq!(canvas.rgba, [60, 45, 43, 255]);
    }

    #[test]
    fn hit_burst_has_one_writer_per_pixel_in_each_pass() {
        for center in [[128., 160.], [15., 46.], [-200., -200.]] {
            for age in [0., 45., 136., 189.] {
                let mut pixels = Vec::new();
                let split = visit_hit_burst(256, 256, center, age, 1.59375, |x, y, _, _| {
                    assert!(x < 256 && y < 256);
                    pixels.push((x, y));
                });
                for pass in [&pixels[..split], &pixels[split..]] {
                    let unique = pass.iter().collect::<std::collections::HashSet<_>>();
                    assert_eq!(unique.len(), pass.len());
                }
            }
        }
    }

    #[test]
    fn hit_burst_draws_until_the_190ms_limit() {
        let mut canvas = RgbaCanvas::new(256, 256, [10, 20, 30, 255]);
        let before = canvas.rgba.clone();
        draw_hit_burst(&mut canvas, [128.0, 128.0], 0.0, 1.0);
        assert_ne!(canvas.rgba, before);
        let after = canvas.rgba.clone();
        draw_hit_burst(&mut canvas, [128.0, 128.0], 190.0, 1.0);
        assert_eq!(canvas.rgba, after);
    }

    #[test]
    fn alpha_bounds_cache_path_matches_full_draw_image_bytes() {
        let mut source = vec![0u8; 16 * 16 * 4];
        for y in 4..12u32 {
            for x in 3..13u32 {
                let at = ((y * 16 + x) * 4) as usize;
                source[at..at + 4].copy_from_slice(&[200, 60, 20, (30 + x * 10) as u8]);
            }
        }
        let frame = FrameScript {
            scale: [1.2, 0.8],
            alpha: 0.8,
            blend: BlendMode::Additive,
            rotation_rad: 0.3,
            offset: [1.0, 2.0],
            ..Default::default()
        };
        let mut plain = RgbaCanvas::new(64, 64, [10, 20, 30, 255]);
        let mut keyed = plain.clone();
        draw_image(
            &mut plain,
            &source,
            16,
            16,
            &frame,
            [32.0, 30.0],
            1.0,
            [1.0, 0.8, 0.7],
            1.0,
        );
        draw_image_keyed(
            (&mut keyed).into(),
            &source,
            16,
            16,
            &frame,
            [32.0, 30.0],
            1.0,
            [1.0, 0.8, 0.7],
            1.0,
            Some(premultiply_key("test.img", 0, 0, [1., 0.8, 0.7], 0.8)),
            None,
            Sampling::default(),
        );
        assert_eq!(plain.rgba, keyed.rgba);
    }
}
