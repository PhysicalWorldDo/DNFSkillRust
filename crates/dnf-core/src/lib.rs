//! Shared, device-independent primitives for the Rust skill laboratory.

pub mod geometry;
pub mod id;
pub use id::{ProfessionKey, SkillKey, SkillKeyParseError};
pub mod time;

pub use geometry::{Box6, Point3, RectF};
pub use time::Tick;
