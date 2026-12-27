//! Device-independent practice sessions used by the window and parity tools.
mod prepare;
pub use prepare::{Media, convert_clip};
mod scenario;
pub use scenario::{Input, Scenario, ScenarioError};
mod report;
mod session;
pub use report::Report;
pub use session::{Session, SessionError};
