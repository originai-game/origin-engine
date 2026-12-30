//! glTF-source materials, shared by authored models, fracture interiors and
//! material libraries. These are not runtime StandardMaterial handles/records:
//! source images, doubleSided and extension fields have different semantics.
use super::super::{ContentRef, desc::Desc};
use og_api::wire::SurfaceDesc;
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::sync::OnceLock;

/// Omitted fields remain absent until the material domain normalizes them.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Material {
    /// Linear base RGB (glTF factor); not a runtime colour handle.
    pub color: Option<[f64; 3]>,
    /// A `file.surface`'s colour, normal, roughness, metalness and occlusion,
    /// in place of `map`, `normalMap`, `metalnessMap` and `aoMap`. `color`,
    /// `roughness` and `metalness` multiply its own, and are 1 unless said.
    /// A `part` wears it at its real size, a repeat every `size` metres, laid
    /// from the side each face looks to. A plant, creature or human, and a
    /// part in a surface with a `cut`, wears it over its uvs as an image is.
    /// Only a material among a `file.model`'s items takes one.
    #[schemars(extend("x-og-ref-factories" = ["surface"]))]
    pub surface: Option<ContentRef>,
    /// The metres one repeat of its maps covers, across and up: what a scan's
    /// page gives as its real size. A `part` or a `prop` then wears the maps as
    /// it wears a `surface`, in metres whatever its shape; without it a part
    /// wears them over its own uvs. A plant, creature or human wears them over
    /// its uvs either way. Only a material among a `file.model`'s items takes
    /// one, and a `surface` has its own `size`.
    #[schemars(extend("items" = {"type":"number", "exclusiveMinimum":0}, "x-og-unit" = "m"))]
    pub tile: Option<[f64; 2]>,
    #[schemars(range(min = 0, max = 1))]
    pub opacity: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub metalness: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub roughness: Option<f64>,
    /// Linear emitted RGB, multiplied by emissiveIntensity.
    pub emissive: Option<[f64; 3]>,
    #[schemars(range(min = 0))]
    pub emissive_intensity: Option<f64>,
    pub double_sided: Option<bool>,
    /// Alpha-mask cutoff takes precedence over opacity blending.
    #[schemars(range(min = 0, max = 1))]
    pub alpha_test: Option<f64>,
    /// The colour image, by its path in the module, as every map here:
    /// `assets/textures/brick.jpg`. `file.materials` alone leaves `assets/`
    /// out: `textures/brick.jpg`.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub map: Option<String>,
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub normal_map: Option<String>,
    pub normal_scale: Option<f64>,
    /// Roughness in green, metalness in blue.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub metalness_map: Option<String>,
    /// Ambient occlusion in red.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub ao_map: Option<String>,
    #[schemars(range(min = 0, max = 1))]
    pub transmission: Option<f64>,
    #[schemars(range(min = 1, max = 3))]
    pub ior: Option<f64>,
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub thickness: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub clearcoat: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub clearcoat_roughness: Option<f64>,
    /// Car paint, the whole of it by this one field: `{ color, carPaint: 1 }`
    /// (StandardMaterialDesc.carPaint). Left out beside it, clearcoat is 1,
    /// clearcoatRoughness 0.03, metalness 0.5 and roughness 0.4. The value is
    /// how wavy the lacquer is: 1 a car off the line, 0.2 one polished flat.
    #[schemars(range(min = 0, max = 1))]
    pub car_paint: Option<f64>,
    /// How far light scatters under the surface before it leaves, as skin,
    /// wax and gums do: StandardMaterial.subsurface.
    #[schemars(range(min = 0, max = 1))]
    pub subsurface: Option<f64>,
    /// The scattering distance of red, green and blue.
    #[schemars(inner(range(min = 0)), extend("x-og-unit" = "m"))]
    pub subsurface_radius: Option<[f64; 3]>,
    /// An eye: the iris's radius in uv round the middle of the map. The map
    /// within it is seen through a cornea of `ior`.
    #[schemars(range(min = 0, max = 0.5))]
    pub iris_radius: Option<f64>,
    /// How deep the iris lies under the cornea, in iris radii.
    #[schemars(range(min = 0))]
    pub iris_depth: Option<f64>,
    /// Diffuse transmission through thin leaves; enables both faces.
    #[schemars(range(min = 0, max = 1))]
    pub translucency: Option<f64>,
    /// Zero evergreen; one deciduous.
    #[schemars(range(min = 0, max = 1))]
    pub season: Option<f64>,
    #[schemars(inner(range(min = 0)))]
    pub autumn_color: Option<[f32; 3]>,
    #[schemars(inner(range(min = 0)))]
    pub autumn_color2: Option<[f32; 3]>,
    #[schemars(range(min = -og_render_data::foliage::LeafSeason::MAX_SHIFT, max = og_render_data::foliage::LeafSeason::MAX_SHIFT), extend("x-og-unit" = "days"))]
    pub season_shift: Option<f32>,
    /// Snow that lies on it whatever the weather (StandardMaterialDesc.snow).
    #[schemars(range(min = 0, max = 1))]
    pub snow: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub grime: Option<f64>,
    #[schemars(inner(range(min = 0)))]
    pub grime_color: Option<[f64; 3]>,
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub grime_height: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub stains: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub scuffs: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    pub stochastic: Option<f64>,
}

