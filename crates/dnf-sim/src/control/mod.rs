//! Deterministic control-layer primitives being migrated from the legacy
//! 115us `striker/arena.mjs` and its per-profession subclasses.
//!
//! The first slice covers the exact clock/scaling rules, random domains and
//! event ledger needed by Rust skill controllers. It intentionally does not
//! claim to be a completed Arena yet; collision, objects, buffs and the
//! per-skill hooks build on these types in subsequent modules.

mod arena;
mod clip;
mod event;
mod geometry;
mod rng;
mod substep;

pub use arena::{
    ActiveTrack, ActorState, ArenaError, ArenaOptions, CastRecord, ControlArena, ControlScript,
    ObjectTrack, Pose, SlideMotion, TargetOption, TargetState,
};
pub use clip::{Clip, ClipFrame};
pub use event::{ControlEvent, EventLog, EventOrigin};
pub use geometry::{VolumeOrigin, bounds, overlaps, scale_box, swept_hit};
pub use rng::{RandomDomains, SimRng};
pub use substep::collision_substeps;
