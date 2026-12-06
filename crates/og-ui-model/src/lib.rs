//! og-ui's data below its stages: rectangles and insets in CSS pixels,
//! the 2D transforms and the primitives of its saved bytes.

pub mod codec;
mod haptic;
mod rect;
mod transform;
mod viewport;

pub use haptic::*;
pub use rect::*;
pub use transform::*;
pub use viewport::*;
