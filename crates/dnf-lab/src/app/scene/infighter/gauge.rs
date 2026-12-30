//! Female infighter tension display. The selector changes parts of a cast,
//! while this meter belongs to the actor and survives selecting another slot.
use super::*;
use dnf_assets::img::CanvasImage;
use dnf_sim::world::World;

mod buff;
mod stock;

const METER: &str = "character/priest/effect/attension/tension.img";

fn layout(size: [u32; 2]) -> (f32, [f32; 2]) {
    let scale = (size[0] as f32 / 1280.).min(size[1] as f32 / 720.);
    (
        scale,
        [
            size[0] as f32 * 0.5 - 359. * scale,
            size[1] as f32 - 120. * scale,
        ],
    )
}

impl<'a> StageView<'a> {
    // K09 Y-R-H shows the 1120 ms cycle even after returning to idle.
    // The first spending punch switches to a second, 1200 ms loop. Its
    // clock is distinct from the countdown, which may pause and refresh.
    pub(in crate::app::scene) fn infighter_meter_layers(
        &mut self,
        w: &World,
    ) -> Vec<SceneSprite<'a>> {
        let Some(state) = State::sample(w) else {
            return Vec::new();
        };
        let (scale, center) = layout(self.room.canvas);
        let mut layers = Vec::with_capacity(2);
        let mut add = |id: u8, ms: f64, offset_y: f32| {
            let path = format!("character/priest/effect/animation/attension/ui/tension{id}_00.ani");
            let Some(motion) = self.scripts.motion(&path) else {
                self.warning
                    .get_or_insert_with(|| format!("缺少战意动画 {path}"));
                return;
            };
            let Some(clock) = self.animations.clock(motion, 1.) else {
                self.warning
                    .get_or_insert_with(|| format!("战意动画没有时长 {path}"));
                return;
            };
            let ms = if clock.looped {
                ms.rem_euclid(clock.duration_ms)
            } else {
                ms
            };
            let Some(cel) = clock.frame_at(ms, false) else {
                return;
            };
            layers.push(SceneSprite {
                motion,
                frame_index: cel.frame as u32,
                transform: dnf_render::FrameTransform::interpolate(
                    motion,
                    cel.frame as usize,
                    ms - cel.start_ms,
                    cel.duration_ms(),
                    clock.looped,
                ),
                anchor: [center[0], center[1] + offset_y * scale],
                facing: 1,
                avatar: None,
                scale,
            });
        };
        if state.released {
            if w.flag("infighterTensionSpent") {
                let ms = (w.time() - w.var("infighterTensionSpendStart")).max(0.);
                add(5, ms, 20.);
                if ms < 1000. {
                    add(4, ms, 20.);
                }
            } else {
                let age = (w.time() - w.var("infighterReleaseStart")).max(0.);
                add(3, age, 22.);
                if age < 640. {
                    add(2, age, 20.);
                }
            }
        } else if w.flag("infighterTensionWarningStart") {
            let ms = (w.time() - w.var("infighterTensionWarningStart")).max(0.);
            add(7, ms, 20.);
            if ms < 840. {
                add(1, ms, 20.);
            }
        } else if state.after < 630. {
            add(6, state.after as f64, 10.);
        }
        layers
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    digits: u8,
    ratio: f32,
    released: bool,
    release_age: f32,
    spent: f32,
    after: f32,
}

impl State {
    // Only the label uses release_age, and only the fade and the return of
    // the digits use after. Keep the live countdown at full precision.
    fn tile_key(self) -> Self {
        Self {
            release_age: if self.released {
                self.release_age.min(150.)
            } else {
                0.
            },
            after: if self.released {
                0.
            } else {
                self.after.min(630.)
            },
            ..self
        }
    }

    fn sample(w: &World) -> Option<Self> {
        let key = w.selection().key;
        let cap = w.var("infighterTensionMax");
        if (key.job, key.branch) != (14, 5) || cap <= 0. || w.actor().hp <= 0 {
            return None;
        }
        let value = w.var("infighterTension").clamp(0., cap);
        let released = w.flag("infighterAggressive");
        let deadline = w.var("infighterTensionDeadline");
        let length = w.var("infighterBufferMs");
        let spent = if released && deadline > 0. && length > 0. {
            (1. - (deadline - w.time()) / length).clamp(0., 1.) as f32
        } else {
            0.
        };
        let end = w.var("infighterReleaseEnd");
        Some(Self {
            digits: (value / 100.).floor() as u8,
            ratio: (value / cap) as f32,
            released,
            release_age: (w.time() - w.var("infighterReleaseStart")).max(0.) as f32,
            spent,
            after: if !released && end > 0. {
                (w.time() - end).max(0.) as f32
            } else {
                f32::INFINITY
            },
        })
    }
}

