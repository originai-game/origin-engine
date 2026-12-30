//! Structured inputs of model_text's geometry mechanisms: each the IDL's
//! desc of the same render call ([`Desc`]), with the fields that hold a
//! run-time handle there (a path, an og.Shape, a geometry) given as data.
use super::super::ContentRef;
use super::super::desc::{Cooked, Desc};
use og_api::wire;
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::sync::OnceLock;

/// Exactly one geometry, named as the corresponding render mechanism.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "kind",
    content = "desc",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum Geometry {
    ModelGeometry(ModelGeometry),
    /// A shape written as a WGSL function, and its surface as another: what wears off at edges, gathers in grooves and round fittings, or is scratched.
    #[schemars(extend("x-og-aliases" = "signed distance function, sdf, smooth union, sculpt, carved, statue, stone figure, idol, basin, bowl, vessel, patina, verdigris, polished by hands, worn edges, edge wear, chipped paint, flaking paint, rust, grime, dirt, dirt round bolts, oil stains, scratches, scuffs, worn metal, weathered prop, aged"))]
    SdfGeometry(SdfGeometry),
    BufferGeometry(Desc<wire::BufferGeometryDesc>),
    BoxGeometry(Desc<wire::BoxGeometryDesc>),
    PlaneGeometry(Desc<wire::PlaneGeometryDesc>),
    SphereGeometry(Desc<wire::SphereGeometryDesc>),
    CylinderGeometry(Desc<wire::CylinderGeometryDesc>),
    ConeGeometry(Desc<wire::ConeGeometryDesc>),
    CapsuleGeometry(Desc<wire::CapsuleGeometryDesc>),
    TorusGeometry(Desc<wire::TorusGeometryDesc>),
    RingGeometry(Desc<wire::RingGeometryDesc>),
    CircleGeometry(Desc<wire::CircleGeometryDesc>),
    TubeGeometry(Desc<wire::TubeGeometryDesc, TubeGeometry>),
    ShapeGeometry(Desc<wire::ShapeGeometryDesc, ShapeGeometry>),
    ExtrudeGeometry(Desc<wire::ExtrudeGeometryDesc, ExtrudeGeometry>),
    LatheGeometry(Desc<wire::LatheGeometryDesc>),
    PolyhedronGeometry(Desc<wire::PolyhedronGeometryDesc>),
    RockGeometry(Desc<wire::RockGeometryDesc>),
    IcosahedronGeometry(Desc<wire::SolidGeometryDesc>),
    DodecahedronGeometry(Desc<wire::SolidGeometryDesc>),
    OctahedronGeometry(Desc<wire::SolidGeometryDesc>),
    TetrahedronGeometry(Desc<wire::SolidGeometryDesc>),
    SweepGeometry(Desc<wire::SweepGeometryDesc, SweepGeometry>),
    CsgGeometry(Desc<wire::CsgGeometryDesc, CsgGeometry>),
    MergeGeometries(Desc<wire::MergeGeometriesDesc, MergeGeometries>),
}

impl Geometry {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<Geometry>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("geometry input schema"))
    }
}

