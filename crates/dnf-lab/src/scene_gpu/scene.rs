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
const MONOCHROME: u32 = 5;
const OVERLAY: u32 = 6;
const HSL: u32 = 7;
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
    // Floor height, distortion lower boundary, packed color or HSL table offset.
    pub payload: u32,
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

// The upload crop includes one transparent neighbor for straight bilinear
// sampling. Trim only outside that apron and keep every original f32 sample.
fn covered(
    mut coordinates: impl DoubleEndedIterator<Item = f32> + ExactSizeIterator + Clone,
    offset: f32,
    reflect: bool,
    lo: u32,
    hi: u32,
) -> Option<std::ops::Range<usize>> {
    let visible = |v: f32| {
        let uv = (if reflect { -v.abs() } else { v }) - offset;
        uv >= lo as f32 && uv <= hi as f32
    };
    Some(coordinates.clone().position(visible)?..coordinates.rposition(visible)? + 1)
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
                payload: floor,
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
        self.layers(plan::sprites(lib, sprites, rx, self.size[0], self.size[1])?);
        Ok(())
    }

    pub(crate) fn overlay(&mut self, panel: &plan::CanvasLayer) {
        self.layers(panel.layers(self.size[0], self.size[1]));
    }

    fn layers(&mut self, layers: Vec<plan::SpriteLayer>) {
        use plan::TexelEffect;
        for layer in layers {
            let [sx, sy] = layer.step;
            let [ox, oy] = layer.offset;
            let [r, g, b] = layer.tint;
            let [x0, _, x1, _] = layer.rect;
            let mut rect = layer.rect;
            let start = self.data.len() as u32;
            let mut columns = 0;
            if layer.columns.is_empty() {
                // For rotated layers keep the original recurrence, including
                // rounding after every add. Seed short runs in parallel across
                // rows to avoid a GPU thread walking the entire line per pixel.
                rotation_seeds(&mut self.data, &layer.rows, layer.step, (x1 - x0) as usize);
            } else {
                let mut xs = layer.columns.as_slice();
                let mut ys = layer.rows.as_slice();
                if layer.effect.is_some() {
                    // GPU shading shares the unmodified texture. The CPU
                    // reference starts its recurrence at the full IMG edge.
                    let [l, t, r, b] = layer.crop;
                    let Some(x) = covered(xs.iter().copied(), ox, layer.reflect[0], l, r) else {
                        continue;
                    };
                    let Some(y) = covered(ys.iter().map(|row| row[1]), oy, layer.reflect[1], t, b)
                    else {
                        continue;
                    };
                    let [left, top, _, _] = rect;
                    rect = [
                        left + x.start as u32,
                        top + y.start as u32,
                        left + x.end as u32,
                        top + y.end as u32,
                    ];
                    xs = &xs[x];
                    ys = &ys[y];
                }
                self.data.extend(ys.iter().map(|row| row[1].to_bits()));
                columns = self.data.len() as u32;
                self.data.extend_from_slice(bytemuck::cast_slice(xs));
            }
            let flags = mode(layer.blend)
                | if layer.linear { LINEAR } else { 0 }
                | if layer.reflect[0] { FLIP_X } else { 0 }
                | if layer.reflect[1] { FLIP_Y } else { 0 }
                | if layer.distort.is_some() { DISTORT } else { 0 };
            let (kind, payload) = match layer.effect {
                None => (SPRITE, layer.backdrop_bottom),
                Some(TexelEffect::Monochrome([r, g, b])) => {
                    (MONOCHROME, u32::from_le_bytes([r, g, b, 0]))
                }
                Some(TexelEffect::Overlay(rgba)) => (OVERLAY, u32::from_le_bytes(rgba)),
                Some(TexelEffect::Hsl(table)) => {
                    let at = self.data.len() as u32;
                    self.data.extend(
                        table
                            .iter()
                            .map(|&[r, g, b]| u32::from_le_bytes([r, g, b, 0])),
                    );
                    (HSL, at)
                }
            };
            self.push(
                Params {
                    rect,
                    kind,
                    flags,
                    start,
                    columns,
                    transform: [ox, oy, sx, sy],
                    color: [r, g, b, layer.alpha],
                    payload,
                    strength: layer.distort.unwrap_or_default(),
                    source_size: [layer.image.width, layer.image.height],
                    crop_origin: [layer.crop[0], layer.crop[1]],
                    ..Default::default()
                },
                Some((layer.image, layer.crop)),
            );
        }
    }

    // Each pixel in this screen-space layer has a single owner. Reuse the
    // particle blend kernel without reading pixels back from the device.
    pub(crate) fn overlay_pixels(&mut self, pixels: impl Iterator<Item = (u32, u32, [u8; 4])>) {
        let start = self.data.len() as u32;
        for (x, y, [r, g, b, a]) in pixels {
            if x < self.size[0] && y < self.size[1] && a != 0 {
                self.data.extend([
                    x | (y << 16),
                    u32::from_le_bytes([r, g, b, 0]),
                    (f32::from(a) / 255.).to_bits(),
                ]);
            }
        }
        let columns = (self.data.len() as u32 - start) / 3;
        if columns > 0 {
            self.push(
                Params {
                    kind: PARTICLES,
                    rect: [0, 0, 256, columns.div_ceil(256)],
                    start,
                    columns,
                    ..Default::default()
                },
                None,
            );
        }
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

    /// Compare the exact work submitted to the compositor. Params is Pod,
    /// so this also checks the bits of every floating-point uniform. Holding
    /// both scenes keeps each immutable image (including its palette) alive.
    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.size == other.size
            && Arc::ptr_eq(&self.sheet, &other.sheet)
            && self.draws.len() == other.draws.len()
            && self.data.len() == other.data.len()
            && self.draws.iter().zip(&other.draws).all(|(a, b)| {
                bytemuck::bytes_of(&a.params) == bytemuck::bytes_of(&b.params)
                    && match (&a.source, &b.source) {
                        (None, None) => true,
                        (Some((left, crop)), Some((right, other_crop))) => {
                            Arc::ptr_eq(left, right) && crop == other_crop
                        }
                        _ => false,
                    }
            })
            && self.data == other.data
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
    fn same_as_checks_every_binding_and_uniform_in_draw_order() {
        let sheet = Arc::new(RgbaCanvas::new(32, 24, [0; 4]));
        let panel = plan::CanvasLayer::new(RgbaCanvas::new(8, 8, [255; 4]), [1., 2.], 1.);
        let make = || {
            let mut scene = Scene::new([32, 24], sheet.clone(), 0, 0, 1, false);
            scene.overlay(&panel);
            scene.wash([10, 20, 30, 80], BlendMode::Additive);
            scene
        };
        let original = make();
        assert!(original.same_as(&make()));
        let changed = |edit: fn(&mut Scene)| {
            let mut next = make();
            edit(&mut next);
            assert!(!original.same_as(&next));
            assert!(!next.same_as(&original));
        };
        changed(|s| s.size[1] += 1);
        changed(|s| s.sheet = Arc::new((*s.sheet).clone()));
        changed(|s| s.draws.swap(1, 2));
        changed(|s| s.wash([1; 4], BlendMode::Normal));
        changed(|s| s.draws[1].source = None);
        changed(|s| s.draws[1].source.as_mut().unwrap().1[2] -= 1);
        changed(|s| {
            // A different palette or a reloaded pack supplies a new allocation.
            let image = &mut s.draws[1].source.as_mut().unwrap().0;
            *image = Arc::new((**image).clone());
        });
        for index in 0..std::mem::size_of::<Params>() {
            let mut next = make();
            bytemuck::bytes_of_mut(&mut next.draws[1].params)[index] ^= 1;
            assert!(!next.same_as(&original), "uniform byte {index}");
        }
    }

    #[test]
    fn same_as_includes_sampling_coordinates_color_tables_and_particles() {
        let sheet = Arc::new(RgbaCanvas::new(32, 24, [0; 4]));
        let panel = plan::CanvasLayer::new(RgbaCanvas::new(8, 8, [255; 4]), [1., 2.], 1.);
        let make = || {
            let mut scene = Scene::new([32, 24], sheet.clone(), 0, 0, 1, false);
            let mut layers = panel.layers(32, 24);
            layers[0].effect = Some(plan::TexelEffect::Hsl(Arc::new([[99; 3]; 511])));
            scene.layers(layers);
            scene.overlay_pixels(std::iter::once((8, 6, [40, 21, 2, 198])));
            scene
        };
        let original = make();
        let mut next = make();
        assert!(original.same_as(&next));
        let table = original.draws[1].params.payload as usize;
        for i in [0, table + 510, next.data.len() - 1] {
            next.data[i] ^= 1;
            assert!(!original.same_as(&next));
            next.data[i] ^= 1;
        }
        next.data.push(0);
        assert!(!original.same_as(&next));
    }

    #[test]
    fn shaded_dispatch_keeps_bilinear_edges_and_exact_sample_coordinates() {
        let source = plan::CanvasLayer::new(
            RgbaCanvas::new(128, 96, [12, 60, 90, 0]),
            [12.25, 38.5],
            1.59375,
        );
        let mut layer = source.layers(320, 240).pop().unwrap();
        layer.effect = Some(plan::TexelEffect::Monochrome([1, 2, 3]));
        layer.blend = BlendMode::Dodge;
        layer.crop = [42, 16, 77, 49];
        let [x, y, _, _] = layer.rect;
        let xs = layer.columns.clone();
        let ys = layer.rows.clone();
        let mut scene = Scene::new(
            [320, 240],
            Arc::new(RgbaCanvas::new(1, 1, [0; 4])),
            0,
            0,
            1,
            true,
        );
        scene.layers(vec![layer]);
        let p = &scene.draws[1].params;
        assert_eq!(p.kind, MONOCHROME);
        assert_eq!(p.payload, 0x030201);
        assert_eq!(p.flags, LINEAR | 2);
        let [l, t, r, b] = p.rect;
        assert!(r - l < 60 && b - t < 56);
        for (i, u) in xs.iter().enumerate() {
            let col = x + i as u32;
            if (l..r).contains(&col) {
                assert_eq!(scene.data[(p.columns + col - l) as usize], u.to_bits());
            } else {
                assert!(!(42.5..=76.5).contains(u));
            }
        }
        for (i, &[_u, v]) in ys.iter().enumerate() {
            let row = y + i as u32;
            if (t..b).contains(&row) {
                assert_eq!(scene.data[(p.start + row - t) as usize], v.to_bits());
            } else {
                assert!(!(16.5..=48.5).contains(&v));
            }
        }
    }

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
