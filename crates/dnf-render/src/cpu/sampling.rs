//! ANI image geometry is local to the sprite. Track scaling and facing
//! surround that transform, independent of the image's OPERATION setting.
use super::{Shader, Surface};
use crate::DrawOptions;
use dnf_assets::img::{FMT_ARGB1555, FMT_DXT1};
use dnf_script::{BlendMode, FlipMode, FrameScript, MotionScript, Value};

#[derive(Clone, Copy, Default)]
enum Filter {
    #[default]
    Auto,
    Point,
    Linear,
}

impl Filter {
    fn read(frame: &FrameScript) -> Self {
        let mode = frame
            .events
            .iter()
            .find_map(|event| match event.tag.as_str() {
                "image property: texture sampler" | "image property: tex sampler" => {
                    event.args.first()?.as_str()
                }
                _ => None,
            });
        match mode {
            Some("POINT") => Self::Point,
            Some("LINEAR") => Self::Linear,
            _ => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Sampling {
    pub draw: DrawOptions,
    pub shader: Option<Shader>,
    filter: Filter,
    pub scale_first: bool,
    pub tile_center: bool,
    pub pivot: Option<([f32; 2], [f32; 2])>,
}

impl Sampling {
    pub fn read(motion: &MotionScript, frame: &FrameScript, draw: DrawOptions) -> Self {
        // The importer writes clip-wide attributes on F0, including when
        // that frame has no image or has a zero delay.
        let header = motion.frames.first().unwrap_or(frame);
        let enabled = |f: &FrameScript, name: &str| {
            f.events
                .iter()
                .any(|e| e.tag == name && e.args.first().and_then(Value::as_f64) == Some(1.))
        };
        let pivot = frame.events.iter().find_map(|e| {
            if e.tag != "interpolation center pos"
                || !enabled(frame, "interpolation")
                || frame.scale.contains(&0.)
            {
                return None;
            }
            let pos = [
                e.args.first()?.as_f64()? as f32,
                -e.args.get(1)?.as_f64()? as f32,
            ];
            // Resolve against the starting rate, never the tweened rate.
            let offset = std::array::from_fn(|i| (pos[i] / frame.scale[i]).trunc());
            Some((pos, offset))
        });
        Self {
            draw,
            shader: if draw.spectrum.is_some() {
                draw.shader
            } else {
                draw.shader.or_else(|| Shader::read(frame))
            },
            filter: Filter::read(frame),
            scale_first: enabled(header, "operation"),
            tile_center: enabled(header, "coord"),
            pivot,
        }
    }

    /// 115us resolves sampler 3 at submission. Linked IMG frames have already
    /// been resolved here, as have per-layer alpha and blend overrides.
    pub fn resolve(mut self, frame: &FrameScript, format: i32, clipped: bool) -> Self {
        if matches!(self.filter, Filter::Auto) {
            // The client checks the two local axes before the room projection.
            // Mirroring at unit size and rotation alone leave them unscaled.
            let scaled = (0..2).any(|i| {
                let s = (frame.scale[i] * self.draw.scale[i] * self.draw.object_scale).abs();
                (s - 1.).abs() > s * f32::EPSILON
            });
            // Native IMG format mask 0x844000 (14, 18, 23).
            self.filter = if matches!(format, FMT_ARGB1555 | FMT_DXT1 | 0x17)
                && frame.blend == BlendMode::Normal
                && frame.alpha >= 1.
                && !clipped
                && !scaled
            {
                Filter::Point
            } else {
                Filter::Linear
            };
        }
        self
    }

    pub fn linear(self) -> bool {
        matches!(self.filter, Filter::Linear)
    }

    pub fn reflection(self, flip: FlipMode) -> [bool; 2] {
        match flip {
            FlipMode::None => self.draw.flip,
            FlipMode::Horizontal => [true, false],
            FlipMode::Vertical => [false, true],
            FlipMode::Both => [true, true],
        }
    }
}

/// DODGE and displacement maps use RGB independently of source alpha.
/// Ordinary textures interpolate in premultiplied RGBA.
#[inline]
pub(super) fn bilinear(pixels: &[u8], w: u32, h: u32, x: f32, y: f32, straight: bool) -> [f32; 4] {
    let u = (x - 0.5).clamp(0., (w - 1) as f32);
    let v = (y - 0.5).clamp(0., (h - 1) as f32);
    let (i, j) = (u as u32, v as u32);
    let (p, q) = (u - i as f32, v - j as f32);
    let (right, below) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
    let mut out = [0.; 4];
    for (x, y, weight) in [
        (i, j, (1. - p) * (1. - q)),
        (right, j, p * (1. - q)),
        (i, below, (1. - p) * q),
        (right, below, p * q),
    ] {
        let at = (y as usize * w as usize + x as usize) * 4;
        let alpha = weight * pixels[at + 3] as f32;
        let factor = if straight { weight } else { alpha };
        for channel in 0..3 {
            out[channel] += factor * pixels[at + channel] as f32;
        }
        out[3] += alpha;
    }
    if !straight && out[3] != 0. {
        let alpha = out[3];
        for c in &mut out[..3] {
            *c /= alpha;
        }
    }
    out
}

pub(super) struct Backdrop {
    rgba: Vec<u8>,
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    strength: f32,
}

impl Backdrop {
    pub fn capture(canvas: &Surface<'_>, rect: [u32; 4], strength: f32) -> Self {
        let [x0, y0, x1, y1] = rect;
        let pad = strength.abs().ceil() as u32;
        let left = x0.saturating_sub(pad);
        let top = y0.saturating_sub(pad);
        let width = x1.saturating_add(pad).min(canvas.width) - left;
        let height = y1.saturating_add(pad).min(canvas.height) - top;
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in top..top + height {
            let at = ((y * canvas.width + left) * 4) as usize;
            rgba.extend_from_slice(&canvas.rgba[at..at + width as usize * 4]);
        }
        Self {
            rgba,
            left,
            top,
            width,
            height,
            strength,
        }
    }

    pub fn sample(&self, x: u32, y: u32, map: [f32; 4]) -> &[u8] {
        let factor = self.strength * map[3] / 255.;
        let shift = |p: u32, channel: f32, size: u32| {
            ((p as f32 + 0.5 + (channel * (2. / 255.) - 1.) * factor) as u32).min(size - 1)
        };
        let u = shift(x - self.left, map[0], self.width);
        let v = shift(y - self.top, map[1], self.height);
        let at = ((v * self.width + u) * 4) as usize;
        &self.rgba[at..at + 4]
    }
}