macro_rules! cooked {
    ($(#[$doc:meta])* $name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Deserialize, JsonSchema)]
        #[schemars(crate = "og_core::reflect::source::schemars")]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name {
            $($(#[$attr])* pub $field: $ty,)*
        }
        impl Cooked for $name {}
    };
}

/// A model cooked before this geometry, which no render call takes.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelGeometry {
    /// A model cooked before this geometry; dependency cycles are domain errors.
    #[schemars(extend("x-og-ref-kinds" = ["model"]))]
    pub source: ContentRef,
    /// Select a mesh node, or merge the visible default scene at rest.
    pub node: Option<String>,
    /// Scale the imported UVs. Unset means [1, 1].
    pub uv_repeat: Option<[f32; 2]>,
}

/// A shape written as a function: WGSL that answers how far any place is from the surface, negative
/// inside. What boxes and booleans cannot make: limbs that run into each other, worn edges, strata,
/// carving, a thing bent or repeated. The cook finds the surface, keeps the edges the function makes
/// sharp and leaves out every triangle `error` does not need; `options.lods` makes the coarser levels.
///
/// ```wgsl
/// fn shape(p: vec3f) -> f32 {                       // metres; Y up
///   let body = sd_ellipsoid(p - vec3f(0, 0.2, 0), vec3f(0.15, 0.2, 0.15));
///   let grip = sd_torus((p - vec3f(0.16, 0.25, 0)).xzy, 0.07, 0.014);
///   return join(body, grip, 0.03) + 0.002 * fbm3(p, 12.0, 4, 1u);
/// }
/// fn paint(p: vec3f, n: vec3f) -> Paint {           // optional; n is the surface's normal
///   let worn = edge_at(p, n, 0.01);                 // 1 along an edge, 0 from 0.01 m off it
///   return Paint(mix(vec3f(0.3, 0.12, 0.06), vec3f(0.6, 0.4, 0.3), worn), 0.8, 0.0);  // linear colour, roughness, metalness
/// }
/// ```
///
/// `edge_at(p, n, width)` is 0 on a face, of a thin sheet too, and 1 along a sharp edge, less the rounder it is:
/// 0.9 where its radius is 0.7 of `width`. `hollow_at(p, n, width)` is 1 in a right-angled groove or beside what
/// stands 0.4 of `width` or more over the surface, less beside what is lower, and 0 from `width` metres off. Each asks `shape` six times. A slit narrower than
/// `width` is no groove to the face it is cut in: paint by its own distance.
///
/// Paint by what else is near by asking its own function: `smoothstep(0.03, 0.0, hoops(p))` is the dirt
/// round a barrel's hoops. A scanned or tiled material keeps its size in metres, and each plank its own
/// piece of it, with `fn texture_at(p: vec3f) -> vec3f`: where to read it, moved and turned for each piece.
///
/// Over a scanned material, with `texels`, `paint` takes what the scan shows at its real size and gives it
/// back changed: salt, rust, soot, paint that has come off. Vary by its colour, so the edge follows its grain.
///
/// ```wgsl
/// // Layer { color, roughness, metalness, normal, occlusion }; normal is the scan's bumps, n the bare shape's
/// fn paint(p: vec3f, n: vec3f, under: Layer) -> Layer {
///   let salt = Layer(vec3f(0.65, 0.57, 0.47), 0.95, 0.0, mix(under.normal, n, 0.5), 1.0);
///   let grain = 0.5 + fbm3(p, 200.0, 4, 1u) - under.color.r;
///   return mix_layer(under, salt, smoothstep(grain, grain + 0.2, fbm3(p, 6.0, 4, 2u)));
/// }
/// ```
///
/// Two materials, rust that has spread over iron, plaster off its bricks: name the second in `beneath`, and
/// `fn paint(p: vec3f, n: vec3f, under: Layer, beneath: Layer) -> Layer` says where each one shows.
///
/// Wear that is even all over reads as a pattern. Work out one zone first, how near an edge, a fitting or the
/// ground a place is, and multiply chips, scratches and stains by it; multiply the `width` of `edge_at` by a slow
/// noise, so that an edge wears wide here and thin there. `og api show example:models/fire-bucket` does both, lays
/// grime round fittings and dirt where a hand goes, and gives an inside fewer texels.
///
/// What each takes: `p` and `n` are vec3f, `seed` a u32 (`7u`), and what has no type here an f32. All give
/// an f32 but the places, which give the p to ask at.
///
/// Solids, centred on the origin (ask at `p - place`), `round` lying within `half`: `sd_sphere(p, radius)`,
/// `sd_box(p, half: vec3f, round)`, `sd_ellipsoid(p, radii: vec3f)`, `sd_cylinder(p, radius, half, round)`,
/// `sd_cone(p, low, high, half)`, `sd_capsule(p, a: vec3f, b: vec3f, ra, rb)`, `sd_torus(p, ring, tube)`,
/// `sd_bezier(p, a: vec3f, b: vec3f, c: vec3f, radius)`, `sd_plane(p, n, d)`. Outlines, all their places
/// and sizes vec2f: `sd_box2(p, half, round: f32)`, `sd_ellipse2(p, radii)`, `sd_segment2(p, a, b)`,
/// `sd_bezier2(p, a, b, c)` (the curve b draws towards it). `sd_extrude(outline, y, half, round)` makes one
/// solid; at `length(p.xz), p.y` one is turned on a lathe. Together: `join(a, b, k)`, `cut(a, b, k)` takes b
/// away, `both(a, b, k)`, each rounded over k metres, `chamfer_both(a, b, k)`. Places: `turn_x(p, angle)`,
/// `turn_y`, `turn_z`, `twist(p, rate)` about Y, `bend(p, rate)`, `repeat_round(p, count)`: copies round Y, p in
/// the one towards +X; `repeat(x, step, count)` moves one axis alone. Wear: `fbm3(p, scale, octaves: i32, seed)`,
/// `facets(d, p, count: i32, reach, spread, seed)` breaks `count` flat faces off the solid of distance d, each
/// `reach` to `reach + spread` metres from the origin, `value_noise3(p, seed)`, `grad_noise3(p, seed)`,
/// `lattice3(cell: vec3i, seed)` a random number, 0 to 1, for a whole-number cell.
/// `scratches(p, n, long, wide, amount, seed)`, `n` the surface's normal: how deep a scratch is here, 0 to 1, and more of them the higher
/// `amount` is. Raise that by edges, latches and handles; let light ones scuff the paint and deep ones reach the metal.
/// One narrower than two or three of the map's texels breaks into dots.
/// Loops, ifs, arrays, structs and functions of your own all work; textures and `dpdx` do not. `og check` compiles it.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SdfGeometry {
    /// The WGSL; `input.text` reads it from a file.
    pub code: String,
    /// The box the shape is in; what reaches past it is cut off flat.
    #[schemars(extend("x-og-unit" = "m"))]
    pub min: [f64; 3],
    #[schemars(extend("x-og-unit" = "m"))]
    pub max: [f64; 3],
    /// The smallest thing the mesh can hold. Default a 160th of the box's longest side; at most 512 to a side.
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
    pub cell: Option<f64>,
    /// How far the mesh may lie from the shape to save triangles. Default a quarter of `cell`.
    #[schemars(range(min = 0), extend("x-og-unit" = "m"))]
    pub error: Option<f64>,
    /// The side of the colour, normal and finish maps made from the functions, finer than any triangle: 256 to 4096.
    /// For one thing seen close: it takes maps of its own, 16 MB of video memory at 2048 and four times that at 4096.
    /// The cook's time grows with them as fast: 1024 while the shape still changes, more once it is right.
    /// Its material's maps, a `surface` or images each `tile` metres, lie in them at their real size, and `paint` works
    /// on them. `fn texels_at(p: vec3f) -> f32` in the code shares them out: 1 what is looked at, 0.5, 0.25 or 0.125 as
    /// fine for an inside or an underside, and the rest is sharper for it. Leave it out for what stands about in numbers or variants, which then share one tiled material: `paint`
    /// colours the vertices, as densely as its colours change, and tints it.
    #[schemars(range(min = 0, max = 4096), extend("x-og-unit" = "px"))]
    pub texels: Option<u32>,
    /// A second material, one of the model's items before this part, that `paint` takes as its fourth argument: its
    /// colour, roughness, metalness and maps. Only the cook reads it; the part still draws with one set of maps.
    pub beneath: Option<String>,
    /// Repeats a metre of a tiled image material. Unset means [1, 1].
    pub uv_repeat: Option<[f32; 2]>,
}

