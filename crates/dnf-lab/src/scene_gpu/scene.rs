//! A detached frame. No references into the simulation survive its next tick.
use std::sync::Arc;

use dnf_assets::{img::CanvasImage, library::ResourceLibrary};
use dnf_render::{
    RenderError, RgbaCanvas, SceneSprite,
    cpu::{plan, visit_hit_burst},
};
use dnf_script::BlendMode;

// Matching definitions live next to the compute entry point in composite.wgsl.
pub(super) const ROOM: u32 = 0;
const BLACK: u32 = 1;
const WASH: u32 = 2;
const PARTICLES: u32 = 3;
const SPRITE: u32 = 4;
const LINEAR: u32 = 4;
const FLIP_X: u32 = 8;
const FLIP_Y: u32 = 16;
pub(super) const DISTORT: u32 = 32;
const BLOCK: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Zeroable, bytemuck::Pod)]
pub(super) struct Params {
    pub rect: [u32; 4],
    pub kind: u32,
    pub flags: u32,
    pub start: u32,
    pub columns: u32,
    pub transform: [f32; 4],
    pub color: [f32; 4],
    pub width: u32,
    pub bottom: u32,
    pub strength: f32,
    pub zero: u32,
    pub source_size: [u32; 2],
    pub crop_origin: [u32; 2],
}

pub(super) struct Draw {
    pub params: Params,
    pub source: Option<(Arc<CanvasImage>, [u32; 4])>,
}

pub(crate) struct Scene {
    size: [u32; 2],
    pub(super) sheet: Arc<RgbaCanvas>,
    pub(super) draws: Vec<Draw>,
    pub(super) data: Vec<u32>,
}

fn mode(blend: BlendMode) -> u32 {
    match blend {
        BlendMode::Normal => 0,
        BlendMode::Additive => 1,
        BlendMode::Dodge => 2,
    }
}

impl Scene {
    pub(crate) fn new(
        size: [u32; 2],
        sheet: Arc<RgbaCanvas>,
        x: u32,
        y: i32,
        floor: u32,
        black: bool,
    ) -> Self {
        let mut scene = Self {
            size,
            sheet,
            draws: Vec::with_capacity(40),
            data: Vec::new(),
        };
        scene.push(
            Params {
                kind: if black { BLACK } else { ROOM },
                start: x,
                columns: y as u32,
                bottom: floor,
                ..Default::default()
            },
            None,
        );
        scene
    }

    fn push(&mut self, mut params: Params, source: Option<(Arc<CanvasImage>, [u32; 4])>) {
        if params.rect == [0; 4] {
            params.rect = [0, 0, self.size[0], self.size[1]];
        }
        params.width = self.size[0];
        self.draws.push(Draw { params, source });
    }

    pub(crate) fn wash(&mut self, color: [u8; 4], blend: BlendMode) {
        if color[3] != 0 {
            self.push(
                Params {
                    kind: WASH,
                    flags: mode(blend),
                    start: u32::from_le_bytes(color),
                    ..Default::default()
                },
                None,
            );
        }
    }

