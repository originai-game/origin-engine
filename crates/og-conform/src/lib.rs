//! Origin Engine asset conformance and normalization (`og-conform`):
//! deterministic material periodicity/normal/roughness/AO synthesis, 2D art
//! conformance kernels (Oklab colour, adaptive palettes, paint washes,
//! cleanEdge rotation, outlines, resampling), and flat mesh texture
//! abstraction.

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