// In both 315 -> 309 captures, the dark arc leaves the top towards the left.
fn spent_at(x: f32, y: f32) -> f32 {
    ((-x).atan2(-y) / std::f32::consts::TAU).rem_euclid(1.)
}

// The native 600-line HUD uses 5 x 8 digits with one blank column.
// A six-pixel advance also reproduces the 36 readout at +3s.
const NUMBERS: [[u8; 8]; 10] = [
    [14, 17, 17, 17, 17, 17, 17, 14],
    [4, 12, 4, 4, 4, 4, 4, 14],
    [14, 17, 17, 2, 4, 8, 16, 31],
    [14, 17, 1, 6, 1, 1, 17, 14],
    [2, 6, 6, 10, 18, 31, 2, 7],
    [31, 16, 16, 30, 17, 1, 17, 14],
    [6, 9, 16, 22, 25, 17, 17, 14],
    [15, 1, 2, 2, 4, 4, 4, 4],
    [14, 17, 17, 14, 9, 17, 17, 14],
    [14, 17, 17, 19, 13, 1, 18, 12],
];

fn number(value: u8, x: f32, y: f32) -> bool {
    let row = y as i32 + 2;
    let count = if value >= 100 {
        3
    } else if value >= 10 {
        2
    } else {
        1
    };
    let x = x as i32 - (30 - count * 3);
    if !(0..8).contains(&row) || x < 0 || x >= count * 6 || x % 6 >= 5 {
        return false;
    }
    let n = value / 10u8.pow((count - 1 - x / 6) as u32) % 10;
    NUMBERS[n as usize][row as usize] & (16 >> (x % 6)) != 0
}

#[derive(Clone, Copy, Default)]
struct Ink([f32; 4]);
impl Ink {
    fn over(&mut self, [r, g, b, a]: [u8; 4], opacity: f32) {
        let alpha = opacity * f32::from(a) / 255.;
        for (d, c) in self.0.iter_mut().zip([r, g, b, 255]) {
            *d = *d * (1. - alpha) + alpha * f32::from(c);
        }
    }
    fn glow(&mut self, [r, g, b, _]: [u8; 4], scale: f32) {
        for (d, c) in self.0.iter_mut().zip([r, g, b]) {
            *d = (*d + scale * f32::from(c)).min(255.);
        }
        self.0[3] = self.0.into_iter().fold(0., f32::max);
    }
    fn pixel(self) -> [u8; 4] {
        let [r, g, b, a] = self.0;
        if a < 0.5 {
            return [0; 4];
        }
        let col = |x: f32| (x * 255. / a).round() as u8;
        [col(r), col(g), col(b), a.round() as u8]
    }
}

fn texel(image: &CanvasImage, x: f32, y: f32) -> [u8; 4] {
    let f = &image.frame;
    let x = (x + f.width as f32 * 0.5).floor() as i32 + f.x;
    let y = (y + f.height as f32 * 0.5).floor() as i32 + f.y;
    if x < 0 || y < 0 || x >= image.width as i32 || y >= image.height as i32 {
        return [0; 4];
    }
    let i = (y as usize * image.width as usize + x as usize) * 4;
    image.rgba[i..i + 4].try_into().unwrap()
}

