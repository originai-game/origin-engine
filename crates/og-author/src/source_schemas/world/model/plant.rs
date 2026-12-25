//! Plant growth and explicit branch paths. Branch topology, equal path/radius
//! counts, leaf ranges and named-material/season override conflicts are domain
//! checks; this describes every parser input without inferring any composition.
use super::*;

input!(Plant {
    kind: Option<PlantKind>,
    seed: Option<u32>,
    /// Metres to its neighbours in the stand it grew up in, whose shade cleared its lower stem; 0: it stood alone.
    #[schemars(range(min = 0, max = 200), extend("x-og-unit" = "m"))]
    stand: Option<f64>,
    /// What a long life did to it.
    veteran: Option<Veteran>,
    growth: Option<Growth>,
    #[schemars(range(max = 3))]
    levels: Option<u32>,
    trunk: Option<Level>,
    branch1: Option<Level>,
    branch2: Option<Level>,
    branch3: Option<Level>,
    /// Direction xyz and bending strength.
    force: Option<[f64; 4]>,
    crown: Option<Crown>,
    bark: Option<Bark>,
    material: Option<String>,
    leaves: Option<Leaves>,
    flowers: Option<Flowers>,
    #[serde(default)]
    branches: Vec<Branch>,
    /// Model-space minimum/maximum, metres; ordering is a domain check.
    #[schemars(extend("x-og-unit" = "m"))]
    bounds: Option<[[f64; 3]; 2]>,
    #[serde(default)]
    #[schemars(extend("x-og-unit" = "m"))]
    path: Vec<[f64; 3]>,
    leaf_geometry: Option<Geometry>,
    flower_geometry: Option<Geometry>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum PlantKind {
    Oak,
    Birch,
    Willow,
    Pine,
    Fir,
    Palm,
    Bamboo,
    Cactus,
    Shrub,
    Fern,
    Reed,
    Daisy,
    Tulip,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Growth {
    Deciduous,
    Evergreen,
    Rosette,
}

input!(Level {
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    length: Option<f64>,
    /// Trunk radius in metres; branch radius as a share of the parent's.
    #[schemars(range(min = 0))]
    radius: Option<f64>,
    #[schemars(range(min = 1, max = 64))]
    sections: Option<u32>,
    #[schemars(range(min = 3, max = 32))]
    segments: Option<u32>,
    #[schemars(range(min = 0, max = 1))]
    taper: Option<f64>,
    #[schemars(extend("x-og-unit" = "rad"))]
    gnarliness: Option<f64>,
    #[schemars(extend("x-og-unit" = "rad"))]
    twist: Option<f64>,
    #[schemars(range(max = 400))]
    children: Option<u32>,
    #[schemars(extend("x-og-unit" = "deg"))]
    angle: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    start: Option<f64>,
});

input!(Crown {
    shape: Option<CrownShape>,
    #[schemars(range(min = 0, max = 1))]
    density: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    competition: Option<f64>,
    /// How fully a competing deciduous crown's limbs reach its envelope.
    #[schemars(range(min = 0, max = 1))]
    fill: Option<f64>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum CrownShape {
    Ellipsoid,
    Cone,
    Column,
    Umbrella,
    Weeping,
}

input!(Veteran {
    /// How far its crown has opened into clumps, most of its limbs gone.
    #[schemars(range(min = 0, max = 1))]
    opening: Option<f64>,
    /// How far an evergreen's spire has become a crooked, rounded top.
    #[schemars(range(min = 0, max = 1))]
    rounding: Option<f64>,
    /// The share of its dead limbs still there as stubs.
    #[schemars(range(min = 0, max = 1))]
    snags: Option<f64>,
    /// The longest stub.
    #[schemars(range(min = 0.02, max = 10), extend("x-og-unit" = "m"))]
    snag_length: Option<f64>,
});

input!(Bark {
    #[schemars(inner(range(min = 0)))]
    color: Option<[f32; 3]>,
    #[schemars(range(min = 0, max = 1))]
    roughness: Option<f32>,
    pattern: Option<BarkPattern>,
    /// How many times longer up the stem than across it a plate is; plates alone.
    #[schemars(range(min = 0.5, max = 8))]
    plate_length: Option<f64>,
    /// Thin young flakes over the top of the trunk and on every limb.
    upper: Option<UpperBark>,
});

input!(UpperBark {
    #[schemars(inner(range(min = 0)))]
    color: [f32; 3],
    /// Where up the trunk it begins, a share of its height.
    #[schemars(range(min = 0, max = 1))]
    from: Option<f64>,
    /// The share over which its colour comes in.
    #[schemars(range(min = 0, max = 1))]
    fade: Option<f64>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum BarkPattern {
    Smooth,
    Furrowed,
    Plates,
    Peeling,
    Ringed,
}

input!(LeafOutline {
    /// Lobes to a side, besides the one at the tip; 0 an unlobed leaf.
    #[schemars(range(max = 12))]
    lobes: Option<u32>,
    /// How far the bays between lobes reach to the midrib.
    #[schemars(range(min = 0, max = 1))]
    lobe_depth: Option<f64>,
    /// How round a lobe's end is: 0 a point, 1 a half circle.
    #[schemars(range(min = 0, max = 1))]
    lobe_round: Option<f64>,
    /// Side veins from the midrib, and with them lobes and teeth.
    #[schemars(range(min = 15, max = 90), extend("x-og-unit" = "deg"))]
    vein_angle: Option<f64>,
    /// Teeth to a side.
    #[schemars(range(max = 60))]
    teeth: Option<u32>,
    /// How deep teeth cut, a share of the half width there.
    #[schemars(range(min = 0, max = 0.5))]
    tooth_depth: Option<f64>,
    /// Where along it the leaf is widest, from its stem.
    #[schemars(range(min = 0.1, max = 0.9))]
    widest: Option<f64>,
    /// How it closes at its tip: 0 blunt, 1 drawn out.
    #[schemars(range(min = 0, max = 1))]
    tip: Option<f64>,
    /// How it closes at its stem: 0 blunt, 1 drawn out.
    #[schemars(range(min = 0, max = 1))]
    base: Option<f64>,
});

input!(Leaves {
    shape: Option<LeafShape>,
    #[schemars(range(max = 2000))]
    count: Option<u32>,
    /// Leaf area over the crown's ground area; replaces `count`.
    #[schemars(range(min = 0, max = 20))]
    area_index: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    start: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    end: Option<f64>,
    #[schemars(extend("x-og-unit" = "deg"))]
    angle: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    facing: Option<f64>,
    #[schemars(range(max = 8))]
    rows: Option<u32>,
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    size: Option<f64>,
    /// Width as a share of leaf length.
    #[schemars(range(min = 0))]
    width: Option<f64>,
    /// A blade's outline, over the kind's.
    outline: Option<LeafOutline>,
    #[schemars(range(min = 0, max = 1))]
    size_variance: Option<f64>,
    #[schemars(inner(range(min = 0)))]
    color: Option<[f32; 3]>,
    #[schemars(inner(range(min = 0)))]
    color2: Option<[f32; 3]>,
    #[schemars(range(min = 0, max = 1))]
    color_variation: Option<f32>,
    material: Option<String>,
    #[schemars(range(min = 0, max = 1))]
    translucency: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    season: Option<f32>,
    #[schemars(inner(range(min = 0)))]
    autumn_color: Option<[f32; 3]>,
    #[schemars(inner(range(min = 0)))]
    autumn_color2: Option<[f32; 3]>,
    #[schemars(range(min = -og_render_data::foliage::LeafSeason::MAX_SHIFT, max = og_render_data::foliage::LeafSeason::MAX_SHIFT), extend("x-og-unit" = "days"))]
    season_shift: Option<f32>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum LeafShape {
    Blade,
    Needles,
    Tuft,
    Shoot,
}

input!(Flowers {
    #[schemars(range(min = 0, max = 1))]
    share: Option<f64>,
    #[schemars(range(max = 200))]
    count: Option<u32>,
    #[schemars(range(min = 1, max = 32))]
    petals: Option<u32>,
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    size: Option<f64>,
    #[schemars(range(min = 0))]
    width: Option<f64>,
    #[schemars(extend("x-og-unit" = "deg"))]
    cup: Option<f64>,
    #[schemars(inner(range(min = 0)))]
    color: Option<[f32; 3]>,
    #[schemars(inner(range(min = 0)))]
    color2: Option<[f32; 3]>,
    #[schemars(inner(range(min = 0)))]
    center_color: Option<[f32; 3]>,
});

input!(Branch {
    /// -1 is the trunk; otherwise an earlier branch index.
    #[schemars(range(min = -1, max = 19999))]
    parent: Option<i32>,
    #[schemars(extend("x-og-unit" = "m"))]
    path: Vec<[f64; 3]>,
    #[schemars(extend("x-og-unit" = "m"))]
    radii: Vec<f64>,
    #[schemars(range(min = 3, max = 32))]
    segments: Option<u32>,
});
