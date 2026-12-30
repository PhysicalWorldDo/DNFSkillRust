//! Render-only sampling of ANI frames with an explicit interpolation flag.
//! No attack boxes, events, texture indices or simulation clocks are changed.
use crate::shader::Shader;
use dnf_script::{BlendMode, FrameScript, MotionScript};

/// Per-instance overrides live outside the ANI's own rotation and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawOptions {
    pub(crate) scale: [f32; 2],
    pub(crate) object_scale: f32,
    pub(crate) flip: [bool; 2],
    pub(crate) shader: Option<Shader>,
    pub(crate) spectrum: Option<BlendMode>,
}

impl Default for DrawOptions {
    fn default() -> Self {
        Self {
            scale: [1.; 2],
            object_scale: 1.,
            flip: [false; 2],
            shader: None,
            spectrum: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTransform {
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub angle: f32,
    pub alpha: f32,
    pub tint: [f32; 3],
    pub draw: DrawOptions,
}

impl FrameTransform {
    pub(crate) fn original(frame: &FrameScript) -> Self {
        Self {
            offset: frame.offset,
            scale: frame.scale,
            angle: frame.rotation_rad,
            alpha: frame.alpha,
            tint: Self::tint(frame),
            draw: DrawOptions::default(),
        }
    }

    pub fn with_instance(
        frame: &FrameScript,
        sampled: Option<Self>,
        scale: [f64; 2],
        flip: [bool; 2],
        alpha: u8,
        crimson: bool,
    ) -> Option<Self> {
        if scale == [1.; 2] && flip == [false; 2] && alpha == 255 && !crimson {
            return sampled;
        }
        let mut pose = sampled.unwrap_or_else(|| Self::original(frame));
        pose.draw.scale = scale.map(|v| v as f32);
        pose.draw.flip = flip;
        pose.alpha *= f32::from(alpha) / 255.;
        if crimson
            && Shader::read(frame).is_none()
            && !frame.images.iter().any(|im| im.path.contains('%'))
        {
            pose.draw.shader = Some(Shader::Hsl(0., 90., 100.));
        }
        Some(pose)
    }

    pub fn with_avatar_overlay(frame: &FrameScript, sampled: Option<Self>, color: [u8; 4]) -> Self {
        let mut pose = sampled.unwrap_or_else(|| Self::original(frame));
        pose.draw.shader = Some(Shader::AvatarOverlay(color));
        pose
    }

    pub fn with_spectrum(
        frame: &FrameScript,
        sampled: Option<Self>,
        color: [u8; 4],
        mono: bool,
        fade: f32,
    ) -> Option<Self> {
        Self::with_spectrum_blend(frame, sampled, color, mono, fade, BlendMode::Normal)
    }

    pub fn with_spectrum_blend(
        frame: &FrameScript,
        sampled: Option<Self>,
        color: [u8; 4],
        mono: bool,
        fade: f32,
        blend: BlendMode,
    ) -> Option<Self> {
        let mut pose = sampled.unwrap_or_else(|| Self::original(frame));
        let rgb = [color[0], color[1], color[2]];
        pose.draw.spectrum = Some(blend);
        pose.draw.shader = mono.then_some(Shader::Monochrome(rgb));
        pose.tint = if mono {
            [1.; 3]
        } else {
            rgb.map(|c| c as f32 / 255.)
        };
        pose.alpha *= color[3] as f32 / 255. * fade.clamp(0., 1.);
        Some(pose)
    }

    pub(crate) fn tint(frame: &FrameScript) -> [f32; 3] {
        color(frame).map(|c| c / 255.)
    }

    /// Add the instance angle to the sampled ANI rotation about the sprite
    /// anchor. Preserve an unsampled frame's original fast path at zero.
    pub fn with_added_angle(
        frame: &FrameScript,
        sampled: Option<Self>,
        angle_rad: f64,
    ) -> Option<Self> {
        let angle = angle_rad as f32;
        if angle == 0. || !angle.is_finite() {
            return sampled;
        }
        let mut pose = sampled.unwrap_or_else(|| Self::original(frame));
        pose.angle += angle;
        Some(pose)
    }

    pub fn interpolate(
        motion: &MotionScript,
        index: usize,
        elapsed_ms: f64,
        duration_ms: f64,
        looped: bool,
    ) -> Option<Self> {
        let elapsed = elapsed_ms.trunc() as f32;
        let duration = duration_ms as f32;
        if !(elapsed > 0. && elapsed < duration) {
            return None;
        }
        let start = motion.frames.get(index)?;
        let tween = start.events.iter().any(|e| {
            e.tag == "interpolation" && e.args.first().and_then(|a| a.as_i64()) == Some(1)
        });
        let end = motion
            .frames
            .get(index + 1)
            .or_else(|| if looped { motion.frames.first() } else { None })?;
        if start.images.is_empty()
            || start.images.len() != end.images.len()
            || start
                .images
                .iter()
                .zip(&end.images)
                .any(|(a, b)| a.path.contains('%') != b.path.contains('%'))
        {
            return None;
        }
        let shader = Shader::interpolate(start, end, elapsed / duration);
        if !tween {
            return shader.map(|s| {
                let mut pose = Self::original(start);
                pose.draw.shader = Some(s);
                pose
            });
        }
        // Match the original float32 order and truncation for image
        // coordinates and byte channels. Keep scale and angle fractional.
        let mix = |a: f32, b: f32| (b - a) * elapsed / duration + a;
        let a = color(start);
        let b = color(end);
        let opacity = |f: &FrameScript| (f.alpha * 255.).round();
        Some(Self {
            offset: std::array::from_fn(|i| mix(start.offset[i], end.offset[i]).trunc()),
            scale: std::array::from_fn(|i| mix(start.scale[i], end.scale[i])),
            angle: mix(start.rotation_rad, end.rotation_rad),
            alpha: mix(opacity(start), opacity(end)).trunc() / 255.,
            tint: std::array::from_fn(|i| mix(a[i], b[i]).trunc() / 255.),
            draw: DrawOptions {
                shader,
                ..Default::default()
            },
        })
    }
}

fn color(frame: &FrameScript) -> [f32; 3] {
    let Some(tint) = frame.events.iter().find(|e| e.tag == "rgba") else {
        return [255.; 3];
    };
    std::array::from_fn(|i| tint.args.get(i).and_then(|v| v.as_i64()).unwrap_or(255) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_script::{FrameImage, Value, ast::NumberValue, model::EventScript};

    fn number(i: u8) -> Value {
        Value::Number(NumberValue {
            raw: i.to_string(),
            value: i.into(),
            unit: None,
        })
    }
    fn motion() -> MotionScript {
        let image = FrameImage {
            path: "effect.img".into(),
            index: 0,
        };
        let start = FrameScript {
            duration_ms: 200.,
            offset: [-13., 26.],
            scale: [1., 0.5],
            rotation_rad: 0.1,
            alpha: 0.,
            images: vec![image.clone()],
            events: vec![
                EventScript {
                    tag: "interpolation".into(),
                    args: vec![number(1)],
                    fields: vec![],
                },
                EventScript {
                    tag: "rgba".into(),
                    args: vec![number(0), number(255), number(155), number(0)],
                    fields: vec![],
                },
            ],
            ..Default::default()
        };
        let end = FrameScript {
            index: 1,
            duration_ms: 0.,
            offset: [4., -13.],
            scale: [0.2, 1.5],
            rotation_rad: 0.5,
            alpha: 1.,
            images: vec![FrameImage { index: 2, ..image }],
            ..Default::default()
        };
        MotionScript {
            frames: vec![start, end],
            ..Default::default()
        }
    }

    #[test]
    fn explicit_spectrum_blend_does_not_change_normal_trails_or_the_original() {
        let m = motion();
        let f = &m.frames[0];
        let rgba = [20, 130, 240, 255];
        let original = FrameTransform::original(f);
        let plain = FrameTransform::with_spectrum(f, None, rgba, true, 0.5).unwrap();
        let dodge =
            FrameTransform::with_spectrum_blend(f, None, rgba, true, 0.5, BlendMode::Additive)
                .unwrap();
        assert_eq!(original.draw.spectrum, None);
        assert_eq!(plain.draw.spectrum, Some(BlendMode::Normal));
        assert_eq!(dodge.draw.spectrum, Some(BlendMode::Additive));
        assert_eq!(plain.draw.shader, dodge.draw.shader);
        assert_eq!(plain.alpha, original.alpha * 0.5);
        assert_eq!(dodge.alpha, plain.alpha);
    }

    #[test]
    fn instance_rotation_preserves_keyframe_and_interpolated_channels() {
        let m = motion();
        let frame = &m.frames[0];
        let sample = FrameTransform::interpolate(&m, 0, 50., 100., false).unwrap();
        for zero in [0., -0.] {
            assert_eq!(FrameTransform::with_added_angle(frame, None, zero), None);
            assert_eq!(
                FrameTransform::with_added_angle(frame, Some(sample), zero),
                Some(sample)
            );
        }
        let key = FrameTransform::with_added_angle(frame, None, 0.75).unwrap();
        assert_eq!(key.angle, frame.rotation_rad + 0.75);
        assert_eq!(key.offset, frame.offset);
        assert_eq!(key.scale, frame.scale);
        assert_eq!(key.alpha, frame.alpha);
        assert_eq!(key.tint, [0., 1., 155. / 255.]);
        assert_eq!(
            FrameTransform::with_added_angle(frame, Some(sample), -0.75),
            Some(FrameTransform {
                angle: sample.angle - 0.75,
                ..sample
            })
        );
        assert_eq!(frame.rotation_rad, 0.1);
    }

    #[test]
    fn sampled_frame_uses_the_retimed_clock_and_a_zero_delay_endpoint() {
        let m = motion();
        let pose = FrameTransform::interpolate(&m, 0, 50.9, 100., false).unwrap();
        assert_eq!(pose.offset, [-4., 6.]);
        assert_eq!(pose.scale, [0.6, 1.]);
        assert_eq!(pose.angle, 0.3);
        assert_eq!(pose.alpha, 127. / 255.);
        assert_eq!(pose.tint, [127. / 255., 1., 205. / 255.]);
        assert_eq!(m.frames[0].alpha, 0.);
        assert_eq!(m.frames[0].images[0].index, 0);
    }
    #[test]
    fn no_blending_across_empty_frames_holds_or_unmarked_cels() {
        let mut m = motion();
        for ms in [-1., 0., 0.9, 100., 155.] {
            assert!(FrameTransform::interpolate(&m, 0, ms, 100., false).is_none());
        }
        m.frames.reverse();
        assert!(FrameTransform::interpolate(&m, 1, 30., 100., true).is_some());
        assert!(FrameTransform::interpolate(&m, 1, 30., 100., false).is_none());
        m.frames[0].images.clear();
        assert!(FrameTransform::interpolate(&m, 1, 30., 100., true).is_none());
        let mut m = motion();
        m.frames[0].events.clear();
        assert!(FrameTransform::interpolate(&m, 0, 30., 100., false).is_none());
    }
}