cooked!(TubeGeometry {
    /// The curve the tube follows instead of `points` (og.path.create's
    /// desc; its `closed` is the tube's then).
    path: Option<Desc<wire::CurveDesc>>,
});
cooked!(ShapeGeometry {
    /// Unset uses the generator's default triangle.
    shapes: Option<Vec<Shape>>,
});
cooked!(ExtrudeGeometry {
    /// Unset uses the generator's default square.
    shapes: Option<Vec<Shape>>,
    /// The curve to extrude along instead of +Z (og.path.create's desc).
    extrude_path: Option<Desc<wire::CurveDesc>>,
});
cooked!(SweepGeometry {
    /// Cross-section without holes. Curve flattening uses curveSegments.
    section: Vec<Path2Command>,
    /// The curve swept along (og.path.create's desc).
    path: Desc<wire::CurveDesc>,
});
cooked!(CsgGeometry {
    a: PlacedGeometry,
    b: PlacedGeometry,
});
cooked!(MergeGeometries {
    #[schemars(length(min = 1))]
    parts: Vec<PlacedGeometry>,
});

/// One CSG operand or merged part. The transform is the actual reflected
/// engine component, as a model part's placement; the geometry is given
/// as data, not og.render's geometry handle (og.render's GeometryPart).
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct PlacedGeometry {
    pub geometry: Box<Geometry>,
    pub transform: Option<super::super::reflected::Reflected<Transform>>,
    pub mirror: Option<Desc<wire::MirrorAxis>>,
}

pub struct Transform;
impl super::super::reflected::RecordMarker for Transform {
    const NAME: &'static str = "Transform";
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub commands: Vec<Path2Command>,
    /// Hole contours cannot contain more holes.
    #[serde(default)]
    pub holes: Vec<Vec<Path2Command>>,
}

/// Ordered Path2 operations.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "op",
    content = "args",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum Path2Command {
    MoveTo([f64; 2]),
    LineTo([f64; 2]),
    QuadraticCurveTo([f64; 4]),
    BezierCurveTo([f64; 6]),
    SplineThru(#[schemars(length(min = 1))] Vec<[f64; 2]>),
    Points(#[schemars(length(min = 1))] Vec<[f64; 2]>),
    Arc(Arc),
    #[serde(rename = "absarc")]
    AbsArc(Arc),
    Ellipse(Ellipse),
    #[serde(rename = "absellipse")]
    AbsEllipse(Ellipse),
    ClosePath,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Arc {
    #[schemars(extend("x-og-unit" = "m"))]
    pub center: [f64; 2],
    #[schemars(extend("x-og-unit" = "m"))]
    pub radius: f64,
    #[schemars(extend("x-og-unit" = "rad"))]
    pub start: f64,
    #[schemars(extend("x-og-unit" = "rad"))]
    pub end: f64,
    #[serde(default)]
    pub clockwise: bool,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Ellipse {
    #[schemars(extend("x-og-unit" = "m"))]
    pub center: [f64; 2],
    #[schemars(extend("x-og-unit" = "m"))]
    pub radii: [f64; 2],
    #[schemars(extend("x-og-unit" = "rad"))]
    pub start: f64,
    #[schemars(extend("x-og-unit" = "rad"))]
    pub end: f64,
    #[serde(default)]
    pub clockwise: bool,
    #[serde(default)]
    #[schemars(extend("x-og-unit" = "rad"))]
    pub rotation: f64,
}
