//! Buff strip from the 7142 trial. The client renders a 28px source icon
//! into the 600-line UI, colours that sampled image and then scales the HUD.
//! Colourizing the original icon before sampling changes the green highlights.
use super::*;

const SKILL_ICON: &str = "cn/character/priest/effect/atskillicon.img";

pub(super) fn append(
    w: &World,
    lib: &ResourceLibrary,
    size: [u32; 2],
    released: bool,
    slots: &mut [Slot<()>; 2],
    tiles: &mut Vec<Arc<Tile>>,
) -> Result<(), dnf_render::RenderError> {
    for (slot, (active, frame, x)) in slots.iter_mut().zip([
        (w.has("bodySpiritBecomeOne"), 29, 160.7),
        (released, 31, 181.7),
    ]) {
        if !active {
            continue;
        }
        tiles.push(slot.get((), || {
            let image = lib.render_image_frame_shared(SKILL_ICON, frame, 0)?;
            let texture = RgbaCanvas {
                width: image.width,
                height: image.height,
                rgba: image.rgba.clone(),
            };
            Ok(icon(&texture, size, x, frame == 31))
        })?);
    }
    Ok(())
}

fn icon(src: &RgbaCanvas, size: [u32; 2], x: f32, green: bool) -> Tile {
    let scale = (size[0] as f32 / 1067.).min(size[1] as f32 / 600.);
    let offset_x = size[0] as f32 * 0.5 - 533.5 * scale;
    let offset_y = size[1] as f32 - 600. * scale;
    let left = x.floor() - 1.;
    let top = 541.;
    let mut ui = RgbaCanvas::new(23, 23, [0; 4]);
    for row in 0..ui.height {
        for col in 0..ui.width {
            let u = (left + col as f32 + 0.5 - x) / 0.7;
            let v = (top + row as f32 + 0.5 - 542.7) / 0.7;
            if u >= 0. && v >= 0. && u < src.width as f32 && v < src.height as f32 {
                let i = ((row * ui.width + col) * 4) as usize;
                ui.rgba[i..i + 4].copy_from_slice(&src.sample_linear(u, v));
            }
        }
    }
    if green {
        ui.colourize_hsl(100., 55., 120.);
    }
    let anchor = [left * scale + offset_x, top * scale + offset_y];
    let origin = anchor.map(|v| v.floor() as u32);
    let span = (23. * scale).ceil() as u32;
    let width = span.min(size[0].saturating_sub(origin[0]));
    let height = span.min(size[1].saturating_sub(origin[1]));
    let mut samples = Vec::new();
    for row in 0..height {
        for col in 0..width {
            let u = ((origin[0] + col) as f32 + 0.5 - anchor[0]) / scale;
            let v = ((origin[1] + row) as f32 + 0.5 - anchor[1]) / scale;
            let pixel = ui.sample_linear(u, v);
            if pixel[3] != 0 {
                samples.push((origin[0] + col, origin[1] + row, pixel));
            }
        }
    }
    Tile { samples }
}