impl State {
    fn pixel(&self, textures: &[std::sync::Arc<CanvasImage>], x: f32, y: f32) -> [u8; 4] {
        let mut c = Ink::default();
        let alpha = if self.released {
            1.
        } else {
            (1. - self.after / 600.).clamp(0., 1.)
        };
        // K70, both passive releases: the fist lights immediately. The
        // label fades in over 150 ms. On exit its last red pixels vanish
        // before the numeric readout and horizontal fill return together.
        let label = if self.released {
            (self.release_age / 150.).min(1.)
        } else {
            ((600. - self.after) / 350.).clamp(0., 1.)
        };
        let normal = !self.released && self.after >= 630.;
        c.over(texel(&textures[4], x - 15.5, y - 1.5), 1.);
        if normal && number(self.digits, x, y) {
            c.over([255, 204, 0, 255], 1.);
        }
        if label > 0. {
            c.over(texel(&textures[5], x - 15.5, y - 1.5), label);
        }
        let base = texel(&textures[0], x, y);
        c.over(base, 1.);
        let fist = texel(&textures[1], x, y - 1.5);
        if normal {
            // The charge is a clipped gold mask. The horizontal glow
            // moves one texel higher when the release becomes available.
            let top = 14. - self.ratio * 24.;
            if y >= top.floor() {
                c.over([255, 212, 138, fist[3]], 1.);
            }
            let line = if self.ratio < 0.5 {
                top.ceil()
            } else {
                top.floor()
            };
            c.glow(texel(&textures[2], x - 1., y - line), 1.);
        }
        if alpha > 0. {
            let radius = x.hypot(y);
            let mask = texel(&textures[3], x, y + 5.);
            if self.spent > 0. {
                if radius <= 17. {
                    let heat = mask[0].saturating_add(92);
                    c.over([heat, heat / 8, 0, 255], alpha);
                }
                c.over(texel(&textures[6], x, y), alpha);
            } else if base[3] > 0 {
                // K16 W and K09 Y-R-H retain the bright gold frame,
                // tinted red. Frame 6 is the darker countdown backing.
                // Channel gains fitted on the rim before and after W.
                let [r, g, b, a] = base;
                let heat = (95. + 0.66 * f32::from(r) + 0.3 * f32::from(mask[0])) as u8;
                c.over(
                    [
                        heat,
                        (0.65 * f32::from(g)) as u8,
                        (0.58 * f32::from(b)) as u8,
                        a,
                    ],
                    alpha,
                );
            }
            c.over(fist, alpha);
            if self.spent > 0. && (13.5..19.5).contains(&radius) {
                if spent_at(x, y) < self.spent {
                    c.over([19, 16, 21, 255], alpha);
                } else {
                    c.over(texel(&textures[7], x, y), alpha);
                }
            }
        }
        c.pixel()
    }
}

pub(crate) struct Gauge {
    tiles: Vec<Arc<Tile>>,
}

struct Tile {
    samples: Vec<(u32, u32, [u8; 4])>,
}

// Keep one image per screen slot, so a changing cooldown cannot invalidate
// an adjacent, unchanged meter. Do not remember failures or old timers.
struct Slot<K>(Option<(K, Arc<Tile>)>);

impl<K> Default for Slot<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq> Slot<K> {
    fn get(
        &mut self,
        key: K,
        build: impl FnOnce() -> Result<Tile, dnf_render::RenderError>,
    ) -> Result<Arc<Tile>, dnf_render::RenderError> {
        if let Some((last, tile)) = &self.0
            && *last == key
        {
            return Ok(tile.clone());
        }
        let tile = Arc::new(build()?);
        self.0 = Some((key, tile.clone()));
        Ok(tile)
    }
}

#[derive(Default)]
pub(in crate::app::scene) struct Cache {
    size: [u32; 2],
    meter: Slot<State>,
    buffs: [Slot<()>; 2],
    stock: [Slot<stock::Key>; 4],
}

impl Cache {
    pub(in crate::app::scene) fn render(
        &mut self,
        w: &World,
        lib: &ResourceLibrary,
        size: [u32; 2],
    ) -> Result<Option<Gauge>, dnf_render::RenderError> {
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) || w.actor().hp <= 0 {
            return Ok(None);
        }
        if self.size != size {
            *self = Self {
                size,
                ..Self::default()
            };
        }
        let mut tiles = Vec::with_capacity(7);
        if let Some(state) = State::sample(w) {
            tiles.push(self.meter.get(state.tile_key(), || state.tile(lib, size))?);
            buff::append(w, lib, size, state.released, &mut self.buffs, &mut tiles)?;
        }
        stock::append(w, lib, size, &mut self.stock, &mut tiles)?;
        Ok((!tiles.is_empty()).then_some(Gauge { tiles }))
    }
}

#[cfg(test)]
impl Gauge {
    fn render(
        w: &World,
        lib: &ResourceLibrary,
        size: [u32; 2],
    ) -> Result<Option<Self>, dnf_render::RenderError> {
        Cache::default().render(w, lib, size)
    }
}

impl State {
    fn tile(&self, lib: &ResourceLibrary, size: [u32; 2]) -> Result<Tile, dnf_render::RenderError> {
        let images = (0..8)
            .map(|n| lib.render_image_frame_shared(METER, n, 0))
            .collect::<Result<Vec<_>, _>>()?;
        let mut hud = RgbaCanvas::new(84, 84, [0; 4]);
        for (i, p) in hud.rgba.chunks_exact_mut(4).enumerate() {
            let x = (i % 84) as f32 - 36.;
            let y = (i / 84) as f32 - 42.;
            p.copy_from_slice(&self.pixel(&images, x, y));
        }
        // At 2560 x 1440 the native face is centred on (562.62, 1201.2).
        Ok(Tile::scaled(&hud, size, [198., 458.]))
    }
}

