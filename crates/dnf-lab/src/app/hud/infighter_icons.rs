//! Shortcut overlays for Tension. The skill book uses the original art.
use super::*;

pub(super) fn shortcut_tone(w: &dnf_sim::world::World, key: SkillKey, edit: bool) -> IconTone {
    if edit {
        IconTone::Normal
    } else if dnf_skills::infighter_missing_target(w, key) {
        IconTone::Disabled
    } else if charged(w, key) {
        IconTone::Charged
    } else {
        IconTone::Normal
    }
}

// [custom over icon] ATSkillIcon.img 57 -1. This is a permanent
// overlay, including on the darkened shortcut during cooldown.
pub(super) fn fist(key: SkillKey) -> bool {
    (key.job, key.branch) == (14, 5) && matches!(key.id, 297 | 300 | 305 | 309 | 311 | 312 | 313)
}

pub(super) fn charged(w: &dnf_sim::world::World, key: SkillKey) -> bool {
    // CN 7142 W/E/R/T change together. Alt (313) keeps the yellow icon.
    // 297 and 300 are absent from the recorded bar.
    (key.job, key.branch) == (14, 5)
        && matches!(key.id, 305 | 309 | 311 | 312)
        && w.flag("infighterAggressive")
}

// Approximate the captured orange ramp before filtering. The atlas and
// the normal (skill book) texture both keep their original colors.
pub(super) fn tint(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let y = 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
        p[0] = (2.2 * y).round() as u8;
        p[1] = (0.396 * y).max(1.3 * y - 135.).round() as u8;
        p[2] = (2.2 * y - 406.).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario, Session};

    fn key(id: u32) -> SkillKey {
        SkillKey::new(14, 5, id)
    }

    #[test]
    fn texture_cache_separates_book_charged_and_overlay_without_loading_more_atlases() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let ctx = egui::Context::default();
        let lib = test_library(&root);
        let skill = six_profession_catalog().find(key(309)).unwrap();
        let mut icons = Icons::default();
        let normal = icons.get(&ctx, &lib, skill).unwrap();
        let path = skill.icon.0.as_str();
        let hot = icons
            .texture(&ctx, &lib, path, skill.icon.1, IconTone::Charged)
            .unwrap();
        let gray = icons
            .texture(&ctx, &lib, path, skill.icon.1, IconTone::Disabled)
            .unwrap();
        let badge = icons
            .texture(&ctx, &lib, path, 57, IconTone::Normal)
            .unwrap();
        assert_ne!(normal, gray);
        assert_ne!(hot, gray);
        assert_ne!(normal, hot);
        assert_ne!(normal, badge);
        assert_eq!(icons.get(&ctx, &lib, skill), Some(normal));
        assert_eq!(
            icons.texture(&ctx, &lib, path, skill.icon.1, IconTone::Charged),
            Some(hot)
        );
        assert_eq!(icons.atlases.len(), 1);
        assert_eq!(icons.textures.len(), 4);
        let atlas = icons.atlases[path].as_ref().unwrap();
        let fist = atlas.render_frame(57, 0).unwrap();
        assert_eq!((fist.width, fist.height), (28, 28));
        let opaque = fist
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, p)| p[3] > 0)
            .map(|(i, _)| (i % 28, i / 28))
            .collect::<Vec<_>>();
        assert!(opaque.len() > 20);
        assert!(opaque.iter().all(|&(x, y)| x < 11 && y >= 16));
    }

    #[test]
    fn seven_fist_badges_and_four_observed_color_changes_have_distinct_scopes() {
        let mut scenario = Scenario::new(key(309), 0).unwrap();
        scenario.inputs.clear();
        let mut s =
            Session::new(std::sync::Arc::new(Media::embedded().unwrap()), scenario).unwrap();
        let colored = |s: &Session| {
            (285..=316)
                .filter(|id| charged(s.world(), key(*id)))
                .collect::<Vec<_>>()
        };
        let badges = (285..=316).filter(|id| fist(key(*id))).collect::<Vec<_>>();
        assert_eq!(badges, [297, 300, 305, 309, 311, 312, 313]);
        assert!(colored(&s).is_empty());
        assert!(s.press_skill(key(315), 0));
        s.advance(4180.);
        assert!(s.world().flag("infighterAggressive"));
        assert_eq!(colored(&s), [305, 309, 311, 312]);
        for other in [SkillKey::new(14, 4, 309), SkillKey::new(4, 5, 305)] {
            assert!(!charged(s.world(), other));
            assert!(!fist(other));
        }
        assert!(s.press_skill(key(309), 0));
        s.advance(1550.);
        assert_eq!(colored(&s), [305, 309, 311, 312]);
        s.advance(5400.);
        assert!(colored(&s).is_empty());
        assert!(fist(key(309)));
    }

    #[test]
    fn body_blow_is_gray_only_on_the_awakened_shortcut_without_a_target() {
        let media = std::sync::Arc::new(Media::embedded().unwrap());
        for (dx, level, tone) in [
            (Some(400), 1, IconTone::Normal),
            (Some(401), 1, IconTone::Disabled),
            (None, 0, IconTone::Normal),
            (None, 1, IconTone::Disabled),
        ] {
            let mut scene = Scenario::new(key(294), 0).unwrap();
            scene.inputs.clear();
            scene.options["targets"] = match dx {
                Some(x) => serde_json::json!([{"dx": x}]),
                None => serde_json::json!([]),
            };
            scene.options["passives"] = serde_json::json!({"314": level});
            let s = Session::new(media.clone(), scene).unwrap();
            assert_eq!(shortcut_tone(s.world(), key(294), false), tone);
            assert_eq!(shortcut_tone(s.world(), key(294), true), IconTone::Normal);
            assert_eq!(shortcut_tone(s.world(), key(295), false), IconTone::Normal);
        }
    }

    #[test]
    fn target_gate_has_a_separate_gray_texture_and_keeps_the_icon_alpha() {
        // K197 / K198 and K204 / K205. Pixels sampled on the same S slot.
        let mut pixels = [149, 98, 16, 255, 255, 247, 107, 173, 140, 74, 9, 0];
        IconTone::Disabled.apply(&mut pixels);
        for (rgb, observed) in [(&pixels[..3], 77u8), (&pixels[4..7], 171u8)] {
            assert_eq!(rgb[0], rgb[1]);
            assert_eq!(rgb[0], rgb[2]);
            assert!(rgb[0].abs_diff(observed) <= 3);
        }
        assert_eq!((pixels[3], pixels[7]), (255, 173));
        assert_eq!(&pixels[8..], &[140, 74, 9, 0]);
    }

    #[test]
    fn orange_ramp_retains_alpha_and_leaves_clear_pixels_alone() {
        let mut pixels = [
            24, 24, 24, 255, 99, 69, 0, 173, 255, 247, 107, 255, 136, 97, 0, 0,
        ];
        tint(&mut pixels);
        assert_eq!(
            pixels,
            [
                53, 10, 0, 255, 155, 28, 0, 173, 255, 175, 119, 255, 136, 97, 0, 0
            ]
        );
    }
}
