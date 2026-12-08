//! Origin Engine draw commands: what a frame asks og-render to draw over
//! the scene, as plain data. og-ui writes it and og-render draws it, so
//! the UI never links the renderer.
//!
//! - [`Overlay`]: screen-space sprites, text and clip rectangles.
//! - [`paint::Paint`]: og-ui's paint arena, drawn by the paint pass.
//! - [`ui`]: the blend modes, materials, filters and paths the paint arena
//!   draws through.
//! - The resource handles ([`TextureHandle`], ...) a scene
//!   gives what is added to it.
//! - [`ColorFilter`]: the colour vision filter over the presented frame.
//! - [`RangeLimit`]: how far over SDR white the presented frame may go.

mod color_vision;
pub mod glyphs;
mod handles;
pub mod paint;
mod range_limit;
mod sprites;
pub mod ui;

pub use color_vision::{ColorFilter, ColorVision, ColorVisionFilter};
pub use handles::*;
/// The path model ([`UiPath`]'s `BezPath`) and its geometry.
pub use kurbo;
pub use range_limit::RangeLimit;
pub use sprites::*;
pub use ui::{
    UI_MATERIAL_PARAMS, UiBlend, UiBuiltin, UiFillRule, UiFilter, UiFilterComposite, UiFilterInput,
    UiFilterOp, UiFilterPrimitive, UiLight, UiMaterialHandle, UiOrientation, UiPath, UiTransfer,
    flatten_cubic, parse_svg_path, polylines,
};
