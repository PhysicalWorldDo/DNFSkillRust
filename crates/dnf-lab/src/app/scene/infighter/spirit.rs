//! Body Spirit Become One uses the local character's third awakening
//! illustration behind the actor. The vertical reveal has its own UI
//! clock. It neither consumes tension nor waits for another attack.
use super::*;
use dnf_render::cpu::plan::CanvasLayer;
use dnf_sim::world::World;

const FIGURE: &str = "cn/interface2/awakening3/awakening3_cha/awakening3_cha.img";
const HALF: i32 = 176;
const HEIGHT: u32 = 576;

// SPIRIT230, 232 and 234: on a 60 Hz presentation clock the vertical
// wipe steps every 3, 3, 4 updates. The last sliver fades on the next
// update. This is independent of action rate, hit stop and the UI FPS.
fn ui_phase(age: f64) -> Option<u32> {
    if !(80. ..1030.).contains(&age) {
        return None;
    }
    let ticks = ((age - 80.) * 0.06).floor() as u32;
    Some((ticks / 10) * 3 + (ticks % 10 / 3).min(2))
}

fn portrait_y(phase: f32) -> f32 {
    // Fast ease out into a slow drift, then accelerate out of the mask.
    let rise = ((5. - phase) / 3.).max(0.);
    let leave = (phase - 13.).max(0.);
    88. - 3.25 * phase + 116. * rise.powi(3) - 9.5 * leave.powi(3)
}

fn smooth(value: f32) -> f32 {
    let u = value.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Backdrop {
    dir: i32,
    phase: u32,
}

impl Backdrop {
    pub(super) fn sample(w: &World) -> Option<Self> {
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) || w.actor().hp <= 0 {
            return None;
        }
        Some(Self {
            phase: ui_phase(w.time() - w.last_cast_start(299)?)?,
            dir: w.last_cast_pose(299)?.dir,
        })
    }

    fn project(
        &self,
        lib: &ResourceLibrary,
        [width, height]: [u32; 2],
        x: f32,
    ) -> Result<CanvasLayer, dnf_render::RenderError> {
        let figure = lib.render_image_frame_shared(FIGURE, 66, 0)?;
        // This panel uses the 1024 x 576 viewport. The body and totem
        // remain on their 600-line world projection.
        let scale = (height as f32 / HEIGHT as f32).min(width as f32 / 1024.);
        let anchor = [
            x - HALF as f32 * scale,
            (height as f32 - HEIGHT as f32 * scale) * 0.5,
        ];
        let mut pixels = RgbaCanvas::new((HALF * 2) as u32, HEIGHT, [0; 4]);
        let phase = self.phase as f32;
        let top = portrait_y(phase).round() as i32;
        let open = smooth(phase / 3.).min(smooth((17. - phase) / 3.));
        let entry = 1. - smooth(phase / 5.);
        let exit = smooth((phase - 13.) / 3.);
        let veil = ((phase + 1.) * 0.45).min(1.) * (1. - smooth((phase - 14.) / 3.5));
        let mut light = Vec::with_capacity((HALF * 2) as usize);
        for col in -HALF..HALF {
            let x = col as f32 + 0.5;
            let edge = smooth((167. - (x + 4.).abs()) / 76.);
            let narrow = ((x + 55.) / 8.).powi(2);
            let far = ((x - 66.) / 10.).powi(2);
            let flash = (1. - smooth((phase - 7.) / 4.)) * smooth((phase - 1.) / 3.);
            let ray = (-narrow).exp() * flash + (-far).exp() * (0.48 + 0.52 * flash);
            // The bars open across the illustration, leaving a dim
            // violet curtain in the gaps during entry and withdrawal.
            let wave = (x * 0.1).sin() * 0.52 + (x * 0.33).sin() * 0.22 + (x * 0.79).sin() * 0.12;
            let reveal = smooth((open - 0.43 + wave * (entry + exit)) * 2.5);
            let haze = (1. - ((x - 82.) / 103.).abs()).max(0.);
            light.push((edge, ray, reveal, haze));
        }
        for (row, line) in pixels.rgba.chunks_exact_mut(HALF as usize * 8).enumerate() {
            let y = row as f32 / HEIGHT as f32;
            let shade = smooth(y);
            // render_image_frame_shared returns the full IMG canvas.
            // The measured alignment uses the first row of the crop.
            let sy = row as i32 - top + figure.frame.y;
            let sky = 0.93 + 0.07 * (phase * 0.44 + y).sin();
            for (col, dst) in line.chunks_exact_mut(4).enumerate() {
                // [flip type] 1. Use the original facing even if an input
                // turns the actor after recovery but before the wipe ends.
                let u = if self.dir == 1 {
                    light.len() - 1 - col
                } else {
                    col
                };
                let (edge, ray, reveal, haze) = light[u];
                if edge == 0. {
                    continue;
                }
                // The reference is cropped to 794 x 559. Its centre of
                // interest is 263px from the left edge, not half its width.
                let sx = u as i32 - HALF + 263 + figure.frame.x;
                let mut bg = [
                    118. * sky + 42. * haze - 18. * shade,
                    76. * sky + 53. * haze - 28. * shade,
                    255. - 19. * shade,
                ];
                if (0..figure.width as i32).contains(&sx) && (0..figure.height as i32).contains(&sy)
                {
                    let ix = (sy as usize * figure.width as usize + sx as usize) * 4;
                    let src = &figure.rgba[ix..ix + 4];
                    let opacity = src[3] as f32 / 255.;
                    let strength = 0.84 - 0.30 * shade;
                    let tint = [14. + 8. * shade, 11. + 6. * shade, 33. + 30. * shade];
                    for c in 0..3 {
                        let color = src[c] as f32 * strength + tint[c];
                        bg[c] += opacity * (color - bg[c]);
                    }
                }
                for c in 0..3 {
                    let bar = [44., 39., 78.][c] * (1. - shade * 0.14);
                    let lit = bg[c] + ray * [79., 37., 108.][c];
                    dst[c] = (bar + (lit - bar) * reveal).round() as u8;
                }
                dst[3] = (255. * edge * veil).round() as u8;
            }
        }
        Ok(CanvasLayer::new(pixels, anchor, scale))
    }
}

