//! Plant growth and explicit branch paths. Branch topology, equal path/radius
//! counts, leaf ranges and named-material/season override conflicts are domain
//! checks; this describes every parser input without inferring any composition.
use super::*;

input!(Plant {
    kind: Option<PlantKind>,
    seed: Option<u32>,
    /// How many unlike plants of its kind this grows, so that no wood repeats one tree. Left out: 4 of a tree, 3 of a shrub, fern, reed or flower, 1 of a plant whose stem or limbs are laid out by hand (`path`, `branches`). 1: this plant alone, for one that stands by itself or is met once. The first is as written here, the rest what age, neighbours, light from one side and storms make of it (taller or shorter, bare-stemmed or limbed to the ground, lopsided, with dead and broken limbs), in the same bark and leaves. A file.scatter kind of this model (its `stands` grow a wood; `og api show file:scatter` has one to copy) takes them all and stands each where it would have grown: those with low limbs at the edge, leaning to the light and down the slope, thin bare ones where the wood is dense, young ones where a copy is small. They cook as `<id>#individual-1` and on, each with meshes of its own: count a tree's memory again for every one.
    #[schemars(range(min = 1, max = 16))]
    variants: Option<u32>,
    /// Metres to its neighbours in the stand it grew up in, whose shade cleared its lower stem; 0: it stood alone.
    #[schemars(range(min = 0, max = 200), extend("x-og-unit" = "m"))]
    stand: Option<f64>,
    /// Whether it bears deep shade. Two things follow. Among neighbours (`stand`, and where a file.scatter stands it) its low limbs live on: 5 m from them a tree 16 m tall keeps limbs on about 67% of its height, one that does not on 56%. And a conifer (`growth` evergreen, `veteran.rounding` 0) keeps its pointed top and full spire however old it grows, where another's old ones round off. Left out: true of the kinds fir and spruce, false of every other plant; write true for a conifer of your own that grows as they do, a hemlock or a yew, false for a fir or spruce that thins like a pine.
    shade_tolerant: Option<bool>,
    /// What a long life did to it.
    veteran: Option<Veteran>,
    /// What light from one side and a slope made of its shape.
    lean: Option<Lean>,
    /// What storms, shade and age took off it.
    loss: Option<Loss>,
    /// Roots that run out from its foot over the ground and into it.
    roots: Option<Roots>,
    /// How far moss has grown over its wood (0..1): over what looks up, round the foot of its stem, and higher up the side of it that faces away from the noon sun, where it hides the bark's lichen: +Z, or -Z where og.Season's latitude is south, turned with og.DayNight's azimuth, whichever way each copy is turned.
    #[schemars(range(min = 0, max = 1))]
    moss: Option<f64>,
    /// How far plants of this description differ. A file.scatter's copies differ in height, crown width, lean and colour by it, at no mesh of their own; all 0: they are alike.
    variation: Option<Variation>,
    growth: Option<Growth>,
    #[schemars(range(max = 3))]
    levels: Option<u32>,
    trunk: Option<Level>,
    branch1: Option<Level>,
    branch2: Option<Level>,
    branch3: Option<Level>,
    /// Direction xyz and bending strength. Upwards it turns a branch most at its tip, 15 degrees in all by 0.015; downwards the thinner the wood the further it hangs. Absent: the kind's own, or 0.015 up; none where a branch level stands in rows, which it would bend out of level.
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

impl Plant {
    /// How many plants it grows: `variants`, or as many as pass for a wood of
    /// its kind. A tree's outline is told at a glance and its meshes are the
    /// largest of a set; what grows at its foot is read by the mass.
    pub fn individuals(&self) -> u32 {
        use PlantKind::*;
        self.variants.unwrap_or(match self.kind {
            _ if !self.path.is_empty() || !self.branches.is_empty() => 1,
            Some(Shrub | Fern | Reed | Daisy | Tulip) => 3,
            _ => 4,
        })
    }
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum PlantKind {
    Oak,
    Birch,
    Willow,
    Cherry,
    Pine,
    Fir,
    Spruce,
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
    /// The rows they stand in round their parent: 2 a flat spray, level with the ground, so that boughs near level stand in tiers with the sky between them; 0 anywhere round it. A plant with rows takes no force unless told one. An evergreen's boughs stand in whorls and their branchlets in two rows whatever this says.
    #[schemars(range(max = 16))]
    rows: Option<u32>,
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
    /// How far an evergreen's spire has become a crooked, rounded top; a pine starts at 0.5, the others at 0.
    #[schemars(range(min = 0, max = 1))]
    rounding: Option<f64>,
    /// The share of its dead limbs still there as stubs.
    #[schemars(range(min = 0, max = 1))]
    snags: Option<f64>,
    /// The longest stub.
    #[schemars(range(min = 0.02, max = 10), extend("x-og-unit" = "m"))]
    snag_length: Option<f64>,
});

input!(Lean {
    /// The way it leans, about +Y from +Z towards +X.
    #[schemars(extend("x-og-unit" = "deg"))]
    bearing: Option<f64>,
    /// How one-sided its crown is.
    #[schemars(range(min = 0, max = 1))]
    crown: Option<f64>,
    /// How far its foot leans before the stem rights itself.
    #[schemars(range(min = 0, max = 68), extend("x-og-unit" = "deg"))]
    sweep: Option<f64>,
});

input!(Loss {
    /// The share of the limbs on its stem broken off short.
    #[schemars(range(min = 0, max = 1))]
    broken: Option<f64>,
    /// The share of those left that are dead and bare; 1: the whole tree is.
    #[schemars(range(min = 0, max = 1))]
    dead: Option<f64>,
    /// The share of its height snapped off the top.
    #[schemars(range(min = 0, max = 0.9))]
    top: Option<f64>,
});

input!(Roots {
    /// How many (default 6).
    #[schemars(range(max = 16))]
    count: Option<u32>,
    /// How far out the longest go (default 1.2).
    #[schemars(range(min = 0, max = 20), extend("x-og-unit" = "m"))]
    reach: Option<f64>,
    /// How far soil has washed off them: 0 they dive at the foot, 1 they lie bare most of their way (default 0.4).
    #[schemars(range(min = 0, max = 1))]
    bare: Option<f64>,
});

input!(Variation {
    /// How much taller or lower than written, a share either way (default 0.2).
    #[schemars(range(min = 0, max = 0.6))]
    height: Option<f64>,
    /// How much wider or narrower the crown is for its height, a share either way (default 0.18).
    #[schemars(range(min = 0, max = 0.6))]
    crown: Option<f64>,
    /// The most one leans, at a random bearing (default 4).
    #[schemars(range(min = 0, max = 30), extend("x-og-unit" = "deg"))]
    lean: Option<f64>,
    /// How bare shade and storms leave the barest of its `variants` (default 0.3).
    #[schemars(range(min = 0, max = 1))]
    density: Option<f64>,
    /// How much darker or paler, cooler or warmer each is (default 0.3). A scatter kind's own colorVariation and hueVariation replace it.
    #[schemars(range(min = 0, max = 1))]
    color: Option<f64>,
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
    /// How much of it pale crusts of lichen cover.
    #[schemars(range(min = 0, max = 1))]
    lichen: Option<f64>,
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
    Ribbed,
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
    /// How long a `shoot`'s needles are, over the kind's: a spruce's 0.017, a fir's 0.024, a Scots pine's 0.055. Longer ones lie closer along their twig. `size` and `width` alone say how leafy a shoot is.
    #[schemars(range(min = 0.004, max = 0.3), extend("x-og-unit" = "m"))]
    needle_length: Option<f64>,
    #[schemars(range(min = 0, max = 1))]
    size_variance: Option<f64>,
    /// Their colour, linear RGB, over the kind's own: a fern's is [0.03, 0.075, 0.012] to [0.055, 0.1, 0.016], a shrub's [0.034, 0.069, 0.008] to [0.064, 0.097, 0.01]. Its coarser levels and impostor take it too.
    #[schemars(inner(range(min = 0)))]
    color: Option<[f32; 3]>,
    /// The other end of the range each leaf's colour is drawn from. Left out with `color` written: `color`.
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
    /// How many of its leaves come down through the air about the eye, and lie under it and downwind of it, where a `file.scatter` stands it: 0 none, 1 (left out) a tree's own. They come down in the weeks its leaves fall, more in a wind, and lie while its leaves fall and until spring by og.Season, and without one where its `color` is an autumn one; green leaves shed none.
    #[schemars(range(min = 0, max = 2))]
    litter: Option<f32>,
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
    /// How many flowers open from one place, each on a stalk so long.
    #[schemars(range(min = 1, max = 24))]
    cluster: Option<u32>,
    #[schemars(range(min = 0, max = 1), extend("x-og-unit" = "m"))]
    stalk: Option<f64>,
    #[schemars(range(min = 1, max = 32))]
    petals: Option<u32>,
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    size: Option<f64>,
    #[schemars(range(min = 0))]
    width: Option<f64>,
    #[schemars(extend("x-og-unit" = "deg"))]
    cup: Option<f64>,
    /// How deep the tip of a petal is notched.
    #[schemars(range(min = 0, max = 1))]
    notch: Option<f64>,
    /// The days it stands in flower under og.Season, shedding its petals over
    /// the last of them, and with no season always; 0: its flowers come and go
    /// with its leaves.
    #[schemars(range(min = 0, max = 120))]
    bloom: Option<f64>,
    /// How many days before the leaves bud the first flowers open.
    #[schemars(range(min = -120, max = 120))]
    early: Option<f64>,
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
