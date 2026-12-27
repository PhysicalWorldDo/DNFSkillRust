//! Reader and interpreter for the project-owned `.dnfscript` text language.

pub mod ast;
pub mod bindings;
mod job_assets;
pub use bindings::{ObjectScript, SkillScript, SoundScript};
pub use job_assets::actor_motion_path;
pub mod lexer;
pub mod model;
pub mod parser;
pub mod store;

pub use ast::{Block, Document, Field, Value};
pub use lexer::{LexError, Span};
pub use model::{
    AttackScript, BlendMode, CharacterLayer, CharacterScript, FlipMode, FrameImage, FrameScript,
    LayerScript, MotionScript, RoomAnimation, RoomScript, ScriptKind,
};
pub use parser::{ParseError, parse_document};
pub use store::{LoadError, ScriptSet};

#[cfg(test)]
#[path = "../build_support/check_refs.rs"]
mod check_refs;
#[cfg(test)]
#[path = "../build_support/source.rs"]
mod source;