impl Tile {
    fn scaled(hud: &RgbaCanvas, size: [u32; 2], [x, y]: [f32; 2]) -> Self {
        let scale = (size[0] as f32 / 1067.).min(size[1] as f32 / 600.);
        let sx = if size[0].abs_diff((1067. * scale).round() as u32) <= 1 {
            size[0] as f32 / 1067.
        } else {
            scale
        };
        let sy = if size[1].abs_diff((600. * scale).round() as u32) <= 1 {
            size[1] as f32 / 600.
        } else {
            scale
        };
        let left = size[0] as f32 * 0.5 - (533.5 - x) * sx;
        let top = size[1] as f32 - (600. - y) * sy;
        let origin = [left.floor() as u32, top.floor() as u32];
        let width = ((hud.width as f32 * sx).ceil() as u32).min(size[0].saturating_sub(origin[0]));
        let height =
            ((hud.height as f32 * sy).ceil() as u32).min(size[1].saturating_sub(origin[1]));
        let mut samples = Vec::new();
        for row in 0..height {
            let y = ((origin[1] + row) as f32 + 0.5 - top) / sy;
            for col in 0..width {
                let x = ((origin[0] + col) as f32 + 0.5 - left) / sx;
                let pixel = hud.sample_linear(x, y);
                if pixel[3] != 0 {
                    samples.push((origin[0] + col, origin[1] + row, pixel));
                }
            }
        }
        Self { samples }
    }
}

impl Gauge {
    pub(crate) fn paint(&self, canvas: &mut RgbaCanvas) {
        for (x, y, [r, g, b, a]) in self.samples() {
            let i = ((y * canvas.width + x) * 4) as usize;
            let f = f32::from(a) / 255.;
            for (d, c) in canvas.rgba[i..i + 3].iter_mut().zip([r, g, b]) {
                *d = (f32::from(*d) * (1. - f) + f32::from(c) * f).round() as u8;
            }
        }
    }
    pub(crate) fn samples(&self) -> impl Iterator<Item = (u32, u32, [u8; 4])> + '_ {
        self.tiles
            .iter()
            .flat_map(|tile| tile.samples.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario, Session};
    use std::sync::{Arc, LazyLock};
    static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