    pub(crate) fn sprites(
        &mut self,
        lib: &ResourceLibrary,
        sprites: &[SceneSprite<'_>],
        rx: &[usize],
    ) -> Result<(), RenderError> {
        if sprites.is_empty() {
            return Ok(());
        }
        for layer in plan::sprites(lib, sprites, rx, self.size[0], self.size[1])? {
            let [sx, sy] = layer.step;
            let [ox, oy] = layer.offset;
            let [r, g, b] = layer.tint;
            let [x0, _, x1, _] = layer.rect;
            let start = self.data.len() as u32;
            let mut columns = 0;
            if layer.columns.is_empty() {
                // For rotated layers keep the original recurrence, including
                // rounding after every add. Seed short runs in parallel across
                // rows to avoid a GPU thread walking the entire line per pixel.
                rotation_seeds(&mut self.data, &layer.rows, layer.step, (x1 - x0) as usize);
            } else {
                self.data
                    .extend(layer.rows.iter().map(|row| row[1].to_bits()));
                columns = self.data.len() as u32;
                self.data
                    .extend_from_slice(bytemuck::cast_slice(&layer.columns));
            }
            let flags = mode(layer.blend)
                | if layer.linear { LINEAR } else { 0 }
                | if layer.reflect[0] { FLIP_X } else { 0 }
                | if layer.reflect[1] { FLIP_Y } else { 0 }
                | if layer.distort.is_some() { DISTORT } else { 0 };
            self.push(
                Params {
                    rect: layer.rect,
                    kind: SPRITE,
                    flags,
                    start,
                    columns,
                    transform: [ox, oy, sx, sy],
                    color: [r, g, b, layer.alpha],
                    bottom: layer.backdrop_bottom,
                    strength: layer.distort.unwrap_or_default(),
                    source_size: [layer.image.width, layer.image.height],
                    crop_origin: [layer.crop[0], layer.crop[1]],
                    ..Default::default()
                },
                Some((layer.image, layer.crop)),
            );
        }
        Ok(())
    }

    pub(crate) fn burst(&mut self, center: [f32; 2], age: f32, scale: f32) {
        // The radial glow and the 13 disjoint rays can overlap each other.
        // Issue two ordered dispatches, so each pass has one writer per pixel.
        let glow = self.data.len();
        let glow_pixels = visit_hit_burst(
            self.size[0],
            self.size[1],
            center,
            age,
            scale,
            |x, y, [r, g, b], alpha| {
                self.data.extend([
                    x | (y << 16),
                    u32::from_le_bytes([r, g, b, 0]),
                    alpha.to_bits(),
                ]);
            },
        );
        let end = self.data.len();
        let split = glow + glow_pixels * 3;
        for (a, b) in [(glow, split), (split, end)] {
            if a == b {
                continue;
            }
            let n = ((b - a) / 3) as u32;
            self.push(
                Params {
                    kind: PARTICLES,
                    rect: [0, 0, 256, n.div_ceil(256)],
                    start: a as u32,
                    columns: n,
                    ..Default::default()
                },
                None,
            );
        }
    }

    // Stay within the WebGPU default device limits, including pathological
    // local assets. Outliers use the original compositor for the whole frame.
    pub(crate) fn supported(&self) -> bool {
        self.data.len() <= 16 * 1024 * 1024
            && self.draws.len() <= 65536
            && self.sheet.width <= 8192
            && self.sheet.height <= 8192
            && self
                .draws
                .iter()
                .filter_map(|d| d.source.as_ref())
                .all(|(s, _)| s.width <= 8192 && s.height <= 8192)
    }
}

fn rotation_seeds(data: &mut Vec<u32>, rows: &[[f32; 2]], step: [f32; 2], width: usize) {
    let blocks = width.div_ceil(BLOCK);
    let base = data.len();
    data.resize(base + blocks * rows.len() * 2, 0);
    for (index, group) in rows.chunks(8).enumerate() {
        let mut points = [[0.; 2]; 8];
        points[..group.len()].copy_from_slice(group);
        for block in 0..blocks {
            let at = base + (block * rows.len() + index * 8) * 2;
            data[at..at + group.len() * 2]
                .copy_from_slice(bytemuck::cast_slice(&points[..group.len()]));
            if block + 1 == blocks {
                break;
            }
            for _ in 0..BLOCK {
                for point in &mut points {
                    point[0] += step[0];
                    point[1] += step[1];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_blocks_match_per_pixel_addition_including_partial_blocks() {
        let rows = (0..19)
            .map(|i| [i as f32 * 1.137, -17.91])
            .collect::<Vec<_>>();
        let step = [-0.98765, 0.172];
        let mut data = vec![17, 31];
        rotation_seeds(&mut data, &rows, step, 131);
        for (y, &origin) in rows.iter().enumerate() {
            let mut point = origin;
            for x in 0..131 {
                if x % BLOCK == 0 {
                    let at = 2 + 2 * ((x / BLOCK) * rows.len() + y);
                    assert_eq!(data[at..at + 2], point.map(f32::to_bits));
                }
                point[0] += step[0];
                point[1] += step[1];
            }
        }
    }
}
