use super::{Session, StageView};
use dnf_render::FrameTransform;
use dnf_script::BlendMode;

impl<'a> StageView<'a> {
    pub(super) fn draw_spectrum(&mut self, session: &'a Session) {
        let world = session.world();
        for image in world.afterimages() {
            let Some(motion) = self.scripts.motion(&image.path) else {
                continue;
            };
            let index = image.frame as usize;
            let Some(frame) = motion.frames.get(index) else {
                continue;
            };
            // Expand only a sampled body through the normal costume path.
            // Static ALS effects and attached objects have their own clocks.
            if !frame.images.iter().any(|im| im.path.contains('%')) {
                continue;
            }
            let sample = FrameTransform::interpolate(
                motion,
                index,
                image.elapsed_ms,
                image.duration_ms,
                image.looped,
            );
            let blend = motion.frames[0]
                .events
                .iter()
                .find(|event| event.tag == "spectrum effect")
                .and_then(|event| event.args.first()?.as_str())
                .and_then(BlendMode::from_graphic_effect)
                .unwrap_or_default();
            let Some(transform) = FrameTransform::with_spectrum_blend(
                frame,
                sample,
                image.color,
                image.mono,
                image.fade(world.now()),
                blend,
            ) else {
                continue;
            };
            self.sprite(
                motion,
                image.frame,
                image.pose,
                image.scale,
                Some(transform),
            );
        }
    }
}
