//! Deterministic procedural content generation.
//!
//! Operations take geometry and return new geometry. Fields describe values that are
//! computed later, for each element. See `docs/ARCHITECTURE.md`.

mod attribute;
mod error;
mod field;
mod geometry;
pub mod kit;
pub mod math;
pub mod operations;
mod space;

pub use attribute::{Attribute, Meaning, Values};
pub use error::{Error, Holds};
pub use field::Field;
pub use geometry::{Geometry, Level, Primitive};
