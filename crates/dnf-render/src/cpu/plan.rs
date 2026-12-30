//! Resolve the same images, poses and inverse sample coordinates as the CPU
//! compositor. Pixel sampling and ordered blending are left to the GPU.

use super::{
    BlendMode, CHUNK_ROWS, CanvasImage, Layer, Output, Raster, RenderError, ResourceLibrary,
    SceneSprite, Shader, alpha_bounds, clipped_height, draw_sprites_range, raster, row_workers,
};
use std::sync::Arc;

/// A live, already composited UI surface. Project its local pixel grid
/// through the regular image path instead of pushing a command for every
/// destination pixel. No decoded asset or animation cache is modified.
pub struct CanvasLayer {
    image: Arc<CanvasImage>,
    anchor: [f32; 2],
    scale: f32,
}

impl CanvasLayer {
    pub fn new(canvas: super::RgbaCanvas, anchor: [f32; 2], scale: f32) -> Self {
        let super::RgbaCanvas {
            width,
            height,
            rgba,
        } = canvas;
        Self {
            image: Arc::new(CanvasImage {
                width,
                height,
                rgba,
                frame: dnf_assets::img::FrameMeta {
                    width,
                    height,
                    canvas_width: width,
                    canvas_height: height,
                    x: 0,
                    y: 0,
                    format: dnf_assets::img::FMT_ARGB8888,
                    compress: 0,
                },
            }),
            anchor,
            scale,
        }
    }

    fn project(&self, mut output: Output<'_>) {
        output.image(
            Arc::clone(&self.image),
            &dnf_script::FrameScript {
                alpha: 1.,
                scale: [1.; 2],
                ..Default::default()
            },
            self.anchor,
            1.,
            [1.; 3],
            self.scale,
            None,
            false,
            super::Sampling::default(),
        );
    }

    pub fn paint(&self, canvas: &mut super::RgbaCanvas) {
        self.project(Output::Direct(canvas));
    }

    pub fn layers(&self, width: u32, height: u32) -> Vec<SpriteLayer> {
        let mut batch = Vec::with_capacity(1);
        self.project(Output::Gpu(&mut batch));
        let mut out = Vec::with_capacity(1);
        for layer in batch {
            append(&mut out, layer, width, height, false);
        }
        out
    }
}

/// Alpha-preserving operations on individual source texels, before filtering.
/// Keep floating-point color conversion and its exact rounding on the CPU.
#[derive(Clone)]
pub enum TexelEffect {
    Monochrome([u8; 3]),
    Overlay([u8; 4]),
    Hsl(Arc<[[u8; 3]; 511]>),
}

impl TexelEffect {
    pub(super) fn resolve(shader: Shader, tint: [f32; 3]) -> Option<Self> {
        use crate::shader::{colour_table, modulate};
        match shader {
            Shader::Monochrome(rgb) => Some(Self::Monochrome(modulate(
                rgb.map(f64::from),
                tint.map(f64::from),
            ))),
            Shader::AvatarOverlay(rgba) if tint == [1.; 3] => Some(Self::Overlay(rgba)),
            Shader::Hsl(h, s, l) => Some(Self::Hsl(Arc::new(colour_table(
                h.into(),
                s.into(),
                l.into(),
                tint.map(f64::from),
            )))),
            _ => None,
        }
    }
}

pub struct SpriteLayer {
    pub image: Arc<CanvasImage>,
    pub effect: Option<TexelEffect>,
    /// Half-open source crop, including one texel of transparent RGB for
    /// straight bilinear samples (DODGE and displacement).
    pub crop: [u32; 4],
    pub tint: [f32; 3],
    pub alpha: f32,
    pub blend: BlendMode,
    pub linear: bool,
    pub reflect: [bool; 2],
    pub distort: Option<f32>,
    /// Exclusive bottom of the padded distortion snapshot, in canvas space.
    pub backdrop_bottom: u32,
    pub offset: [f32; 2],
    /// Half-open canvas bounds [left, top, right, bottom].
    pub rect: [u32; 4],
    pub step: [f32; 2],
    /// Local coordinates at the first covered column, before reflection.
    pub rows: Vec<[f32; 2]>,
    /// Axis-aligned layers share one sequence of local x across all rows.
    /// Rotated layers instead advance each row by `step` per pixel.
    pub columns: Vec<f32>,
}

