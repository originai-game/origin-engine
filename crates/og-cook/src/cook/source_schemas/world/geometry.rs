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
