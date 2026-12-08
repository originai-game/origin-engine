//! Texture image headers ([`ImageInfo`], [`Texture`]) and the image
//! decode/encode hook ([`Codec`]) passed into preview, UV view and bake.

pub use og_shape::scene::image::{ImageInfo, Texture};

/// How the tools read and write image files, as functions: an image
/// file's bytes to RGBA8 (or why not), and RGBA8 to PNG bytes.
#[derive(Clone, Copy, Debug)]
pub struct Codec {
    /// Decodes an image file to RGBA8.
    pub decode: fn(&[u8]) -> Result<crate::Image, String>,
    /// Encodes RGBA8 as PNG.
    pub png: fn(&crate::Image) -> Vec<u8>,
}
