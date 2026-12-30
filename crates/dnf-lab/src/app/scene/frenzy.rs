use super::*;
use dnf_render::FrameTransform;
use dnf_sim::world::World;

const AURA: &str = "character/swordman/effect/animation/frenzy/buff.ani";

impl<'a> StageView<'a> {
    pub(super) fn frenzy(&mut self, w: &World, body_start: usize) {
        let key = w.selection().key;
        if (key.job, key.branch) != (0, 3) || w.actor().hp <= 0 {
            return;
        }
        let elapsed = w.buffs().get("frenzy").map(|b| w.time() - b.start);
        let alpha = if let Some(ms) = elapsed {
            // 7142: the red wash pulses between 40 and 80 every second,
            // independently of both the body and the 800 ms particle loop.
            (40. + 0.08 * (ms.rem_euclid(1000.) - 500.).abs()) as u8
        } else if let Some(t) = w.active().filter(|t| t.skill() == 76 && t.index == 0) {
            (255. * (1. - t.fraction())) as u8
        } else {
            return;
        };
        for sprite in &mut self.sprites[body_start..] {
            let frame = &sprite.motion.frames[sprite.frame_index as usize];
            if frame.images.iter().any(|im| im.path.contains('%')) {
                sprite.transform = Some(FrameTransform::with_avatar_overlay(
                    frame,
                    sprite.transform,
                    [255, 0, 0, alpha],
                ));
            }
        }
        if let Some(ms) = elapsed {
            self.resident_layer(Resident {
                pose: self.movement.unwrap_or(w.actor().pose),
                path: AURA,
                frame: None,
                elapsed: ms,
                separate: None,
            });
        }
    }
}