    #[test]
    fn scene_cache_only_collapses_the_meter_after_visible_transitions() {
        let mut state = State {
            digits: 35,
            ratio: 0.35,
            released: false,
            release_age: 80.,
            spent: 0.,
            after: f32::INFINITY,
        };
        let normal = state.tile_key();
        state.release_age = 400.;
        assert_eq!(normal, state.tile_key());
        state.after = 615.;
        assert_ne!(normal, state.tile_key());
        state.after = 630.;
        assert_eq!(normal, state.tile_key());
        state.released = true;
        let full = state.tile_key();
        state.release_age = 150.;
        assert_eq!(full, state.tile_key());
        state.release_age = 149.;
        assert_ne!(full, state.tile_key());
        state.release_age = 151.;
        state.spent = 0.01;
        assert_ne!(full, state.tile_key());
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn scene_cache_reuses_meter_and_stock_tiles_without_changing_pixels() {
        let root = PathBuf::from(std::env::var_os("DNF_RESOURCE_ROOT").unwrap());
        let lib = ResourceLibrary::open_embedded(&PackDirs::defaults(&root)).unwrap();
        let key = SkillKey::new(14, 5, 302);
        let mut sc = Scenario::new(key, 1).unwrap();
        sc.inputs.clear();
        sc.options["variants"] = serde_json::json!({"309":2});
        let mut session = Session::new(MEDIA.clone(), sc).unwrap();
        let mut cache = Cache::default();
        let size = [1700, 956];
        let first = cache.render(session.world(), &lib, size).unwrap().unwrap();
        assert!(first.tiles.len() >= 3);
        session.advance(16.);
        let next = cache.render(session.world(), &lib, size).unwrap().unwrap();
        assert_eq!(first.tiles.len(), next.tiles.len());
        assert!(
            first
                .tiles
                .iter()
                .zip(next.tiles.iter())
                .all(|(a, b)| Arc::ptr_eq(a, b))
        );
        assert!(session.press_skill(key, 1));
        for (dt, size) in [
            (200., size),
            (1320., size),
            (16., [1280, 720]),
            (3900., size),
        ] {
            session.advance(dt);
            let actual = cache.render(session.world(), &lib, size).unwrap().unwrap();
            let expected = Gauge::render(session.world(), &lib, size).unwrap().unwrap();
            assert!(actual.samples().eq(expected.samples()));
        }
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn release_icon_uses_the_live_state_and_sampled_buff_colour() {
        let library = ResourceLibrary::open_embedded(&PackDirs::defaults(&PathBuf::from(
            std::env::var_os("DNF_RESOURCE_ROOT").unwrap(),
        )))
        .unwrap();
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        let sample = |session: &Session, size: [u32; 2]| {
            let gauge = Gauge::render(session.world(), &library, size)
                .unwrap()
                .unwrap();
            let mut image = RgbaCanvas::new(size[0], size[1], [0, 0, 0, 255]);
            gauge.paint(&mut image);
            let mut total = [0.; 3];
            let mut count = 0;
            let scale = size[1] / 720;
            for (x, y, p) in gauge.samples() {
                assert!(x < size[0] && y < size[1]);
                if (220 * scale..239 * scale).contains(&x)
                    && (653 * scale..673 * scale).contains(&y)
                {
                    let i = (y * size[0] + x) as usize * 4;
                    for c in 0..3 {
                        total[c] += f64::from(image.rgba[i + c]);
                        assert!(image.rgba[i + c] <= p[c]);
                    }
                    count += 1;
                }
            }
            (count, total.map(|v| v / f64::from(count.max(1))))
        };
        let large = [2560, 1440];
        assert_eq!(sample(&session, large).0, 0);
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.advance(4000.);
        let (n, rgb) = sample(&session, large);
        assert!(n > 1400, "missing buff icon, {n} samples");
        // K16-onlyW +1500..3740 ms: inside the unused red rim the median
        // RGB at radius 15..16 is 135/20/13. The dark timer is not open.
        let unused = Gauge::render(session.world(), &library, large)
            .unwrap()
            .unwrap();
        let mut rim = unused
            .samples()
            .filter_map(|(x, y, p)| {
                let radius = (x as f32 + 0.5 - 562.).hypot(y as f32 + 0.5 - 1200.) * 0.5;
                (15.0..16.0).contains(&radius).then_some(p[0])
            })
            .collect::<Vec<_>>();
        rim.sort_unstable();
        assert!(
            (110..=162).contains(&rim[rim.len() / 2]),
            "rim red {}",
            rim[rim.len() / 2]
        );
        // K16-onlyW +730.387 ms and C13x01 +674.886 ms have identical
        // colours in the interior of the third icon in the HUD strip.
        for (value, native) in rgb.into_iter().zip([106., 145.6, 86.3]) {
            assert!((value - native).abs() < 6., "{rgb:?}");
        }
        assert!(session.press_skill(SkillKey::new(14, 5, 309), 0));
        session.advance(3330.);
        assert!(sample(&session, [1280, 720]).0 > 340);
        session.advance(2550.);
        assert_eq!(sample(&session, large).0, 0);
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn release_text_and_numeric_fill_change_on_their_own_hud_clocks() {
        let library = ResourceLibrary::open_embedded(&PackDirs::defaults(&PathBuf::from(
            std::env::var_os("DNF_RESOURCE_ROOT").unwrap(),
        )))
        .unwrap();
        let key = SkillKey::new(14, 5, 311);
        let mut sc = Scenario::new(key, 1).unwrap();
        sc.inputs.clear();
        let mut s = Session::new(MEDIA.clone(), sc).unwrap();
        let sample = |s: &Session| {
            let g = Gauge::render(s.world(), &library, [2560, 1440])
                .unwrap()
                .unwrap();
            let mut red = 0;
            let mut yellow = 0;
            for (x, y, p) in g.samples() {
                // Exclude the top and bottom gold trim of the plaque.
                if (621..648).contains(&x) && (1190..1214).contains(&y) {
                    red = red.max(p[0]);
                    if p[0] > 140 && p[1] > 110 {
                        yellow += 1;
                    }
                }
            }
            (red, yellow)
        };
        s.advance(35004.);
        assert!(s.world().flag("infighterAggressive"));
        assert!(sample(&s).0 < 24);
        s.advance(72.);
        assert!((100..=155).contains(&sample(&s).0));
        s.advance(90.);
        assert!(sample(&s).0 >= 210);
        assert!(s.press_skill(key, 1));
        s.advance(1400.);
        let expires = s.world().var("infighterTensionDeadline");
        assert!(expires > 0.);
        s.advance(expires - s.world().time() + 338.);
        assert!(!s.world().flag("infighterAggressive"));
        let (red, digits) = sample(&s);
        assert_eq!(digits, 0);
        assert!(red > 145, "{red}");
        s.advance(220.);
        assert_eq!(sample(&s).1, 0);
        s.advance(102.);
        assert!(sample(&s).1 > 100);
        s.reset();
        assert!(sample(&s).1 > 100);
    }

    #[test]
    fn meter_uses_hundredths_and_keeps_the_free_release_until_a_spender() {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        assert_eq!(State::sample(session.world()).unwrap().digits, 30);
        session.advance(3010.);
        let state = State::sample(session.world()).unwrap();
        assert_eq!(state.digits, 36);
        assert!(!state.released);
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.advance(6100.);
        let armed = State::sample(session.world()).unwrap();
        assert!(armed.released);
        assert_eq!(armed.spent, 0.);
        assert!(session.press_skill(SkillKey::new(14, 5, 309), 0));
        session.advance(3330.);
        let counting = State::sample(session.world()).unwrap();
        assert!((counting.spent - 0.5).abs() < 0.01, "{counting:?}");
        session.advance(2550.);
        assert!(!State::sample(session.world()).unwrap().released);
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn native_frames_show_36_and_the_spending_ring_in_both_room_sizes() {
        let root = PathBuf::from(std::env::var_os("DNF_RESOURCE_ROOT").unwrap());
        let library = ResourceLibrary::open_embedded(&PackDirs::defaults(&root)).unwrap();
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        session.advance(3010.);
        for size in [[2560, 1440], [1700, 956]] {
            let gauge = Gauge::render(session.world(), &library, size)
                .unwrap()
                .unwrap();
            let mut canvas = RgbaCanvas::new(size[0], size[1], [16, 10, 4, 255]);
            gauge.paint(&mut canvas);
            let mut lit = 0;
            for (x, y, p) in gauge.samples() {
                assert!(x < size[0] && y < size[1]);
                // Use the same luminance mask as the 7142 captures. At
                // fractional scale the final pass interpolates every texel.
                if p[0] > 136
                    && p[1] > 80
                    && p[2] < 94
                    && x > size[0] * 238 / 1000
                    && x < size[0] * 258 / 1000
                {
                    lit += 1;
                }
            }
            assert!(lit > 40, "missing yellow digits at {size:?}");
            if size == [2560, 1440] {
                // Sample each cell centre independently of the renderer.
                // These are the eight rows of the native two-digit readout.
                let mut bits = [0_u16; 8];
                for (row, y) in [1196, 1198, 1201, 1203, 1206, 1208, 1210, 1213]
                    .into_iter()
                    .enumerate()
                {
                    for col in 0..11 {
                        let x = ((258.5 + col as f32) * 2560. / 1067.) as usize;
                        let i = 4 * (y * 2560 + x);
                        let p = &canvas.rgba[i..i + 3];
                        bits[row] =
                            (bits[row] << 1) | u16::from(p[0] > 136 && p[1] > 80 && p[2] < 94);
                    }
                }
                assert_eq!(
                    bits,
                    [0x386, 0x449, 0x050, 0x196, 0x059, 0x051, 0x451, 0x38e]
                );
                let at = 4 * (1212 * size[0] as usize + 562);
                assert!(canvas.rgba[at] > 200, "missing charge line");
                // Native 7142 with 36 tension, in the glow, outside it
                // and inside the solid wrist. A white mask fails here.
                for (x, y, rgb) in [
                    (562, 1212, [255u8, 254, 211]),
                    (581, 1212, [255, 189, 127]),
                    (560, 1228, [255, 242, 155]),
                    (564, 1230, [255, 238, 153]),
                ] {
                    let i = 4 * (y * size[0] as usize + x);
                    let actual = &canvas.rgba[i..i + 3];
                    assert!(
                        actual.iter().zip(rgb).all(|(&a, b)| a.abs_diff(b) <= 5),
                        "charge at {x},{y}: {actual:?} vs {rgb:?}"
                    );
                }
            }
        }
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.advance(4000.);
        assert!(session.press_skill(SkillKey::new(14, 5, 309), 0));
        session.advance(3330.);
        let gauge = Gauge::render(session.world(), &library, [2560, 1440])
            .unwrap()
            .unwrap();
        let mut canvas = RgbaCanvas::new(2560, 1440, [16, 10, 4, 255]);
        gauge.paint(&mut canvas);
        let at = |x| canvas.rgba[4 * (1200 * 2560 + x as usize)];
        assert!(
            // K14 onlyR +3350 ms at the centres of the two arcs.
            at(524) < 40 && at(600) > 180,
            "spent arc must begin on the left"
        );
    }

    #[test]
    fn hud_flame_uses_the_release_spend_and_end_clocks_without_restarting_on_idle() {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            ..Default::default()
        };
        let cells = |s: &Session| {
            let mut view = StageView::new(&MEDIA.scripts, &room, None);
            let effects = view.infighter_meter_layers(s.world());
            assert!(view.warning.is_none(), "{:?}", view.warning);
            effects
                .iter()
                .map(|spr| {
                    assert_eq!(spr.scale, 2.);
                    (
                        spr.motion.id.rsplit('/').next().unwrap().to_string(),
                        spr.frame_index,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert!(cells(&session).is_empty());
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.advance(88.);
        assert_eq!(
            cells(&session),
            [("tension3_00.ani".into(), 1), ("tension2_00.ani".into(), 1)]
        );
        session.advance(2240.);
        assert_eq!(cells(&session), [("tension3_00.ani".into(), 1)]);
        assert!(session.press_skill(SkillKey::new(14, 5, 309), 0));
        session.advance(212.);
        assert_eq!(
            cells(&session),
            [("tension5_00.ani".into(), 2), ("tension4_00.ani".into(), 2)]
        );
        session.advance(1200.);
        assert_eq!(cells(&session), [("tension5_00.ani".into(), 2)]);
        let end = session.world().var("infighterTensionDeadline");
        assert!(end > session.world().now());
        session.advance(end - session.world().now() + 90.);
        assert_eq!(cells(&session), [("tension6_00.ani".into(), 1)]);
        session.advance(650.);
        assert!(cells(&session).is_empty());
    }

    #[test]
    fn eighty_starts_a_single_pulse_and_a_loop_without_releasing() {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        let room = RoomScript {
            canvas: [2560, 1440],
            ..Default::default()
        };
        let layers = |s: &Session| {
            let mut view = StageView::new(&MEDIA.scripts, &room, None);
            let list = view.infighter_meter_layers(s.world());
            assert!(view.warning.is_none(), "{:?}", view.warning);
            list.into_iter()
                .map(|s| {
                    (
                        s.motion.id.rsplit('/').next().unwrap().to_owned(),
                        s.frame_index,
                    )
                })
                .collect::<Vec<_>>()
        };
        session.advance(24_100.);
        assert_eq!(State::sample(session.world()).unwrap().digits, 78);
        assert!(layers(&session).is_empty());
        session.advance(1000.);
        assert_eq!(State::sample(session.world()).unwrap().digits, 80);
        assert!(!session.world().flag("infighterAggressive"));
        assert_eq!(
            layers(&session),
            [("tension7_00.ani".into(), 1), ("tension1_00.ani".into(), 1)]
        );
        session.advance(1280.);
        assert_eq!(layers(&session), [("tension7_00.ani".into(), 1)]);
        assert_eq!(State::sample(session.world()).unwrap().digits, 82);
        session.advance(8700.);
        assert!(session.world().flag("infighterAggressive"));
        assert_eq!(session.world().var("infighterTensionWarningStart"), 0.);
        assert!(layers(&session).iter().all(|(p, _)| p != "tension7_00.ani"));
    }

    #[test]
    fn spending_keeps_a_separate_flame_clock_until_reset() {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.inputs.clear();
        let mut session = Session::new(MEDIA.clone(), scene).unwrap();
        assert!(session.press_skill(SkillKey::new(14, 5, 315), 0));
        session.advance(4180.);
        assert!(!session.world().flag("infighterTensionSpent"));
        let at = session.world().now();
        assert!(session.press_skill(SkillKey::new(14, 5, 309), 0));
        session.advance(1550.);
        assert!(session.world().flag("infighterTensionSpent"));
        assert_eq!(session.world().var("infighterTensionSpendStart"), at);
        session.advance(5400.);
        assert!(!session.world().flag("infighterTensionSpent"));
        assert_eq!(session.world().var("infighterTensionSpendStart"), 0.);
    }

    #[test]
    fn unlearned_tension_has_no_meter() {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 309), 0).unwrap();
        scene.options["passives"] = serde_json::json!({"285":0});
        let session = Session::new(MEDIA.clone(), scene).unwrap();
        assert!(State::sample(session.world()).is_none());
    }

    #[test]
    fn countdown_starts_at_twelve_and_advances_counterclockwise() {
        assert_eq!(spent_at(0., -16.), 0.);
        assert_eq!(spent_at(-16., 0.), 0.25);
        assert_eq!(spent_at(0., 16.), 0.5);
        assert_eq!(spent_at(16., 0.), 0.75);
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn two_follow_ups_compact_after_the_earlier_deadline_and_flash_every_half_second() {
        let root = PathBuf::from(std::env::var_os("DNF_RESOURCE_ROOT").unwrap());
        let library = ResourceLibrary::open_embedded(&PackDirs::defaults(&root)).unwrap();
        let storm = SkillKey::new(14, 5, 308);
        let slam = SkillKey::new(14, 5, 311);
        let mut scene = Scenario::new(slam, 2).unwrap();
        scene.inputs.clear();
        scene.options["variants"] = serde_json::json!({"309": 2});
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        // K163: W is always first. R moves behind Q when Q opens later.
        let sample = |s: &Session, x: u32| {
            let hud = Gauge::render(s.world(), &library, [1067, 600])
                .unwrap()
                .unwrap();
            hud.samples()
                .find(|(u, v, _)| *u == x + 12 && *v == 480)
                .map(|(_, _, p)| p[2])
        };
        assert_eq!(sample(&s, 342), None);
        assert!(s.press_skill(slam, 2));
        s.input("A", false);
        s.advance(1316.);
        assert!(sample(&s, 342).unwrap() < 20);
        assert_eq!(sample(&s, 400), None);
        assert!(s.press_skill(storm, 2));
        s.input("A", false);
        s.advance(3992.);
        assert!(sample(&s, 342).unwrap() < 20);
        assert!(sample(&s, 400).unwrap() > 240);
        s.advance(252.);
        assert!(sample(&s, 400).unwrap() < 20);
        s.advance(252.);
        assert!(sample(&s, 400).unwrap() > 240);
        s.advance(2300.);
        assert_eq!(sample(&s, 400), None);
        assert!(sample(&s, 342).is_some());
        s.refresh_cooldowns();
        assert_eq!(sample(&s, 342), None);
    }

    #[test]
    #[ignore = "requires CN 56.8.12.0 image packs in DNF_RESOURCE_ROOT"]
    fn charge_icons_follow_both_live_stocks_without_requiring_the_tension_meter() {
        let root = PathBuf::from(std::env::var_os("DNF_RESOURCE_ROOT").unwrap());
        let library = ResourceLibrary::open_embedded(&PackDirs::defaults(&root)).unwrap();
        let key = SkillKey::new(14, 5, 302);
        let punch = SkillKey::new(14, 5, 309);
        let mut scene = Scenario::new(key, 1).unwrap();
        scene.inputs.clear();
        scene.options["targets"] = serde_json::json!([]);
        scene.options["variants"] = serde_json::json!({"309":2});
        scene.options["passives"] = serde_json::json!({"285":0});
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        let colours = |s: &Session| {
            let gauge = Gauge::render(s.world(), &library, [1067, 600]).unwrap();
            let mut gold = [0usize; 2];
            if let Some(hud) = gauge {
                for (x, y, [r, g, b, a]) in hud.samples() {
                    for (i, left) in [284, 342].into_iter().enumerate() {
                        // The circular border stays gold while the icon is grey.
                        let dx = x as f32 - left as f32 - 14.5;
                        let dy = y as f32 - 492.5;
                        if dx * dx + dy * dy < 8.5 * 8.5
                            && a > 200
                            && r > 100
                            && g > 50
                            && b < g / 2
                        {
                            gold[i] += 1;
                        }
                    }
                }
            }
            gold
        };
        let initial = colours(&s);
        assert!(initial.iter().all(|&n| n > 30), "{initial:?}");
        assert!(s.press_skill(key, 1));
        s.input("A", false);
        s.advance(1680.);
        assert!(s.press_skill(key, 1));
        s.input("A", false);
        s.advance(1100.);
        let spent = colours(&s);
        assert_eq!(spent[0], 0);
        assert_eq!(spent[1], initial[1]);
        s.advance(3300.);
        assert_eq!(colours(&s), initial);
        s.configure_variants([(key, 0), (punch, 0)]).unwrap();
        assert_eq!(colours(&s), [0, 0]);
        s.reset();
        assert_eq!(colours(&s), initial);
    }
}
