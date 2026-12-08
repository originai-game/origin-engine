//! Origin Engine asset conformance (`og-conform`):
//! material synthesis, mesh repair/checks, and 2D texture preparation.

pub mod materials;
pub mod mesh;
pub mod texture2d;

/// A decoded RGBA8 image shared across conformance and cook pipelines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
