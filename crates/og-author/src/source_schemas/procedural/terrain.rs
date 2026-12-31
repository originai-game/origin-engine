//! Terrain source data, its generation (the IDL's TerrainDesc) and materials,
//! without embedded author scripts.
use super::{ContentRef, InputSchema, JsonSchema, OnceLock};
use crate::generator::Heightfield;
use crate::source_schemas::desc::Desc;
use og_api::wire::{TerrainDesc, TerrainGround, TerrainSoftDesc, TerrainTrackLook};
use serde::Deserialize;

/// The land of a scene: its heights, grown in stages from noise or taken from an image, and the
/// materials that lie on it.
///
/// Say what the place is and list the stages that make it, in this order: relief (`gullies`,
/// `erosion`, `thermal`), then `water` for its rivers and lakes with their beds and banks, `roads`
/// and `plots`, `cliffs` where it is steep, `slopes`, and `materials` last. The materials stage paints
/// `layers` by what the ground is (slope, height, nearness to water, drainage, talus), three or more
/// of them with a `breakup`, so that no edge follows a contour.
///
/// On it stand og.Terrain (the ground, drawn and solid), og.TerrainWater (the water its stages made), file.scatter
/// (trees, rocks), og.GroundCover (grass, flowers, litter) and file.buildings.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-order" = ["generate", "layers", "tracks", "source", "size"], "x-og-aliases" = "generate terrain, river generation, drainage, procedural terrain, heightmap, mountains, valleys, hills, island, fluvial erosion, stream power, hydraulic erosion, thermal erosion, rivers, lakes, sea, shore, biomes, materials, terrain texturing, landscape, world generation, Unity Terrain, Gaea, World Machine, terrain edit layer, sculpt, flatten a building pad, paint terrain, hand edits that survive regeneration"))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TerrainInput {
    /// The heightfield og.procgen.heightmap makes: samples, size, seed, sea,
    /// an optional noise source and the stages, in order, among them edit
    /// layers (`{ kind: "edit", edits: [...] }`: raise, flatten, smooth,
    /// stamp, paint, hole and fill in metres about the terrain's centre,
    /// kept when the seed or an earlier stage changes). Absent, `source`'s
    /// samples are the terrain as they are.
    pub generate: Option<Desc<TerrainDesc>>,
    /// Up to sixteen material layers, painted by `generate`'s materials stage: og.terrain.create's TerrainLayerDesc says what each field does. One without textures is its colour under a procedural grain.
    #[schemars(length(max = 16))]
    pub layers: Option<Vec<TerrainLayerInput>>,
    /// How the wheel ruts of its roads are drawn.
    pub tracks: Option<Desc<TerrainTrackLook>>,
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
    /// Solid where an og.Terrain places it (default true). false: only drawn,
    /// for ground no one reaches, such as far mountains.
    pub collision: Option<bool>,
    pub lod: Option<TerrainLod>,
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
        /// Its colour texture (sRGB; its alpha is the height `heightBlend` reads).
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        albedo: Option<ContentRef>,
        /// Its normal map.
        #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
        normal: Option<ContentRef>,
        /// Linear; multiplies the texture. A layer without one is this colour under a grain of clods and grit.
        color: Option<[f32; 3]>,
        /// 0.9 when absent.
        #[schemars(range(min = 0, max = 1))]
        roughness: Option<f32>,
        /// Metres per repeat of its textures (4).
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
        tile: Option<f32>,
        /// For rock on steep ground: projected from the sides as well, so it does not stretch.
        triplanar: Option<bool>,
        /// How strongly its normal map bends the surface (1).
        #[schemars(range(min = 0, max = 4))]
        normal_strength: Option<f32>,
        /// The flattest and steepest slope it shows on.
        #[schemars(extend("x-og-unit" = "degrees"))]
        slope: Option<[f32; 2]>,
        #[schemars(range(min = 0), extend("x-og-unit" = "degrees"))]
        slope_fade: Option<f32>,
        /// The lowest and highest height it shows at.
        #[schemars(extend("x-og-unit" = "m"))]
        altitude: Option<[f32; 2]>,
        #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
        altitude_fade: Option<f32>,
        /// How far the texture's repeat is broken (0.7).
        #[schemars(range(min = 0, max = 1))]
        anti_tiling: Option<f32>,
        /// Whether the texture lies one way (wind ripples, furrows), so that breaking its repeat
        /// does not turn it. Left out: true where `albedo` is file.surface's dry `sand`.
        directed: Option<bool>,
        /// How crisp its edge with the next layer is where `heightBlend` blends them.
        #[schemars(range(min = 0, max = 1))]
        height_contrast: Option<f32>,
        /// How far it settles into the hollows of the layers under it: snow, sand, silt.
        #[schemars(range(min = 0, max = 1))]
        cover: Option<f32>,
        /// A slow drift of tone over the ground, so that a field of it is not one tint (0.35).
        #[schemars(range(min = 0, max = 1))]
        macro_tint: Option<f32>,
        /// What the drift's patches multiply its colour by: a drier, yellower grass among green.
        macro_color: Option<[f32; 3]>,
        /// Gullies and spurs shaded on its slopes (0.35).
        #[schemars(range(min = 0, max = 1))]
        macro_relief: Option<f32>,
        /// Metres its height map moves the ground near the camera: stones that stand up.
        #[schemars(range(min = 0, max = 4), extend("x-og-unit" = "m"))]
        displacement: Option<f32>,
        /// How much each stone of its pattern takes its own tone.
        #[schemars(range(min = 0, max = 1))]
        cell_variation: Option<f32>,
        /// Metres from one bed of rock to the next, drawn on its slopes. 0: none. Left out: 0.3 of
        /// its `tile` for a layer without maps, on its steep faces; none for one with them, nor under a
        /// stylised look (og.Stylise, og.MaterialStyle).
        #[schemars(range(min = 0, max = 1000), extend("x-og-unit" = "m"))]
        bedding: Option<f32>,
        surface_only: Option<bool>,
        /// Times finer its normal map is read again near the camera: grain underfoot.
        #[schemars(range(min = 0, max = 64))]
        detail: Option<f32>,
        #[schemars(range(min = 0, max = 4))]
        detail_strength: Option<f32>,
        /// Contacts' and physics queries' `surfaceTag` where this layer weighs most.
        surface_tag: Option<u32>,
        /// Which ground that gives this is, if any: write it for every layer of snow, mud, sand or
        /// loose dirt, and wheels, feet and bodies sink into it and leave their marks. Left out,
        /// an `albedo` of file.surface's `snow` is snow, one of its `sand` with a
        /// `moisture` under 0.4 is sand and one of its `soil` with 0.4 or more is mud; every other layer is hard.
        ground: Option<Desc<TerrainGround>>,
        /// What of its `ground` is otherwise here, one by one; `soft: { depth: 0 }` keeps it hard.
        soft: Option<Desc<TerrainSoftDesc>>,
    }
}
