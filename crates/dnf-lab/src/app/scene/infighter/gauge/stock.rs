//! Charge indicators grow towards the next recharge, even while another
//! charge is available. Follow-up indicators shrink towards the deadline.
use super::*;

const FRAME: &str = "cn/character/common/customui/frame.img";
const ARC: &str = "cn/character/common/customui/gauge.img";
const DIGITS: &str = "cn/character/common/customui/number_color.img";
const EMPTY: &str = "cn/character/common/customui/number_gray.img";
const ICON: &str = "cn/character/priest/effect/atskillicon.img";

// Arc progress is already discretized by the source art. Keep the flash
// opacity continuous and the icon identity explicit when the row compacts.
#[derive(PartialEq)]
pub(super) struct Key {
    icon: usize,
    ticks: usize,
    count: Option<usize>,
    flash: Option<f32>,
}

fn ticks(fill: f64) -> usize {
    (60. * fill.clamp(0., 1.)).ceil() as usize
}

pub(super) fn append(
    w: &World,
    lib: &ResourceLibrary,
    size: [u32; 2],
    slots: &mut [Slot<Key>; 4],
    tiles: &mut Vec<Arc<Tile>>,
) -> Result<(), dnf_render::RenderError> {
    let mut left = 284.;
    let mut slot = 0;
    for (id, choice, icon) in [(302, 1, 39), (309, 2, 49)] {
        if w.actor().variants.get(&id) != Some(&choice) {
            continue;
        }
        let (count, fill) = match w.recharge(id) {
            Some(r) => (
                2usize.saturating_sub(r.pending),
                1. - r.remaining_ms / r.period_ms,
            ),
            None => (2, 1.),
        };
        let ticks = ticks(fill);
        let key = Key {
            icon,
            ticks,
            count: Some(count),
            flash: None,
        };
        tiles.push(slots[slot].get(key, || {
            let mut face = Face::ring(lib, icon, ticks, count == 0)?;
            face.stamp(lib, FRAME, 3, [0, 0], 1.)?;
            let path = if count > 0 { DIGITS } else { EMPTY };
            face.stamp(lib, path, 10, [24, 16], 1.)?;
            face.stamp(lib, path, 0, [32, 16], 1.)?;
            face.stamp(lib, path, count, [40, 16], 1.)?;
            Ok(face.tile(size, left))
        })?);
        slot += 1;
        left += 58.;
    }
    // K162/K163: Q always comes before R, even if R was pressed first.
    for (id, icon) in [(308, 48), (311, 51)] {
        let Some(clock) = dnf_skills::infighter_follow_up(w, id) else {
            continue;
        };
        let ticks = ticks(clock.remaining_ms / clock.period_ms);
        // K160 and K162 both show six linear white pulses in the last 3 s.
        let flash = (clock.remaining_ms <= 3000.).then(|| {
            let phase = (clock.remaining_ms % 500.) as f32 / 250.;
            1. - (phase - 1.).abs()
        });
        let key = Key {
            icon,
            ticks,
            count: None,
            flash,
        };
        tiles.push(slots[slot].get(key, || {
            let mut face = Face::ring(lib, icon, ticks, false)?;
            if let Some(opacity) = flash {
                face.stamp(lib, FRAME, 1, [0, 0], opacity)?;
            }
            Ok(face.tile(size, left))
        })?);
        slot += 1;
        left += 58.;
    }
    Ok(())
}

// Keep one transparent texel around the 55 x 30 source so bilinear sampling
// never tints a straight edge with the colour of a clamped border texel.
struct Face {
    pixels: Vec<Ink>,
}

impl Face {
    const WIDTH: usize = 57;
    const HEIGHT: usize = 32;

    fn over(&mut self, x: usize, y: usize, src: [u8; 4]) {
        if x < Self::WIDTH - 2 && y < Self::HEIGHT - 2 {
            self.pixels[(y + 1) * Self::WIDTH + x + 1].over(src, 1.);
        }
    }

    fn stamp(
        &mut self,
        lib: &ResourceLibrary,
        path: &str,
        frame: usize,
        [x, y]: [usize; 2],
        opacity: f32,
    ) -> Result<(), dnf_render::RenderError> {
        let image = lib.render_image_frame_shared(path, frame, 0)?;
        let stride = image.width as usize;
        for (i, pixel) in image.rgba.chunks_exact(4).enumerate() {
            if pixel[3] != 0 {
                let mut rgba: [u8; 4] = pixel.try_into().unwrap();
                rgba[3] = (opacity * f32::from(rgba[3])).round() as u8;
                self.over(x + i % stride, y + i / stride, rgba);
            }
        }
        Ok(())
    }

    fn ring(
        lib: &ResourceLibrary,
        icon: usize,
        ticks: usize,
        dim: bool,
    ) -> Result<Self, dnf_render::RenderError> {
        let mut face = Self {
            pixels: vec![Ink::default(); Self::WIDTH * Self::HEIGHT],
        };
        face.stamp(lib, FRAME, 0, [0, 0], 1.)?;
        let image = lib.render_image_frame_shared(ICON, icon, 0)?;
        let src = RgbaCanvas {
            width: image.width,
            height: image.height,
            rgba: image.rgba.clone(),
        };
        for y in 6..24 {
            for x in 6..24 {
                let u = (x as f32 - 14.5) / 0.65;
                let v = (y as f32 - 14.5) / 0.65;
                if u.hypot(v) > 14. {
                    continue;
                }
                let mut pixel = src.sample_linear(u + 14., v + 14.);
                if dim {
                    let [r, g, b, _] = pixel.map(f32::from);
                    let grey = (0.24 * r + 0.40 * g + 0.11 * b).round() as u8;
                    pixel[..3].fill(grey);
                }
                face.over(x, y, pixel);
            }
        }
        // The 12 x 11 IMG is a single quadrant with fifteen steps. The
        // asymmetric origins close the seams on all four axes (K138, K157).
        for quadrant in 0..4 {
            let frame = ticks.saturating_sub(15 * quadrant).min(15);
            let image = lib.render_image_frame_shared(ARC, frame, 0)?;
            let stride = image.width as usize;
            for (i, pixel) in image.rgba.chunks_exact(4).enumerate() {
                if pixel[3] == 0 {
                    continue;
                }
                let (u, v) = (i % stride, i / stride);
                if u >= 12 || v >= 11 {
                    continue;
                }
                let (x, y) = match quadrant {
                    0 => (3 + v, 14 - u),
                    1 => (14 - u, 25 - v),
                    2 => (25 - v, 14 + u),
                    _ => (14 + u, 3 + v),
                };
                face.over(x, y, pixel.try_into().unwrap());
            }
        }
        Ok(face)
    }

    fn tile(self, size: [u32; 2], left: f32) -> Tile {
        let mut image = RgbaCanvas::new(Self::WIDTH as u32, Self::HEIGHT as u32, [0; 4]);
        for (out, ink) in image.rgba.chunks_exact_mut(4).zip(self.pixels) {
            out.copy_from_slice(&ink.pixel());
        }
        Tile::scaled(&image, size, [left - 1., 477.])
    }
}
