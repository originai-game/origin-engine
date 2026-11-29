//! Terrain source data, its generation (the IDL's TerrainDesc) and materials,
//! without embedded author scripts.
use super::{ContentRef, InputSchema, JsonSchema, OnceLock, Reflected};
use crate::cook::source_schemas::desc::Desc;
use crate::cook::{generator::Heightfield, source_schemas::world::geometry::Geometry};
use og_api::wire::TerrainDesc;
use serde::Deserialize;

/// A terrain's source, processing and material declarations. Sample counts,
/// ascending bands, channels, layer indices and projected edits remain domain
/// validation; this does not run or replace the existing terrain cooker.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-aliases" = "generate terrain, river generation, drainage, procedural terrain, heightmap, mountains, valleys, hills, island, fluvial erosion, stream power, hydraulic erosion, thermal erosion, rivers, lakes, sea, shore, biomes, materials, terrain texturing, landscape, world generation, Unity Terrain, Gaea, World Machine"))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TerrainInput {
    /// The heightfield og.procgen.heightmap makes: samples, size, seed, sea,
    /// an optional noise source and the stages, in order. Absent, `source`'s
    /// samples are the terrain as they are.
    pub generate: Option<Desc<TerrainDesc>>,
    /// An image or an evaluated TS heightfield: `generate`'s source when it
    /// has no noise (its columns and rows then equal `generate`'s).
    pub source: Option<TerrainSource>,
    /// Positive world extents along X and Z, in metres, for a terrain that
    /// is not generated (a metre per sample when absent); `generate.size` otherwise.
    #[schemars(extend("items" = {"type": "number", "format": "float", "exclusiveMinimum": 0}, "x-og-unit" = "m"))]
    pub size: Option<[f32; 2]>,
    /// The preserve stage's weights: a field of `generate`'s columns × rows, one channel, in 0..1.
    #[schemars(extend("x-og-ref-kinds" = ["field"]))]
    pub preserve: Option<ContentRef>,
    /// RGBA control images, one per four layers. Exclusive with a materials stage.
    #[schemars(length(min = 1, max = 4), extend("x-og-input" = "bytes"))]
    pub control: Option<Vec<String>>,
    /// Raw hole image relative to the owning module: black/transparent cuts cells.
    #[schemars(extend("x-og-input" = "bytes"))]
    pub holes: Option<String>,
    #[schemars(range(min = 16, max = 1024), extend("x-og-unit" = "quads"))]
    pub tile: Option<u32>,
    #[schemars(range(min = 0))]
    pub height_blend: Option<f32>,
    pub cast_shadows: Option<bool>,
    pub collision: Option<bool>,
    pub lod: Option<TerrainLod>,
    #[schemars(length(max = 16))]
    pub layers: Option<Vec<TerrainLayerInput>>,
    #[schemars(extend("x-og-ref-kinds" = ["texture-array"]))]
    pub albedo_array: Option<ContentRef>,
    #[schemars(extend("x-og-ref-kinds" = ["texture-array"]))]
    pub normal_array: Option<ContentRef>,
    /// Brushes and stamps in their written order, after generation/processing.
    pub edits: Option<Vec<TerrainEdit>>,
}

impl TerrainInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<TerrainInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("terrain input schema"))
    }
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum TerrainSource {
    Image {
        /// PNG/EXR source relative to the owning module; first channel is height.
        #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
        source: String,
        /// Metres corresponding to image intensities zero and one.
        #[schemars(extend("x-og-unit" = "m"))]
        height: Option<[f32; 2]>,
    },
    /// An already evaluated TS heightfield, never a script path or text program.
    Heightfield {
        /// The shared heightfield's domain validator checks rows × columns and finiteness.
        field: Heightfield,
        /// One byte per cell, `(columns - 1) × (rows - 1)` row-major; non-zero cuts the
        /// cell out (og.procgen.terrainVolume's holes). Exclusive with the `holes` image.
        holes: Option<Vec<u8>>,
    },
}

input! {
    TerrainLod {
        /// Zero uses the source sample spacing.
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        spacing: Option<f32>,
        #[schemars(extend("x-og-unit" = "quads"))]
        ring: Option<u32>,
    }
}
input! {
    TerrainLayerInput {
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        albedo: Option<ContentRef>,
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        normal: Option<ContentRef>,
        albedo_layer: Option<u32>,
        normal_layer: Option<u32>,
        color: Option<[f32; 3]>,
        #[schemars(range(min = 0, max = 1))]
        roughness: Option<f32>,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
        tile: Option<f32>,
        triplanar: Option<bool>,
        #[schemars(range(min = 0, max = 4))]
        normal_strength: Option<f32>,
        #[schemars(extend("x-og-unit" = "degrees"))]
        slope: Option<[f32; 2]>,
        #[schemars(range(min = 0), extend("x-og-unit" = "degrees"))]
        slope_fade: Option<f32>,
        #[schemars(extend("x-og-unit" = "m"))]
        altitude: Option<[f32; 2]>,
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        altitude_fade: Option<f32>,
        #[schemars(range(min = 0, max = 90), extend("x-og-unit" = "degrees"))]
        project_slope: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        anti_tiling: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        height_contrast: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        macro_variation: Option<f32>,
        macro_color: Option<[f32; 3]>,
        #[schemars(range(min = 0, max = 4), extend("x-og-unit" = "m"))]
        displacement: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        cell_variation: Option<f32>,
        surface_only: Option<bool>,
        #[schemars(range(min = 0, max = 64))]
        detail: Option<f32>,
        #[schemars(range(min = 0, max = 4))]
        detail_strength: Option<f32>,
        #[schemars(range(min = 0, max = 64))]
        far: Option<f32>,
        #[schemars(range(min = 0, max = 100000), extend("x-og-unit" = "m"))]
        far_distance: Option<f32>,
    }
}

pub struct Transform;
impl super::super::reflected::RecordMarker for Transform {
    const NAME: &'static str = "Transform";
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum TerrainEdit {
    Brush {
        mode: BrushMode,
        #[schemars(extend("x-og-unit" = "m"))]
        center: [f32; 3],
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
        radius: f32,
        /// Raise/lower use metres; other brush modes clamp strength to one.
        #[schemars(range(min = 0))]
        strength: Option<f32>,
        #[schemars(range(min = 0, max = 1))]
        falloff: Option<f32>,
        #[schemars(range(max = 15))]
        layer: Option<u32>,
    },
    Stamp {
        geometry: Box<Geometry>,
        /// Existing Transform reflection supplies placement, never a copied field table.
        transform: Option<Reflected<Transform>>,
        mode: Option<StampMode>,
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        depth: Option<f32>,
    },
}
words!(BrushMode {
    Raise,
    Lower,
    Flatten,
    Smooth,
    Paint,
    Hole,
    Fill
});
words!(StampMode { Carve, Hole });
