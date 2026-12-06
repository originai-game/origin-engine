//! og-ui's data below its stages: rectangles and insets in CSS pixels,
//! viewports, haptics, and host input routing snapshots.

mod haptic;
mod rect;
pub mod routing;
mod viewport;

pub use haptic::*;
pub use rect::*;
pub use routing::*;
pub use viewport::*;
