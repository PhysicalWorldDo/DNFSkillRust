//! Presentation-independent draw descriptions. GPU and CPU backends will
//! consume the same DrawList once the first motion frame is decoded.

pub mod cpu;
mod interpolation;
mod shader;
pub use interpolation::{DrawOptions, FrameTransform};
pub mod scenes;
mod weapon;

pub use cpu::{
    RenderError, RgbaCanvas, SceneSprite, draw_hit_burst, draw_sprites, render_motion_frame,
    render_motion_frame_with_avatar, render_scene, write_png,
};
pub use scenes::room_background;
