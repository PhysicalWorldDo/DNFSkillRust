use super::*;

const ROOT: &str = "character/priest/effect/animation/attension/attension";

impl<'a> StageView<'a> {
    fn tension_layer(&mut self, id: &str, pose: Pose, ms: f64, repeat: bool) {
        let path = format!("{ROOT}{id}.ani");
        let Some(motion) = self.scripts.motion(&path) else {
            self.warning
                .get_or_insert_with(|| format!("缺少战意效果 {path}"));
            return;
        };
        self.timed_layer(motion, pose, ms, 1., repeat);
    }

    pub(in crate::app::scene) fn infighter_aura(&mut self, session: &'a Session, front: bool) {
        let w = session.world();
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5)
            || !w.flag("infighterAggressive")
            || w.actor().hp <= 0
            || CutIn::sample(w).hide_room
        {
            return;
        }
        // K13 (W) and C43 (315) both use NewAuraA. K14 (R) starts
        // NewAuraB at its own frame zero. Returning to idle resumes
        // neither the first pair nor the cast that activated it.
        let spent = w.flag("infighterTensionSpent");
        let start = if spent {
            w.var("infighterTensionSpendStart")
        } else {
            w.var("infighterReleaseStart")
        };
        let layer = match (spent, front) {
            (false, false) => "auraaback_00",
            (false, true) => "auraafront_00",
            (true, false) => "aurabback_00",
            (true, true) => "aurabfront_00",
        };
        self.tension_layer(
            layer,
            self.movement.unwrap_or(w.actor().pose),
            w.time() - start,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn release_and_first_spend_choose_independent_aura_pairs_on_the_actor() {
        let media = Arc::new(Media::embedded().unwrap());
        let room = RoomScript {
            view_scale: 1.,
            ..Default::default()
        };
        let key = SkillKey::new(14, 5, 315);
        let mut scene = Scenario::new(key, 0).unwrap();
        scene.inputs.clear();
        let mut s = Session::new(media.clone(), scene).unwrap();
        let sample = |s: &Session, pair: Option<(&str, u32)>| {
            let mut view = StageView::new(&media.scripts, &room, None);
            view.infighter_aura(s, false);
            view.infighter_aura(s, true);
            assert!(view.warning.is_none(), "{:?}", view.warning);
            let a: Vec<_> = view
                .sprites
                .iter()
                .filter(|p| p.motion.id.contains("attensionaura"))
                .collect();
            let Some((which, frame)) = pair else {
                assert!(a.is_empty());
                return;
            };
            assert_eq!(a.len(), 2);
            for (item, side) in a.iter().zip(["back", "front"]) {
                assert!(
                    item.motion
                        .id
                        .ends_with(&format!("aura{which}{side}_00.ani"))
                );
                assert_eq!(item.frame_index, frame);
                assert!((item.anchor[0] - s.world().actor().pose.x as f32).abs() < 0.01);
            }
        };
        sample(&s, None);
        assert!(s.press_skill(key, 0));
        s.advance(2450.);
        sample(&s, Some(("a", 0)));
        s.advance(120.);
        sample(&s, Some(("a", 2)));
        assert!(s.press_skill(SkillKey::new(14, 5, 309), 0));
        s.advance(190.);
        sample(&s, Some(("b", 3)));
        s.advance(1200.);
        sample(&s, Some(("b", 3)));
        s.advance(6400.);
        sample(&s, None);
        s.reset();
        sample(&s, None);
    }
}
