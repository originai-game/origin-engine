//! Thin interop formats for `og-shape`: glTF/GLB, OBJ, STL, USD, and URDF
//! export plus thin import adapters backed by the workspace's single canonical
//! codecs (`image`, `serde_json`, `draco-core`, `og-bundle`). Linked by tools
//! only, never the runtime (`crates/og-core/tests/layers.rs`).

pub mod gltf;
pub mod import;
pub mod model;
pub mod obj;
pub mod stl;
pub mod texture;
pub mod urdf;
pub mod usd;

pub use import::import;
pub use model::{AtlasExport, ModelFiles, Packed, pack};