impl Material {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<Material>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("material input schema"))
    }
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct MaterialsInput {
    /// Order is stable; duplicate names and generation requirements are checked
    /// together by the material-library validator.
    pub materials: Vec<LibraryMaterial>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibraryMaterial {
    #[schemars(length(min = 1))]
    pub name: String,
    /// Material labels produced by building, district and road surfaces. A library without `iron`, a door leaf's hinges and pulls, gets a dark wrought one.
    #[schemars(length(min = 1), inner(length(min = 1)))]
    pub labels: Vec<String>,
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub weight: Option<f64>,
    /// Physical tile dimensions. Both dimensions are strictly positive.
    #[schemars(extend("items" = {"type":"number", "exclusiveMinimum":0}, "x-og-unit" = "m"))]
    pub tile: Option<[f64; 2]>,
    pub vary: Option<Variation>,
    /// The maps the cook makes for it, as `file.surface`'s: what it is
    /// (`wood`, `boards`, `tiles`, `brick`, `stone`...), the metres of one
    /// repeat (`size`, in place of `tile`) and its own `color`, which
    /// `surface`'s color, roughness and metalness multiply. It brings every
    /// map, so none, no `brief` and no `generate` stands beside it.
    pub pattern: Option<Desc<SurfaceDesc>>,
    /// How many years show on a plaster wall (see `surface`): 1 as left out,
    /// 0 a new coat, clean and whole.
    #[schemars(range(min = 0, max = 1))]
    pub wear: Option<f64>,
    #[schemars(length(min = 1))]
    pub brief: Option<String>,
    /// Explicit image-map preparation input, not a TS executor or runtime handle.
    pub generate: Option<Generate>,
    pub facade: Option<bool>,
    #[schemars(range(min = -1, max = 1), extend("x-og-unit" = "m"))]
    pub relief: Option<f64>,
    /// Brightness trends wider than this many metres levelled in the made
    /// map, finer detail kept: the ramp the periodic step spreads over a
    /// tile when one edge differs from the other all along it (a board's
    /// gap on one, its face on the other) and any falloff the image was
    /// drawn with, so a surface spanning a tile's edge stays one tone. Not
    /// on a facade. Absent, the periodic map is kept as made.
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
    pub flatten: Option<f64>,
    #[schemars(inner(range(min = 0, max = 1)))]
    pub roughness_range: Option<[f64; 2]>,
    pub occlusion: Option<Occlusion>,
    /// glTF material fields shared with authored models and fracture surfaces.
    /// One that covers `wall`, opaque, not metal and naming no map, is
    /// plaster, and needs nothing but its colour. The cook gives it a normal
    /// and a roughness map of trowelled render (og.procgen.surface's
    /// plaster), one repeat a `tile` (2.4 m left out), as strong as
    /// `normalScale` (0: flat), and by `wear` the marks of its years: damp
    /// climbing from the ground (`grime`), knocks at its foot (`scuffs`),
    /// rain runs under sills, courses and eaves (`stains`), no two houses
    /// alike (`vary`). Any of these fields given is taken as given. A map,
    /// `pattern`, `brief` or `generate` of its own replaces it all.
    pub surface: Material,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Generate {
    /// Authored image used to prepare the explicitly named map destinations.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    pub source: String,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Variation {
    #[schemars(range(min = 0, max = 0.5))]
    pub value: Option<f64>,
    #[schemars(range(min = 0, max = 0.5))]
    pub warmth: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Occlusion {
    #[schemars(range(min = 0, max = 1))]
    pub strength: f64,
    #[schemars(range(min = 1, max = 64), extend("x-og-unit" = "px"))]
    pub radius: u32,
}

impl MaterialsInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<MaterialsInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("materials input schema"))
    }
}
