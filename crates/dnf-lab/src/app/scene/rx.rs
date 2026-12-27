//! The two independent 5:1:27 recordings show a constant per-layer
//! opacity on IMG 10 and 11. Preserve the ANI offsets and interpolation.
use super::{MotionScript, ResourceLibrary, Sample, SkillKey, StageView, Track, draw_available};
use dnf_render::{FrameTransform, RenderError, RgbaCanvas, cpu::draw_rx_overlay, draw_sprites};

const BODY: &str = "monster/character/atgunner/rx78_ani/boom.ani";
const OVERLAY: &str = "monster/character/atgunner/rx78_ani/boomeffect.ani";
const DEVICE_BODY: &str = "monster/gunner/robot/rx78_ani/boom.ani";
const DEVICE_OVERLAY: &str = "monster/gunner/robot/rx78_ani/boomeffect.ani";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Source {
    SetRobot,
    Device,
}

pub(super) fn source(track: &Track) -> Option<Source> {
    identify(track.request().key, &track.motion.clock.path, track.frame)
}

fn identify(key: SkillKey, path: &str, frame: i32) -> Option<Source> {
    match (path, frame) {
        (BODY, 4 | 5) if key == SkillKey::new(5, 1, 27) => Some(Source::SetRobot),
        (DEVICE_BODY, 4 | 5) if key == SkillKey::new(2, 3, 27) => Some(Source::Device),
        _ => None,
    }
}

pub(super) fn is_overlay(motion: &MotionScript, sample: Sample<'_>) -> bool {
    matches!(sample.frame, 1 | 2)
        && matches!(
            (sample.rx, motion.id.as_str()),
            (Some(Source::SetRobot), OVERLAY) | (Some(Source::Device), DEVICE_OVERLAY)
        )
}

// Keep the original draw order and the same override on a missing-image
// retry. All ordinary sprites use the existing compositor without a flag.
pub(super) fn draw(
    canvas: &mut RgbaCanvas,
    library: &ResourceLibrary,
    scene: &StageView<'_>,
    retry: bool,
) -> Result<(), RenderError> {
    let mut start = 0;
    for end in scene
        .rx_overlays
        .iter()
        .copied()
        .chain([scene.sprites.len()])
    {
        let ordinary = &scene.sprites[start..end];
        if !ordinary.is_empty() {
            if retry {
                draw_available(canvas, library, ordinary);
            } else {
                draw_sprites(canvas, library, ordinary)?;
            }
        }
        if let Some(sprite) = scene.sprites.get(end) {
            let result = draw_rx_overlay(canvas, library, sprite);
            if !retry {
                result?;
            }
        }
        start = end + 1;
    }
    Ok(())
}

pub(super) fn opacity(
    motion: &MotionScript,
    sample: Sample<'_>,
    transform: Option<FrameTransform>,
) -> Option<FrameTransform> {
    if sample.rx != Some(Source::SetRobot)
        || !matches!(
            (motion.id.as_str(), sample.frame),
            (BODY, 4 | 5) | (OVERLAY, 1 | 2)
        )
    {
        return transform;
    }
    let frame = motion.frames.get(sample.frame as usize)?;
    Some(self::transform(frame, transform))
}

fn transform(frame: &dnf_script::FrameScript, sampled: Option<FrameTransform>) -> FrameTransform {
    let mut pose = sampled.unwrap_or(FrameTransform {
        offset: frame.offset,
        scale: frame.scale,
        angle: frame.rotation_rad,
        tint: [1.; 3],
        alpha: frame.alpha,
        draw: Default::default(),
    });
    // Override before scene.sprite filters the overlay's zero-alpha key.
    pose.alpha = 100. / 255.;
    pose
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_script::{FrameImage, FrameScript, RoomScript, ScriptSet};

    #[test]
    fn only_the_two_observed_skill_and_motion_pairs_qualify() {
        let female = SkillKey::new(5, 1, 27);
        let male = SkillKey::new(2, 3, 27);
        for frame in [4, 5] {
            assert_eq!(identify(female, BODY, frame), Some(Source::SetRobot));
            assert_eq!(identify(male, DEVICE_BODY, frame), Some(Source::Device));
            assert_eq!(identify(male, BODY, frame), None);
            assert_eq!(identify(female, DEVICE_BODY, frame), None);
            assert_eq!(identify(SkillKey::new(5, 2, 27), BODY, frame), None);
            assert_eq!(identify(SkillKey::new(2, 3, 120), DEVICE_BODY, frame), None);
        }
        assert_eq!(identify(female, BODY, 3), None);
        assert_eq!(identify(male, DEVICE_BODY, 6), None);
    }

    #[test]
    fn zero_alpha_key_is_resolved_before_filtering_and_cache_tracks_override() {
        use super::super::RecordedScene;
        let scripts = ScriptSet::default();
        let room = RoomScript::default();
        let overlay = |path: &str, alpha| MotionScript {
            id: path.into(),
            frames: vec![
                FrameScript {
                    images: vec![FrameImage {
                        path: "test.img".into(),
                        index: 11
                    }],
                    scale: [1.; 2],
                    alpha,
                    ..Default::default()
                };
                3
            ],
            ..Default::default()
        };
        let female = overlay(OVERLAY, 0.);
        let male = overlay(DEVICE_OVERLAY, 0.45);
        let mut view = StageView::new(&scripts, &room, None);
        let clock = dnf_sim::Clip {
            path: OVERLAY.into(),
            frames: vec![],
            duration_ms: 450.,
            looped: false,
        };
        let mut s = Sample {
            frame: 2,
            ms: 200.,
            clock: &clock,
            p: dnf_sim::Pose {
                x: 0.,
                y: 0.,
                z: 0.,
                dir: 1,
            },
            scale: 1.,
            rate: 1.,
            separate: None,
            rx: None,
        };
        view.layer_sprite(&female, s, 0.);
        assert!(view.sprites.is_empty() && view.rx_overlays.is_empty());
        s.rx = Some(Source::SetRobot);
        view.layer_sprite(&female, s, 0.);
        assert_eq!(view.sprites[0].transform.unwrap().alpha, 100. / 255.);
        view.layer_sprite(&male, s, 0.);
        assert!(view.sprites[1].transform.is_none());
        assert_eq!(view.rx_overlays, [0]);
        s.rx = Some(Source::Device);
        view.layer_sprite(&male, s, 0.);
        assert!(view.sprites[2].transform.is_none());
        assert_eq!(view.rx_overlays, [0, 2]);
        let mut cache = RecordedScene::default();
        assert!(!cache.unchanged(Default::default(), &view));
        assert!(cache.unchanged(Default::default(), &view));
        view.rx_overlays.pop();
        assert!(!cache.unchanged(Default::default(), &view));
    }

    #[test]
    fn female_uses_observed_opacity_but_keeps_interpolated_geometry() {
        let f = FrameScript {
            alpha: 0.,
            offset: [-30., -81.],
            ..Default::default()
        };
        let pose = FrameTransform {
            offset: [-28., -81.],
            scale: [1.07; 2],
            angle: 0.,
            tint: [1.; 3],
            alpha: 0.5,
            draw: Default::default(),
        };
        let b = transform(&f, Some(pose));
        assert_eq!(b.alpha, 100. / 255.);
        assert_eq!(b.offset, pose.offset);
        assert_eq!(b.scale, pose.scale);
        let a = transform(&f, None);
        assert_eq!(a.alpha, 100. / 255.);
        assert_eq!(a.offset, f.offset);
    }
}
