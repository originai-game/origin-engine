//! Raw source inputs, before file resolution and source-dependent defaults.
//! Existing PCM, field and icon input records are reused unchanged. The other
//! legacy parsers return normalized IR (numeric texture kinds, resolved paths,
//! source-dependent sky flags), which is deliberately not an author interface.
pub use og_bundle::field::FieldData;

use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::sync::OnceLock;

/// Typed PCM source data entering the sound import/encoding path.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct PcmInput {
    /// Sample rate in hertz; no resampling before the codec import.
    #[schemars(range(min = 8000, max = 192000), extend("x-og-unit" = "Hz"))]
    pub rate: u32,
    /// One mono channel or interleaved stereo.
    #[schemars(range(min = 1, max = 2))]
    pub channels: u32,
    /// Finite PCM samples, at least one complete interleaved frame.
    #[schemars(length(min = 1))]
    pub samples: Vec<f32>,
}

impl PcmInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<PcmInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("PCM schema"))
    }

    pub fn shape(&self) -> Result<(u32, u32, u64), String> {
        if !(8000..=192000).contains(&self.rate)
            || !(1..=2).contains(&self.channels)
            || self.samples.is_empty()
            || !self.samples.len().is_multiple_of(self.channels as usize)
            || self.samples.iter().any(|v| !v.is_finite())
        {
            return Err("PCM source needs rate 8000..192000, channels 1 or 2 and at least one complete frame of finite samples".into());
        }
        Ok((
            self.rate,
            self.channels,
            (self.samples.len() / self.channels as usize) as u64,
        ))
    }
}

/// An icon declaration; SVG validation and distance-field baking stay native.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("required" = ["icons"]))]
#[serde(default, deny_unknown_fields)]
pub struct IconSet {
    /// Canonical directory of SVGs relative to the owning module, for example
    /// assets/icons. No source-file-relative or asset-root fallback.
    pub source: String,
    /// Square MSDF glyph size in pixels.
    #[schemars(range(min = 1, max = 512), extend("x-og-unit" = "px"))]
    pub size: u32,
    /// MSDF distance range in pixels.
    #[schemars(range(min = 1, max = 512), extend("x-og-unit" = "px"))]
    pub range: u32,
    /// The join of a stroked path that names none (`join`; SVG's miter).
    pub join: IconJoin,
    /// (name, SVG file stem), in index order.
    /// Unique names and paths beneath source are checked by the icon validator.
    #[schemars(length(min = 1, max = 6400), inner(inner(length(min = 1))))]
    pub icons: Vec<(String, String)>,
    /// A toned icon's outline width and shadow offset, in 24ths of the em.
    #[schemars(extend("x-og-unit" = "em/24", "prefixItems" = [
        {"type":"number", "format":"float", "minimum":0, "maximum":4},
        {"type":"number", "format":"float", "minimum":-4, "maximum":4},
        {"type":"number", "format":"float", "minimum":-4, "maximum":4}
    ]))]
    pub sticker: [f32; 3],
}

impl IconSet {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<IconSet>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("icons schema"))
    }
}

impl Default for IconSet {
    fn default() -> Self {
        Self {
            source: "assets/icons".into(),
            size: 48,
            range: 8,
            join: IconJoin::Miter,
            icons: Vec::new(),
            sticker: [0.0; 3],
        }
    }
}

/// How a stroke's segments meet at a corner (SVG's `stroke-linejoin`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum IconJoin {
    /// Out to the point where the two edges meet (within the miter limit).
    #[default]
    Miter,
    /// An arc around the corner.
    Round,
    /// Cut straight across the corner.
    Bevel,
}

/// What an environment bakes from.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum EnvironmentSource {
    /// An equirectangular HDR or sRGB image.
    Equirect(#[schemars(length(min = 1), extend("x-og-input" = "bytes"))] String),
    /// A KTX2 cube map.
    Ktx2(#[schemars(length(min = 1), extend("x-og-input" = "bytes"))] String),
    /// Six face images, +x −x +y −y +z −z.
    Faces(#[schemars(inner(length(min = 1)), extend("x-og-input" = "bytes"))] [String; 6]),
}

impl EnvironmentSource {
    pub fn files(&self) -> Vec<String> {
        match self {
            EnvironmentSource::Equirect(f) | EnvironmentSource::Ktx2(f) => vec![f.clone()],
            EnvironmentSource::Faces(f) => f.to_vec(),
        }
    }
}

/// An ordered array of equally-sized external images. File resolution,
/// dimensions and encoder compatibility remain texture-array domain checks.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct TextureArrayInput {
    #[serde(default)]
    pub kind: TextureKind,
    /// Explicit canonical paths relative to the owning module (e.g.
    /// assets/tiles/grass.png), without sibling or asset-root fallback.
    #[schemars(length(min = 1, max = 256), inner(length(min = 1)), extend("x-og-input" = "bytes"))]
    pub layers: Vec<String>,
}

#[derive(Default, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum TextureKind {
    #[default]
    Color,
    Normal,
    Linear,
    Single,
    Pixel,
}

/// Sky source and explicit overrides. Omission is retained, not replaced by
/// normalized defaults: e.g. LDR extracts the sun while HDR keeps it. Source
/// compatibility, prefilter/sample conflicts, hemisphere/ground relationships,
/// image dimensions and power-of-two size remain environment domain checks.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnvironmentInput {
    /// Explicit canonical paths under the owning module's assets/ or sources/.
    /// No sibling lookup or project asset-root fallback.
    pub source: EnvironmentSource,
    /// Face side in texels. Omitted: 128, or the prefiltered cube's own size.
    #[schemars(range(min = og_render_data::ENVIRONMENT_MAP_MIN_SIZE, max = og_render_data::ENVIRONMENT_MAP_MAX_SIZE), extend("x-og-unit" = "px"))]
    pub size: Option<u32>,
    /// Radiance multiplier; omitted: 1.
    #[schemars(range(min = 0))]
    pub intensity: Option<f32>,
    /// Rotation about the vertical axis; omitted: 0 degrees.
    #[schemars(extend("x-og-unit" = "deg"))]
    pub rotation: Option<f32>,
    /// GGX samples per texel; omitted: 256. Forbidden for a prefiltered cube.
    #[schemars(range(min = 16, max = 4096))]
    pub samples: Option<u32>,
    /// Use the KTX2 cube's existing mip chain; omitted: false.
    pub prefiltered: Option<bool>,
    /// Omitted: extract for LDR images, keep for HDR and KTX2.
    pub sun: Option<Sun>,
    pub hemisphere: Option<Hemisphere>,
    /// Linear RGB ground tint, requires an upper-hemisphere equirectangular image.
    #[schemars(inner(range(min = 0, max = 1)))]
    pub ground: Option<[f32; 3]>,
    /// Inverse tone-mapping strength; omitted: 0.25, zero disables it.
    #[schemars(range(min = 0, max = 0.9))]
    pub expand: Option<f32>,
    /// Estimated LDR sun multiplier; omitted: 1.
    #[schemars(range(min = 0, max = 100))]
    pub sun_boost: Option<f32>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Sun {
    Extract,
    Keep,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Hemisphere {
    Upper,
}

impl TextureArrayInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<TextureArrayInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("texture array input schema"))
    }
}

impl EnvironmentInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<EnvironmentInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("environment input schema"))
    }
}
