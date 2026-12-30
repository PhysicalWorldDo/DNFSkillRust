//! ANI image effects on straight RGBA, before opacity and layer blending.
//! DISTORT reads the destination scene and is handled by the compositor.
use dnf_script::{FrameScript, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shader {
    Distort(f32),
    Monochrome([u8; 3]),
    AvatarOverlay([u8; 4]),
    Hsl(f32, f32, f32),
    Hs(f32, f32),
    Gray(f32),
    Blur,
}

fn effect(frame: &FrameScript) -> Option<(&str, &[Value])> {
    let (name, args) = frame.image_property("shader effect")?.split_first()?;
    Some((name.as_str()?, args))
}

fn number(value: &Value) -> Option<f32> {
    let n = value.as_f64()? as f32;
    n.is_finite().then_some(n)
}

impl Shader {
    pub(crate) fn read(frame: &FrameScript) -> Option<Self> {
        if let Some([name, r, g, b]) = frame.image_property("graphic effect")
            && name.as_str() == Some("MONOCHROME")
        {
            let byte = |v: &Value| u8::try_from(v.as_i64()?).ok();
            return Some(Self::Monochrome([byte(r)?, byte(g)?, byte(b)?]));
        }
        let (name, args) = effect(frame)?;
        match (name, args) {
            ("DISTORT", [strength]) => Some(Self::Distort(number(strength)?)),
            ("HS", [h, s]) => Some(Self::Hs(number(h)?, number(s)?)),
            ("HSLCOLOURIZE", [h, s, l]) => Some(Self::Hsl(number(h)?, number(s)?, number(l)?)),
            // The reference viewer uses the colour channels of HAZE only.
            ("HSLCOLOURIZE HAZE", [h, s, l, rest @ ..])
                if rest.len() == 5 && rest.iter().all(|v| number(v).is_some()) =>
            {
                Some(Self::Hsl(number(h)?, number(s)?, number(l)?))
            }
            ("GRAY", []) => Some(Self::Gray(0.)),
            ("GRAYCOLOURIZE", [amount]) => Some(Self::Gray(number(amount)?)),
            ("BLUR", []) => Some(Self::Blur),
            _ => None,
        }
    }

    /// Shader interpolation has its own switch, independent of ANI motion
    /// interpolation. A zero-duration next frame can still be an endpoint.
    pub(crate) fn interpolate(start: &FrameScript, end: &FrameScript, t: f32) -> Option<Self> {
        if start
            .image_property("shader effect interpolation")?
            .first()?
            .as_i64()
            != Some(1)
            || !t.is_finite()
        {
            return None;
        }
        let (kind, args) = effect(start)?;
        let (next_kind, next_args) = effect(end)?;
        if kind != next_kind || args.is_empty() || args.len() != next_args.len() {
            return None;
        }
        let mix = |a: f32, b: f32| a + (b - a) * t;
        match (Self::read(start)?, Self::read(end)?) {
            (Self::Distort(a), Self::Distort(b)) => Some(Self::Distort(mix(a, b))),
            (Self::Gray(a), Self::Gray(b)) => Some(Self::Gray(mix(a, b))),
            (Self::Hs(h, s), Self::Hs(x, y)) => Some(Self::Hs(mix(h, x), mix(s, y))),
            (Self::Hsl(h, s, l), Self::Hsl(x, y, z)) => {
                Some(Self::Hsl(mix(h, x), mix(s, y), mix(l, z)))
            }
            _ => None,
        }
    }

    pub(crate) fn apply(self, rgba: &mut [u8], width: usize) {
        self.apply_tinted(rgba, width, [1.; 3]);
    }

    /// The optional RGB multiplier is normalized. For GRAYCOLOURIZE the
    /// independent highlight is added after modulation, before clamping.
    pub(crate) fn apply_tinted(self, rgba: &mut [u8], width: usize, tint: [f32; 3]) {
        let tint = tint.map(f64::from);
        match self {
            Self::Distort(_) => {}
            Self::Blur => {
                blur_rows(rgba, width);
                if tint != [1.; 3] {
                    shade(rgba, |rgb| modulate(rgb.map(f64::from), tint));
                }
            }
            Self::Monochrome(color) => {
                let fill = modulate(color.map(f64::from), tint);
                shade(rgba, |_| fill);
            }
            Self::AvatarOverlay([r, g, b, alpha]) => {
                // Blend into straight RGB once, retaining the costume's
                // coverage at transparent edges.
                let a = u32::from(alpha);
                let color = [r, g, b].map(|v| u32::from(v) * a);
                shade(rgba, |rgb| {
                    std::array::from_fn(|i| {
                        let mixed = (color[i] + u32::from(rgb[i]) * (255 - a) + 127) / 255;
                        (f64::from(mixed) * tint[i]).round() as u8
                    })
                });
            }
            Self::Gray(amount) => {
                shade(rgba, |rgb| {
                    let [r, g, b] = rgb.map(f64::from);
                    let luma = 0.299 * r + 0.587 * g + 0.114 * b;
                    let highlight = luma * f64::from(amount) / 3.;
                    tint.map(|t| (luma * t + highlight).round_ties_even() as u8)
                });
            }
            Self::Hsl(h, s, l) => {
                let table = colour_table(h.into(), s.into(), l.into(), tint);
                shade(rgba, |[r, g, b]| {
                    let sum = usize::from(r.max(g).max(b)) + usize::from(r.min(g).min(b));
                    table[sum]
                });
            }
            Self::Hs(angle, saturation) => {
                let matrix = hs_matrix(angle.into(), saturation.into());
                shade(rgba, |rgb| {
                    let [r, g, b] = rgb.map(f64::from);
                    let color = matrix.map(|[a, b1, c]| a * r + b1 * g + c * b);
                    modulate(color, tint)
                });
            }
        }
    }
}

fn shade(pixels: &mut [u8], transform: impl Fn([u8; 3]) -> [u8; 3]) {
    for p in pixels.chunks_exact_mut(4) {
        if p[3] != 0 {
            let color = transform([p[0], p[1], p[2]]);
            p[..3].copy_from_slice(&color);
        }
    }
}

pub(crate) fn modulate(rgb: [f64; 3], tint: [f64; 3]) -> [u8; 3] {
    std::array::from_fn(|i| (rgb[i] * tint[i]).round_ties_even() as u8)
}

// Fixed hue and saturation leave just 511 values of max(RGB) + min(RGB).
pub(crate) fn colour_table(
    hue: f64,
    saturation: f64,
    lightness: f64,
    tint: [f64; 3],
) -> [[u8; 3]; 511] {
    let h = hue.rem_euclid(360.) / 60.;
    let s = (saturation / 100.).clamp(0., 1.);
    let hue_rgb =
        [0., 4., 2.].map(|shift| (2. * ((h + shift) % 6. - 3.).abs() - 3.).clamp(-1., 1.));
    std::array::from_fn(|sum| {
        let l = (sum as f64 * lightness / 51000.).clamp(0., 1.);
        let chroma = l.min(1. - l) * s;
        std::array::from_fn(|i| ((l + hue_rgb[i] * chroma) * tint[i] * 255. + 1e-9).floor() as u8)
    })
}

fn hs_matrix(angle: f64, saturation: f64) -> [[f64; 3]; 3] {
    let half = angle * std::f64::consts::PI / 360.;
    let v = 0.57735 * half.sin();
    let w = half.cos();
    let a = 1. - 4. * v * v;
    let b = 2. * (v * v - w * v);
    let c = 2. * (v * v + w * v);
    let rotation = [[a, b, c], [c, a, b], [b, c, a]];
    let s = saturation / 100.;
    rotation.map(|row| {
        std::array::from_fn(|i| {
            let grey = rotation[0][i] * 0.30 + rotation[1][i] * 0.59 + rotation[2][i] * 0.11;
            row[i] * s + grey * (1. - s)
        })
    })
}

// Seven horizontal samples, including alpha. Clamp taps to each row so
// a wide kernel never borrows pixels from a neighbouring row.
fn blur_rows(pixels: &mut [u8], width: usize) {
    const WEIGHTS: [u16; 7] = [1, 6, 15, 20, 15, 6, 1];
    let Some(stride) = width.checked_mul(4) else {
        return;
    };
    if stride == 0 || stride > pixels.len() || !pixels.len().is_multiple_of(stride) {
        return;
    }
    let mut row = vec![0; stride];
    for dst in pixels.chunks_exact_mut(stride) {
        row.copy_from_slice(dst);
        for (x, pixel) in dst.chunks_exact_mut(4).enumerate() {
            let mut sum = [0u16; 4];
            for (tap, weight) in WEIGHTS.into_iter().enumerate() {
                let src = (x + tap).saturating_sub(3).min(width - 1) * 4;
                for i in 0..4 {
                    sum[i] += u16::from(row[src + i]) * weight;
                }
            }
            for i in 0..4 {
                pixel[i] = (f32::from(sum[i]) / 64.).round_ties_even() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_script::{MotionScript, ScriptSet, parse_document};

    #[test]
    fn cn_infighter_effects_keep_their_original_spelling_and_render() {
        let scripts = ScriptSet::embedded_professions().unwrap();
        let frames = |name: &str| &scripts.motion(name).unwrap().frames;
        let a = frames(
            "character/priest/effect/animation/atheavenlycombination/atheavenlycombination01hit_distort.ani",
        );
        assert!(a[0].events.iter().any(|e| e.tag == "shader effect"));
        assert_eq!(Shader::read(&a[0]), Some(Shader::Distort(5.)));
        assert_eq!(
            Shader::interpolate(&a[0], &a[1], 0.5),
            Some(Shader::Distort(3.5))
        );
        let b = frames(
            "character/priest/effect/animation/atgiganticcannon/atgiganticcannonnewready_00.ani",
        );
        assert_eq!(Shader::read(&b[4]), Some(Shader::Hsl(210., 100., 100.)));
        let c = frames("character/priest/atanimation/atacceldrive_body.ani");
        assert_eq!(Shader::read(&c[19]), Some(Shader::Monochrome([0; 3])));
        let d = frames("character/priest/effect/animation/atacceldrive/atacceldrive_13.ani");
        assert_eq!(Shader::read(&d[0]), Some(Shader::Gray(0.)));
    }

    #[test]
    fn pugnus_background_holds_the_measured_saturation_for_each_cel() {
        let scripts = ScriptSet::embedded_professions().unwrap();
        let layer = scripts.motion(
            "character/priest/effect/animation/atpugnusvoluntatis/attackb/atpugnusvoluntatisattackbnew_00.ani",
        ).unwrap();
        for (index, cel) in layer.frames[..13].iter().enumerate() {
            let Shader::Hs(0., saturation) = Shader::read(cel).unwrap() else {
                panic!("wrong BG03 shader on cel {index}");
            };
            let source = index.saturating_sub(1).min(9) as f32 / 9.;
            assert!((saturation / 100. - source).abs() < 1e-5);
            assert_eq!(
                Shader::interpolate(cel, &layer.frames[index + 1], 0.5),
                None
            );
        }
        let mut rgb = [60, 90, 150, 217];
        Shader::read(&layer.frames[0]).unwrap().apply(&mut rgb, 1);
        assert_eq!(rgb[0], rgb[1]);
        assert_eq!(rgb[1], rgb[2]);
        assert_eq!(rgb[3], 217);
        let mut end = [60, 90, 150, 217];
        Shader::read(&layer.frames[10]).unwrap().apply(&mut end, 1);
        assert_eq!(end, [60, 90, 150, 217]);
    }

    #[test]
    fn explicit_image_property_precedes_shorthand_without_matching_unrelated_tags() {
        let doc = parse_document(
            r#"motion "x" schema 1 {
            frame 0 {
                time 50ms
                event "shader effect" "DISTORT" 5
                event "image property: shader effect" "HS" 20 55
            }
            frame 1 {
                time 50ms
                event "ignored: shader effect" "DISTORT" 3
            }
        }"#,
        )
        .unwrap();
        let m = MotionScript::from_block(&doc.blocks[0]).unwrap();
        assert_eq!(Shader::read(&m.frames[0]), Some(Shader::Hs(20., 55.)));
        assert_eq!(Shader::read(&m.frames[1]), None);
    }
}