/// RX overlays are single-sprite passes. Each intervening run makes its own
/// CPU row partition choice before expanding costumes into individual layers.
pub fn sprites(
    lib: &ResourceLibrary,
    sprites: &[SceneSprite<'_>],
    rx_overlays: &[usize],
    width: u32,
    height: u32,
) -> Result<Vec<SpriteLayer>, RenderError> {
    let mut out = Vec::with_capacity(sprites.len());
    let mut layers = Vec::with_capacity(sprites.len());
    let mut start = 0;
    for end in rx_overlays.iter().copied().chain([sprites.len()]) {
        let Some(ordinary) = sprites.get(start..end) else {
            continue;
        };
        draw_sprites_range(&mut Output::Gpu(&mut layers), lib, ordinary, false)?;
        let banded = row_workers(ordinary.len(), height) > 1;
        for layer in layers.drain(..) {
            append(&mut out, layer, width, height, banded);
        }
        if let Some(overlay) = sprites.get(end) {
            draw_sprites_range(
                &mut Output::Gpu(&mut layers),
                lib,
                std::slice::from_ref(overlay),
                true,
            )?;
            for layer in layers.drain(..) {
                append(&mut out, layer, width, height, false);
            }
        }
        start = end + 1;
    }
    Ok(out)
}

fn append(out: &mut Vec<SpriteLayer>, layer: Layer, width: u32, height: u32, banded: bool) {
    let image = &layer.image;
    let bounds = alpha_bounds(
        layer.key,
        &image.rgba,
        image.width,
        image.height,
        Some(image.frame),
    );
    if bounds.0 >= bounds.2 || bounds.1 >= bounds.3 {
        return;
    }
    let crop = [
        bounds.0.saturating_sub(1),
        bounds.1.saturating_sub(1),
        bounds.2.saturating_add(1).min(image.width),
        bounds.3.saturating_add(1).min(image.height),
    ];
    // The reference shades an uncached, full IMG. Its first sample on a row
    // seeds all later f32 additions. Crop the upload, not that origin.
    let bounds = if layer.effect.is_some() {
        (0, 0, image.width, image.height)
    } else {
        bounds
    };
    // The parallel CPU compositor stops at displacement layers and samples
    // them once against an unpartitioned snapshot of the full canvas.
    let distort = matches!(layer.sampling.shader, Some(Shader::Distort(_)));
    let band = if banded && !distort {
        CHUNK_ROWS as u32
    } else {
        height.max(1)
    };
    let first = out.len();
    for top in (0..height).step_by(band as usize) {
        let anchor = [layer.anchor[0], layer.anchor[1] - top as f32];
        let h = clipped_height(
            band.min(height - top),
            layer.clip_at_feet && !(banded && distort),
            anchor[1],
        );
        let Some(geometry) = raster(
            width,
            h,
            &layer.frame,
            anchor,
            layer.facing,
            layer.scale,
            bounds,
            Some(image.frame),
            layer.sampling,
        ) else {
            continue;
        };
        let [x0, y0, x1, y1] = geometry.rect;
        // Preserve each band's f32 pivot rounding, but merge contiguous
        // ranges into one GPU dispatch. Never span separate drawing layers.
        if out.len() == first || out.last().unwrap().rect[3] != top + y0 {
            let pad = geometry.distort.unwrap_or(0.).abs().ceil() as u32;
            out.push(SpriteLayer {
                image: image.clone(),
                effect: layer.effect.clone(),
                crop,
                tint: layer.tint,
                alpha: layer.frame.alpha,
                blend: layer.frame.blend,
                linear: layer.sampling.linear(),
                reflect: geometry.reflect,
                distort: geometry.distort,
                backdrop_bottom: top + y1.saturating_add(pad).min(h),
                offset: geometry.offset,
                rect: [x0, top + y0, x1, top + y1],
                step: geometry.step,
                rows: Vec::with_capacity((y1 - y0) as usize),
                columns: if layer.frame.rotation_rad == 0. {
                    columns(&geometry)
                } else {
                    Vec::new()
                },
            });
        }
        let dst = out.last_mut().unwrap();
        dst.rows.extend((y0..y1).map(|y| geometry.row(y)));
        dst.rect[3] = top + y1;
    }
}

fn columns(geometry: &Raster) -> Vec<f32> {
    let [x0, y0, x1, _] = geometry.rect;
    if geometry.direct {
        return (x0..x1).map(|x| geometry.point_x(x)).collect();
    }
    // Linear filtering uses the general sampler's repeated f32 additions.
    // Multiplying by the column index instead can cross a texel boundary.
    let mut x = geometry.row(y0)[0];
    (x0..x1)
        .map(|_| {
            let value = x;
            x += geometry.step[0];
            value
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu::Sampling;
    use dnf_assets::img::{FMT_DXT1, FrameMeta};
    use dnf_script::FrameScript;
    use std::sync::OnceLock;

    #[test]
    fn live_overlay_shares_clipping_filter_and_alpha_with_the_gpu_plan() {
        let mut pixels = super::super::RgbaCanvas::new(2, 1, [250, 80, 20, 255]);
        pixels.rgba[4..].copy_from_slice(&[0, 40, 255, 0]);
        let overlay = CanvasLayer::new(pixels, [-1., 1.], 2.);
        let mut canvas = super::super::RgbaCanvas::new(4, 4, [10, 20, 30, 255]);
        overlay.paint(&mut canvas);
        assert_eq!(&canvas.rgba[..4], &[10, 20, 30, 255]);
        assert_eq!(&canvas.rgba[16..20], &[190, 65, 23, 255]);
        assert_eq!(&canvas.rgba[24..28], &[10, 20, 30, 255]);
        let layers = overlay.layers(4, 4);
        assert_eq!(layers.len(), 1);
        // The standard linear sampler pads the dispatch. Coordinates
        // outside the source are discarded on both paths.
        assert_eq!(layers[0].rect, [0, 0, 4, 4]);
        assert_eq!(layers[0].columns, [0.75, 1.25, 1.75, 2.25]);
        assert!(layers[0].linear);
        assert_eq!(layers[0].blend, BlendMode::Normal);
        assert!(overlay.layers(0, 0).is_empty());
    }

    fn fixture(scale: f32, angle: f32) -> Layer {
        let frame = FrameScript {
            alpha: 1.,
            offset: [-31., -31.],
            scale: [scale; 2],
            rotation_rad: angle,
            ..Default::default()
        };
        Layer {
            image: Arc::new(CanvasImage {
                width: 62,
                height: 62,
                rgba: vec![255; 62 * 62 * 4],
                frame: FrameMeta {
                    width: 62,
                    height: 62,
                    canvas_width: 62,
                    canvas_height: 62,
                    x: 0,
                    y: 0,
                    format: FMT_DXT1,
                    compress: 0,
                },
            }),
            tint: [1.; 3],
            anchor: [73.5, 99.49999],
            facing: -1.,
            scale: 1.59375,
            key: None,
            clip_at_feet: false,
            sampling: Sampling::default().resolve(&frame, FMT_DXT1, false),
            effect: None,
            prepared: OnceLock::new(),
            frame,
        }
    }

    #[test]
    fn gpu_reuses_the_original_texture_and_preserves_cpu_sample_origins() {
        let mut src = fixture(1.6, 0.);
        let pixels = &mut Arc::make_mut(&mut src.image).rgba;
        pixels.fill(0);
        pixels[4 * (62 * 13 + 17)..][..4].copy_from_slice(&[5, 130, 53, 117]);
        let key = super::super::premultiply_key("shared-shader-test.img", 0, 0, [1.; 3], 1.);
        let mut layers = vec![];
        let mut emit = |out: &mut Output<'_>, shader: Option<Shader>| {
            src.sampling.shader = shader;
            out.image(
                src.image.clone(),
                &src.frame,
                src.anchor,
                src.facing,
                [1.; 3],
                src.scale,
                Some(key),
                false,
                src.sampling,
            );
        };
        let fill = Some(Shader::Monochrome([33, 151, 25]));
        emit(&mut Output::Gpu(&mut layers), None);
        emit(&mut Output::Gpu(&mut layers), fill);
        emit(
            &mut Output::Gpu(&mut layers),
            Some(Shader::AvatarOverlay([1, 2, 3, 89])),
        );
        emit(
            &mut Output::Gpu(&mut layers),
            Some(Shader::Hsl(210., 100., 100.)),
        );
        emit(&mut Output::Batch(&mut layers), fill);
        emit(&mut Output::Gpu(&mut layers), Some(Shader::Blur));
        let mut plans = Vec::new();
        for layer in layers {
            append(&mut plans, layer, 150, 205, true);
        }
        assert_eq!(plans.len(), 6);
        for p in &plans[..4] {
            assert!(Arc::ptr_eq(&src.image, &p.image));
            assert_eq!(p.crop, [16, 12, 19, 15]);
        }
        for p in &plans[1..4] {
            assert_eq!(p.rect, plans[4].rect);
            assert_eq!(p.rows, plans[4].rows);
            assert_eq!(p.columns, plans[4].columns);
        }
        assert!(!Arc::ptr_eq(&src.image, &plans[4].image));
        assert!(!Arc::ptr_eq(&src.image, &plans[5].image));
        assert!(plans[4].effect.is_none() && plans[5].effect.is_none());
    }

    #[test]
    fn deferred_colors_match_tinted_cpu_bytes_before_filtering() {
        let tint = [0.5, 0.75, 1.];
        // Include two half ties, both ends of the HSL table and a transparent edge.
        for shader in [Shader::Monochrome([5, 6, 12]), Shader::Hsl(210., 85., 110.)] {
            let effect = TexelEffect::resolve(shader, tint).unwrap();
            let mut rgba = [5, 6, 12, 0];
            shader.apply_tinted(&mut rgba, 1, tint);
            assert_eq!(rgba, [5, 6, 12, 0]);
            let mut colors: Vec<u8> = (0u16..=510)
                .flat_map(|i| [(i / 2) as u8, i.div_ceil(2) as u8, (i / 2) as u8, 117])
                .collect();
            shader.apply_tinted(&mut colors, 511, tint);
            for (i, rgba) in colors.chunks_exact(4).enumerate() {
                let expected = match &effect {
                    TexelEffect::Monochrome(rgb) => *rgb,
                    TexelEffect::Hsl(table) => table[i],
                    _ => unreachable!(),
                };
                assert_eq!(rgba[..3], expected);
                assert_eq!(rgba[3], 117);
            }
        }
    }

    #[test]
    fn point_and_linear_columns_preserve_their_distinct_rounding() {
        for scale in [1., 1.6] {
            let layer = fixture(scale, 0.);
            let inverse = 1. / (layer.facing * (layer.frame.scale[0] * layer.scale));
            let origin_x = layer.anchor[0];
            let mut out = Vec::new();
            append(&mut out, layer, 150, 205, true);
            assert_eq!(out.len(), 1);
            let plan = &out[0];
            assert_eq!(plan.linear, scale != 1.);
            let [x0, y0, x1, y1] = plan.rect;
            assert_eq!(plan.columns.len(), (x1 - x0) as usize);
            assert_eq!(plan.rows.len(), (y1 - y0) as usize);
            if plan.linear {
                let mut local = plan.rows[0][0];
                for &x in &plan.columns {
                    assert_eq!(x, local);
                    local += plan.step[0];
                }
            } else {
                for (x, &actual) in (x0..x1).zip(&plan.columns) {
                    assert_eq!(actual, (x as f32 + 0.5 - origin_x) * inverse);
                }
            }
        }
    }

    #[test]
    fn cropped_texture_keeps_transparent_neighbours_on_clipped_tiles() {
        let mut layer = fixture(1.6, 0.);
        let image = Arc::make_mut(&mut layer.image);
        image.rgba.fill(0);
        image.frame.x = -2;
        image.frame.width = 12;
        image.frame.y = 5;
        image.frame.height = 7;
        for (x, y) in [(0, 6), (8, 6), (7, 11)] {
            image.rgba[(62 * y + x) * 4 + 3] = 1;
        }
        let full = super::super::visible_rect(&image.rgba, 62, 62, None);
        assert_eq!(full, [0, 6, 9, 12]);
        assert_eq!(
            full,
            super::super::visible_rect(&image.rgba, 62, 62, Some(image.frame))
        );
        layer.key = Some(super::super::premultiply_key(
            "clipped-test.img",
            0,
            0,
            [1.; 3],
            0.5,
        ));
        let mut out = Vec::new();
        append(&mut out, layer, 150, 205, false);
        assert_eq!(out[0].crop, [0, 5, 10, 13]);
    }

    #[test]
    fn linear_margin_cannot_reflect_a_pixel_on_the_pivot() {
        for axis in [0, 1] {
            let mut layer = fixture(1.6, 0.);
            layer.frame.offset[axis] = 0.;
            layer.sampling.draw.flip[axis] = true;
            let mut out = Vec::new();
            append(&mut out, layer, 150, 205, false);
            assert!(out.is_empty());
        }
    }

    #[test]
    fn a_rotated_layer_keeps_each_band_origin_and_the_feet_clip() {
        let mut layer = fixture(1.6, 0.35);
        layer.clip_at_feet = true;
        layer.sampling.pivot = Some(([1.4, 1.6], [0., 1.]));
        let mut out = Vec::new();
        append(&mut out, fixture(1.6, 0.35), 150, 205, false);
        append(&mut out, layer, 150, 205, true);
        assert_eq!(out.len(), 2);
        let plan = &out[1];
        assert!(plan.columns.is_empty());
        assert_eq!(plan.offset, [-31., -32.]);
        assert_eq!(plan.rect[3], 99);
        assert!(plan.rect[1] < 64);
        assert_eq!(plan.rows.len(), (99 - plan.rect[1]) as usize);
        // Model the CPU's second band independently of the first.
        let mut local = fixture(1.6, 0.35);
        local.anchor[1] -= 64.;
        local.clip_at_feet = true;
        local.sampling.pivot = Some(([1.4, 1.6], [0., 1.]));
        let mut rows = Vec::new();
        append(&mut rows, local, 150, 64, false);
        assert_eq!(plan.rows[(64 - plan.rect[1]) as usize..], rows[0].rows);
    }

    #[test]
    fn distortion_preserves_the_original_snapshot_bounds() {
        for banded in [false, true] {
            let mut layer = fixture(1., 0.);
            layer.sampling.shader = Some(Shader::Distort(-4.));
            layer.clip_at_feet = true;
            let mut out = Vec::new();
            append(&mut out, layer, 150, 205, banded);
            assert_eq!(out.len(), 1);
            let plan = &out[0];
            assert_eq!(plan.distort, Some(-6.375));
            assert_eq!(
                plan.backdrop_bottom,
                if banded { plan.rect[3] + 7 } else { 99 }
            );
        }
    }
}
