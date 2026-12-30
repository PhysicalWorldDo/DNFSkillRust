use super::*;
use dnf_sim::world::World;

impl<'a> StageView<'a> {
    pub(in crate::app::scene) fn infighter_screen(&mut self, w: &World) -> Vec<SceneSprite<'a>> {
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5)
            || !w.flag("infighterAggressive")
            || w.actor().hp <= 0
            || CutIn::sample(w).hide_room
        {
            return Vec::new();
        }
        // K70 idle: ScreenStart and both ScreenLoop layers start together.
        // At 2560 x 1440 the first tile is at (36, -216) and the loop
        // keeps its 1.34 scale. Each ANI mirrors its own left half.
        let ms = (w.time() - w.var("infighterReleaseStart")).max(0.);
        let mut view = StageView::new(self.scripts, self.room, None);
        let pose = Pose {
            x: 0.,
            y: 0.,
            z: 0.,
            dir: 1,
        };
        for (part, repeat) in [("loop", true), ("start", false)] {
            if !repeat && ms >= 420. {
                continue;
            }
            let path =
                format!("character/priest/effect/animation/attension/attensionscreen{part}_00.ani");
            let Some(clip) = self.scripts.motion(&path) else {
                self.warning
                    .get_or_insert_with(|| format!("缺少战意屏幕动画 {path}"));
                continue;
            };
            view.timed_layer(clip, pose, ms, 1., repeat);
        }
        if self.warning.is_none() {
            self.warning = view.warning;
        }
        let [width, height] = self.room.canvas.map(|n| n as f32);
        for sp in &mut view.sprites {
            sp.anchor = [width / 2., height / 2.];
            sp.scale = height / 600.;
        }
        view.sprites
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn passive_fill_anchors_both_screen_edges_and_spending_keeps_the_same_clock() {
        let media = Arc::new(Media::embedded().unwrap());
        let key = SkillKey::new(14, 5, 311);
        let mut sc = Scenario::new(key, 1).unwrap();
        sc.inputs.clear();
        let mut s = Session::new(media.clone(), sc).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            view_scale: 1.,
            ..Default::default()
        };
        let sample = |s: &Session, frames: &[u32]| {
            let mut view = StageView::new(&media.scripts, &room, None);
            let items = view.infighter_screen(s.world());
            assert!(view.warning.is_none(), "{:?}", view.warning);
            let seen: Vec<_> = items.iter().map(|sp| sp.frame_index).collect();
            assert_eq!(seen, frames, "at {}", s.world().time());
            for sp in items {
                assert_eq!(sp.anchor, [1280., 720.]);
                assert_eq!(sp.scale, 2.4);
                assert_eq!(sp.facing, 1);
                assert!(sp.motion.id.contains("attensionscreen"));
                assert!(sp.avatar.is_none());
            }
        };
        sample(&s, &[]);
        s.advance(35090.);
        sample(&s, &[1, 1, 1]);
        s.advance(370.);
        sample(&s, &[7, 7]);
        assert!(s.press_skill(key, 1));
        s.advance(180.);
        sample(&s, &[10, 10]);
        s.advance(420.);
        sample(&s, &[0, 0]);
        s.advance(6300.);
        sample(&s, &[]);
        s.reset();
        sample(&s, &[]);
    }
}
