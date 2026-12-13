//! Thin interop formats for `og-shape`: glTF/GLB and OBJ
//! export plus thin import adapters backed by the workspace's single canonical
//! codecs (`image`, `serde_json`, `draco-core`, `og-bundle`). Linked by tools
//! only, never the runtime (`crates/og-core/tests/layers.rs`).

pub mod gltf;
pub mod import;
pub mod obj;
pub mod texture;

pub use import::import;
