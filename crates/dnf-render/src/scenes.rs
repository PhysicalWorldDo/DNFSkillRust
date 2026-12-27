use dnf_assets::library::ResourceLibrary;
use dnf_script::RoomScript;

use crate::cpu::{RenderError, RgbaCanvas};

/// Compose a room background from the tile and view description in a
/// `.room.dnfscript`.
///
/// Tile frames are laid horizontally at `tile_width` spacing. The extension
/// image is repeated at the bottom of the tile sheet. The finished sheet is
/// sampled with the room's world-to-canvas scale and crop.
pub fn room_background(
    library: &ResourceLibrary,
    room: &RoomScript,
) -> Result<RgbaCanvas, RenderError> {
    let frames = room.tile_frames as usize;
    if frames == 0 {
        return Err(RenderError::DynamicImage(
            "room tile-frames must be positive".into(),
        ));
    }
    let first = library.render_image_frame(&room.tile_image, 0, 0)?;
    let slice_width = first.width;
    let base_height = first.height;
    if slice_width != room.tile_width {
        return Err(RenderError::DynamicImage(format!(
            "room tile width is {}, but frame 0 is {slice_width}",
            room.tile_width
        )));
    }
    let expected_width = slice_width
        .checked_mul(room.tile_frames)
        .ok_or_else(|| RenderError::DynamicImage("room source width overflow".into()))?;
    if [expected_width, base_height + room.extension_height] != room.source_size {
        return Err(RenderError::DynamicImage(format!(
            "room source-size {:?} does not match frames {}x{} plus {} extension rows",
            room.source_size, slice_width, base_height, room.extension_height
        )));
    }
    if room.extension_copies != room.tile_frames {
        return Err(RenderError::DynamicImage(format!(
            "room extension-copies {} does not match tile-frames {}",
            room.extension_copies, room.tile_frames
        )));
    }
    let (sheet_width, sheet_height) = (room.source_size[0], room.source_size[1]);
    let mut sheet = vec![0u8; (sheet_width * sheet_height * 4) as usize];
    for index in 0..frames {
        let tile = library.render_image_frame(&room.tile_image, index, 0)?;
        if tile.width != slice_width || tile.height != base_height {
            return Err(RenderError::DynamicImage(format!(
                "room tile {index} is {}x{}, expected {slice_width}x{base_height}",
                tile.width, tile.height
            )));
        }
        draw_canvas(
            &mut sheet,
            sheet_width,
            sheet_height,
            &tile,
            index as u32 * slice_width,
            0,
        );
    }
    let extension = library.render_image_frame(&room.extension_image, 0, 0)?;
    if extension.width == 0
        || extension.width > slice_width
        || extension.height != room.extension_height
    {
        return Err(RenderError::DynamicImage(format!(
            "room extension is {}x{}, expected <= {slice_width}x{}",
            extension.width, extension.height, room.extension_height
        )));
    }
    for index in 0..room.extension_copies {
        draw_canvas(
            &mut sheet,
            sheet_width,
            sheet_height,
            &extension,
            index * slice_width,
            base_height,
        );
    }
    let [out_width, out_height] = room.canvas;
    let mut out = vec![0u8; (out_width * out_height * 4) as usize];
    for y in 0..out_height {
        let sy = ((y as f32 + 0.5 + room.crop[1]) / room.view_scale) - 0.5;
        for x in 0..out_width {
            let sx = ((x as f32 + 0.5 + room.crop[0]) / room.view_scale) - 0.5;
            let color = sample_bilinear(&sheet, sheet_width, sheet_height, sx, sy);
            let at = ((y * out_width + x) * 4) as usize;
            out[at..at + 4].copy_from_slice(&color);
        }
    }
    Ok(RgbaCanvas {
        width: out_width,
        height: out_height,
        rgba: out,
    })
}

fn draw_canvas(
    sheet: &mut [u8],
    sheet_width: u32,
    sheet_height: u32,
    image: &dnf_assets::img::CanvasImage,
    at_x: u32,
    at_y: u32,
) {
    for y in 0..image.height {
        let dy = at_y + y;
        if dy >= sheet_height {
            break;
        }
        for x in 0..image.width {
            let dx = at_x + x;
            if dx >= sheet_width {
                break;
            }
            let src = ((y * image.width + x) * 4) as usize;
            let dst = ((dy * sheet_width + dx) * 4) as usize;
            let alpha = image.rgba[src + 3] as u32;
            if alpha == 255 {
                sheet[dst..dst + 4].copy_from_slice(&image.rgba[src..src + 4]);
            } else if alpha > 0 {
                let inv = 255 - alpha;
                for channel in 0..4 {
                    sheet[dst + channel] = ((image.rgba[src + channel] as u32 * alpha
                        + sheet[dst + channel] as u32 * inv
                        + 127)
                        / 255) as u8;
                }
            }
        }
    }
}

fn sample_bilinear(sheet: &[u8], width: u32, height: u32, x: f32, y: f32) -> [u8; 4] {
    let x = x.clamp(0.0, (width - 1) as f32);
    let y = y.clamp(0.0, (height - 1) as f32);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let pixel = |px: u32, py: u32| -> &[u8] {
        let at = ((py * width + px) * 4) as usize;
        &sheet[at..at + 4]
    };
    let p00 = pixel(x0, y0);
    let p10 = pixel(x1, y0);
    let p01 = pixel(x0, y1);
    let p11 = pixel(x1, y1);
    let mut out = [0u8; 4];
    for channel in 0..4 {
        let top = p00[channel] as f32 * (1.0 - fx) + p10[channel] as f32 * fx;
        let bottom = p01[channel] as f32 * (1.0 - fx) + p11[channel] as f32 * fx;
        out[channel] = (top * (1.0 - fy) + bottom * fy).round() as u8;
    }
    out
}
