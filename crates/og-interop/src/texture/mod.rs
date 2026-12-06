//! Texture decoding, PNG/WebP encoding, and budget downsizing backed by the
//! workspace's single `image` and `og-bundle` codecs.

use std::fmt;

use image::ImageEncoder;
use og_bundle::format::{TextureMeta, codec, kind};
use og_bundle::ktx2;
use og_bundle::runtime::CookedTexture;
use og_shape::tools::image::Texture;
use og_shape::tools::preview::Image;

mod budget;
pub mod decode;
pub use budget::*;
pub use decode::*;

/// How far to shrink. The zero value changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Downsize {
    /// The longest side allowed, in texels; 0 is no limit. A larger map is
    /// scaled so its longest side is exactly this, keeping its aspect.
    pub max: u32,
    /// The map holds colour (sRGB: averaged in linear light); otherwise
    /// data, averaged as stored.
    pub color: bool,
}

/// Why a texture could not be resized or decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextureError {
    /// The image is broken or not an image (what).
    Format(String),
    /// A kind of image this decoder does not read (which).
    Unsupported(String),
}

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextureError::Format(w) => write!(f, "not a readable image: {w}"),
            TextureError::Unsupported(w) => write!(f, "not decoded: {w}"),
        }
    }
}

impl std::error::Error for TextureError {}

/// Decodes a PNG, JPEG, WebP, or KTX2 (RGBA8 / Basis ETC1S / UASTC) image to RGBA8.
pub fn decode(bytes: &[u8]) -> Result<Image, TextureError> {
    if bytes.starts_with(&ktx2::IDENTIFIER) {
        return decode_ktx2(bytes);
    }
    let img = image::load_from_memory(bytes).map_err(|e| TextureError::Format(e.to_string()))?;
    let rgba = img.to_rgba8();
    Ok(Image {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// Encodes an RGBA8 image as PNG using the workspace's single `image` crate.
pub fn encode_png(image: &Image) -> Vec<u8> {
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            &image.rgba,
            image.width,
            image.height,
            image::ExtendedColorType::Rgba8,
        )
        .expect("in-memory PNG encode");
    out
}

/// Encodes an RGBA8 image as lossless WebP using the workspace's `image` crate.
pub(crate) fn webp_of(name: &str, img: &Image) -> Result<Texture, TextureError> {
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out)
        .write_image(
            &img.rgba,
            img.width,
            img.height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| TextureError::Format(e.to_string()))?;
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    Ok(Texture {
        name: format!("{stem}.webp"),
        mime: "image/webp".into(),
        bytes: out,
    })
}

/// Re-encodes a texture map as lossless WebP using the workspace's `image` crate.
pub fn to_webp(texture: &Texture) -> Result<Option<Texture>, TextureError> {
    let img = decode(&texture.bytes)?;
    webp_of(&texture.name, &img).map(Some)
}

fn decode_ktx2(bytes: &[u8]) -> Result<Image, TextureError> {
    let info = ktx2::parse(bytes).map_err(TextureError::Format)?;
    let srgb = info.vk_format == ktx2::VK_FORMAT_R8G8B8A8_SRGB
        || (info.vk_format == 0 && info.transfer == 2);
    let codec_id = match (info.color_model, info.vk_format) {
        (163, 0) => codec::ETC1S,
        (166, 0) => codec::UASTC,
        (_, ktx2::VK_FORMAT_R8G8B8A8_UNORM | ktx2::VK_FORMAT_R8G8B8A8_SRGB) => codec::RGBA8,
        (m, f) => {
            return Err(TextureError::Unsupported(format!(
                "KTX2 vkFormat {f} (color model {m})"
            )));
        }
    };
    let pixels = if codec_id == codec::RGBA8 {
        ktx2::decode_rgba8(bytes, 0)
            .map(|(_, _, px)| px)
            .map_err(TextureError::Format)?
    } else {
        let tex = CookedTexture::new(
            "ktx2".into(),
            TextureMeta {
                width: info.width,
                height: info.height,
                levels: info.levels.len() as u32,
                kind: if srgb { kind::COLOR } else { kind::LINEAR },
                codec: codec_id,
                color_space: if srgb { 0 } else { 1 },
                has_alpha: info.has_alpha as u32,
                supercompression: info.supercompression,
                mean_r: 1.0,
                mean_g: 1.0,
                mean_b: 1.0,
                content_hash_0: 0,
                content_hash_1: 0,
                content_hash_2: 0,
                content_hash_3: 0,
            },
            bytes.to_vec(),
            None,
            1,
        );
        tex.to_texture_data()
            .map(|d| d.rgba)
            .map_err(|e| TextureError::Format(e.to_string()))?
    };
    Ok(Image {
        width: info.width,
        height: info.height,
        rgba: pixels,
    })
}