// The wipe advances only 18 times. Keep the projected surface while the
// camera, facing and phase agree, including its shared GPU image identity.
#[derive(Default)]
pub(in crate::app::scene) struct Cache {
    panel: Option<(Backdrop, [u32; 2], f32, Arc<CanvasLayer>)>,
}

impl Cache {
    fn project(
        &mut self,
        sample: Backdrop,
        lib: &ResourceLibrary,
        size: [u32; 2],
        x: f32,
    ) -> Result<Arc<CanvasLayer>, dnf_render::RenderError> {
        if let Some((last, canvas, anchor, panel)) = &self.panel
            && (*last, *canvas, *anchor) == (sample, size, x)
        {
            return Ok(panel.clone());
        }
        let panel = Arc::new(sample.project(lib, size, x)?);
        self.panel = Some((sample, size, x, panel.clone()));
        Ok(panel)
    }

    pub(in crate::app::scene) fn backdrop(
        &mut self,
        w: &World,
        lib: &ResourceLibrary,
        size: [u32; 2],
        x: f32,
    ) -> Result<Option<Arc<CanvasLayer>>, dnf_render::RenderError> {
        Backdrop::sample(w)
            .map(|sample| self.project(sample, lib, size, x))
            .transpose()
    }
}

impl<'a> StageView<'a> {
    pub(in crate::app::scene) fn infighter_emblem(
        &mut self,
        w: &World,
        feet: [f32; 2],
    ) -> Vec<SceneSprite<'a>> {
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) || w.actor().hp <= 0 {
            return Vec::new();
        }
        let (Some(cast), Some(buff)) =
            (w.last_cast_start(299), w.buffs().get("bodySpiritBecomeOne"))
        else {
            return Vec::new();
        };
        // The preset already has the status. Only a successful manual
        // application (or refresh) from this cast produces the three layers.
        if buff.start <= cast || buff.origin.request.key.id != 299 {
            return Vec::new();
        }
        // Six SPIRIT observations: the first white icon was visible at
        // 363–376 ms and cleared at 1371–1376 ms from entry. The world
        // marker is at 360 ms. Delay only the visual notification.
        let age = w.time() - buff.start - 13.;
        if !(0. ..1000.).contains(&age) {
            return Vec::new();
        }
        let mut sprites = Vec::with_capacity(3);
        let scale = self.room.view_scale;
        let anchor = [feet[0], feet[1] - (140. + w.actor().pose.z as f32) * scale];
        for path in [
            "common/commoneffect/animation/selfbuff_end.ani",
            "cn/common/commoneffect/animation/buffstarticonglow.ani",
            "cn/common/commoneffect/animation/bodyspiritbecomeone_buffstarticon.ani",
        ] {
            let Some(motion) = self.scripts.motion(path) else {
                self.warning
                    .get_or_insert_with(|| format!("缺少神体合一提示动画 {path}"));
                continue;
            };
            let Some(clock) = self.animations.clock(motion, 1.) else {
                continue;
            };
            if let Some(frame) = clock.frame_at(age, false) {
                sprites.push(SceneSprite {
                    motion,
                    frame_index: frame.frame as u32,
                    transform: None,
                    anchor,
                    facing: 1,
                    avatar: None,
                    scale,
                });
            }
        }
        sprites
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario, Session};
    use std::sync::{Arc, LazyLock};

    static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

    fn trial(dir: i32) -> Session {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 299), 0).unwrap();
        scene.inputs.clear();
        scene.options["dir"] = dir.into();
        Session::new(MEDIA.clone(), scene).unwrap()
    }

    #[test]
    fn overhead_icon_requires_a_real_refresh_and_has_its_own_tail() {
        let mut s = trial(-1);
        let room = RoomScript {
            view_scale: 2.4,
            canvas: [2560, 1440],
            ..Default::default()
        };
        let check = |s: &Session, x: f32, frame: Option<u32>, ring: Option<u32>| {
            let mut scene = StageView::new(&MEDIA.scripts, &room, None);
            let sprites = scene.infighter_emblem(s.world(), [x, 1075.]);
            assert!(scene.warning.is_none(), "{:?}", scene.warning);
            let expected = if frame.is_some() {
                2 + usize::from(ring.is_some())
            } else {
                0
            };
            assert_eq!(sprites.len(), expected, "time {}", s.world().time());
            for sp in &sprites {
                assert_eq!(sp.anchor, [x, 739.]);
                assert_eq!(sp.facing, 1);
                assert_eq!(sp.scale, 2.4);
                let im = &sp.motion.frames[sp.frame_index as usize].images[0];
                if sp.motion.id.ends_with("/selfbuff_end.ani") {
                    assert_eq!(Some(im.index), ring);
                } else {
                    assert_eq!(im.path, "cn/common/commoneffect/bufficon.img");
                    assert_eq!(Some(sp.frame_index), frame);
                    assert_eq!(
                        im.index,
                        if sp.motion.id.ends_with("glow.ani") {
                            0
                        } else {
                            168
                        }
                    );
                }
            }
        };
        let key = SkillKey::new(14, 5, 299);
        s.advance(490.);
        assert!(s.world().has("bodySpiritBecomeOne"));
        check(&s, 850., None, None);
        s.advance(4000.);
        assert!(s.press_skill(key, 0));
        s.input("A", false);
        let start = s.world().last_cast_start(299).unwrap();
        s.play_to(start + 355.);
        check(&s, 1213., None, None);
        s.play_to(start + 400.);
        check(&s, 1213., Some(0), Some(23));
        s.play_to(start + 550.);
        check(&s, 1213., Some(0), Some(26));
        s.play_to(start + 603.);
        check(&s, 1213., Some(1), Some(27));
        s.play_to(start + 735.);
        check(&s, 1213., Some(1), Some(29));
        s.play_to(start + 816.);
        s.drain_events();
        assert!(s.world().active().is_none());
        assert!(!s.press_skill(key, 0));
        s.input("right", true);
        s.play_to(start + 1333.);
        check(&s, 1398., Some(1), None);
        s.play_to(start + 1386.);
        check(&s, 1398., None, None);
        assert!(s.world().has("bodySpiritBecomeOne"));
        s.reset();
        s.advance(510.);
        check(&s, 1398., None, None);
    }

    #[test]
    fn only_an_accepted_manual_cast_starts_the_backdrop() {
        let mut s = trial(1);
        assert!(s.world().has("bodySpiritBecomeOne"));
        assert!(Backdrop::sample(s.world()).is_none());
        s.advance(4200.);
        let key = SkillKey::new(14, 5, 299);
        assert!(s.press_skill(key, 0));
        s.input("A", false);
        s.drain_events();
        let t = s.world().last_cast_start(299).unwrap();
        s.play_to(t + 70.);
        assert!(Backdrop::sample(s.world()).is_none());
        assert!(!CutIn::sample(s.world()).fade_room);
        s.play_to(t + 85.);
        assert_eq!(Backdrop::sample(s.world()).unwrap().phase, 0);
        assert!(CutIn::sample(s.world()).fade_room);
        s.play_to(t + 830.);
        assert!(s.world().active().is_none());
        let layers = CutIn::sample(s.world());
        assert!(layers.fade_room);
        assert!(!layers.hide_room && !layers.hide_targets);
        assert!(!s.press_skill(key, 0));
        s.input("left", true);
        s.advance(92.);
        assert_eq!(s.world().actor().pose.dir, -1);
        assert_eq!(Backdrop::sample(s.world()).unwrap().dir, 1);
        s.play_to(t + 1031.);
        assert!(Backdrop::sample(s.world()).is_none());
        assert!(!CutIn::sample(s.world()).fade_room);
        assert!(s.world().has("bodySpiritBecomeOne"));
        assert!(Backdrop::sample(trial(-1).world()).is_none());
    }

    #[test]
    fn the_sliding_figure_has_its_own_clock_and_leaves_the_center_clear_at_the_edges() {
        for (age, expected) in [
            (207., 197.),
            (264., 109.),
            (314., 80.),
            (550., 62.),
            (812., 46.),
            (881., 30.),
            (943., -37.),
        ] {
            let phase = ui_phase(age).unwrap();
            assert!((portrait_y(phase as f32) - expected).abs() <= 4., "{age}");
        }
        assert!(ui_phase(0.).is_none());
        assert!(ui_phase(1030.).is_none());
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn scene_cache_reuses_only_matching_portrait_projections() {
        let root = PathBuf::from(std::env::var_os("DNF_RESOURCE_ROOT").unwrap());
        let lib = ResourceLibrary::open_embedded(&PackDirs::defaults(&root)).unwrap();
        let mut cache = Cache::default();
        let size = [1024, 576];
        let phase = Backdrop { dir: 1, phase: 9 };
        let original = cache.project(phase, &lib, size, 490.).unwrap();
        assert!(Arc::ptr_eq(
            &original,
            &cache.project(phase, &lib, size, 490.).unwrap()
        ));
        for (sample, size, x) in [
            (phase, size, 489.),
            (phase, [1700, 956], 489.),
            (Backdrop { dir: -1, ..phase }, size, 490.),
            (Backdrop { phase: 8, ..phase }, size, 490.),
        ] {
            let actual = cache.project(sample, &lib, size, x).unwrap();
            assert!(!Arc::ptr_eq(&original, &actual));
            let mut current = RgbaCanvas::new(size[0], size[1], [0; 4]);
            let mut expected = RgbaCanvas::new(size[0], size[1], [0; 4]);
            actual.paint(&mut current);
            sample.project(&lib, size, x).unwrap().paint(&mut expected);
            assert!(current.rgba == expected.rgba);
        }
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn behind_character_portrait_mirrors_the_cropped_source_at_both_screen_edges() {
        let lib = ResourceLibrary::open_embedded(&PackDirs::defaults(&PathBuf::from(
            std::env::var_os("DNF_RESOURCE_ROOT").unwrap(),
        )))
        .unwrap();
        let sample = |dir, x| {
            let panel = Backdrop { dir, phase: 9 }
                .project(&lib, [1024, 576], x)
                .unwrap();
            let mut canvas = RgbaCanvas::new(1024, 576, [20, 20, 20, 255]);
            panel.paint(&mut canvas);
            let layers = panel.layers(1024, 576);
            assert_eq!(layers.len(), 1);
            assert!(layers[0].linear);
            canvas
        };
        let left = sample(-1, 100.);
        let right = sample(1, 924.);
        for y in [20, 90, 181, 246, 435, 515] {
            for u in 0..360 {
                let k = (y * 1024 + u) * 4;
                let j = (y * 1024 + 1023 - u) * 4;
                assert_eq!(left.rgba[k..k + 4], right.rgba[j..j + 4]);
            }
        }
        assert!(left.rgba[(20 * 1024 + 100) * 4 + 2] > 200);
        // SPIRIT230: at phase nine the dark hair in the 794x559 crop
        // (232,21) is at (-31,80), directly above the light fringe.
        // Applying the IMG canvas's 41px inset again leaves open sky here.
        let at = |y: usize| left.rgba[(y * 1024 + 69) * 4 + 2];
        assert!(at(80) < 90 && at(88) > 120, "{} {}", at(80), at(88));
        assert_eq!(left.rgba[(20 * 1024 + 295) * 4 + 2], 20);
    }
}
