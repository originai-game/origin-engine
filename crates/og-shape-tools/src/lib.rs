//! Offline modeling tools on finished `og-shape` solids: repair, decimation,
//! UV unwrapping, atlas packing, high-to-low baking, procedural surface
//! painting, convex-hull collision decomposition, placement, measurement,
//! CPU turntable previews and UV layout views.
//!
//! Linked by the tools layer (`og-interop`, `og-cook`, `og-cli`) alone —
//! never by `og-runtime`, domains, or hosts (`crates/og-core/tests/layers.rs`,
//! `TOOLS_ONLY`).

pub mod atlas;
pub mod bake;
pub mod collide;
pub mod decimate;
pub mod export;
pub mod image;
pub mod import;
pub mod interference;
pub mod intersect;
pub mod json;
pub mod measure;
pub mod mikk;
pub mod paint;
pub mod place;
pub mod polygon;
pub mod preview;
pub mod repair;
pub mod sampler;
pub mod surface;
pub mod thicken;
pub mod unwrap;
pub mod uvview;

pub use atlas::{
    Atlas, AtlasError, AtlasMeasures, AtlasReport, ChartPlace, Packing, atlas_measures, pack,
    repack, unwrap_atlas,
};
pub use bake::{Bake, BakeError, BakeReport, BakeSource, Baked, BakedMap, NormalMeasures, bake};
pub use collide::{Collide, CollideError, ColliderReport, HullReport, colliders};
pub use decimate::{
    Blocked, Decimate, DecimateError, DecimateReport, Rigid, collapse_short_edges, decimate, lods,
    merge_charts,
};
pub use export::{
    Clip, ClipKey, ColorSpace, ExportError, Joint, JointKind, MAP_KINDS, Material, Mimic, Part,
    Placement, Scene, posed,
};
pub use image::{Codec, ImageInfo, Texture};
pub use import::{
    Affine, Import, ImportError, Imported, ImportedPart, ImportedSkeleton, Resolve, SkinScale,
    UNEVEN, no_files,
};
pub use interference::{Interfering, interference};
pub use measure::{Measure, MeshMeasures, Piece, TextureMeasures, UvMeasures, measure};
pub use paint::{Layer, Paint, PaintError, PaintReport, Painted, Pattern, Surface, paint_scene};
pub use place::{
    Axis, AxisMeasures, Pivot, Place, PlaceError, PlaceReport, Size, axis_measures, place,
};
pub use preview::{
    Aim, Environment, Image, Preview, ViewCamera, Views, preview, preview_in, sheet, views,
    views_in,
};
pub use repair::{
    Floaters, Holes, LARGE_HOLE_EDGES, NonManifold, Repair, RepairError, RepairReport, Weld,
    apply_transform, close_holes, join, join_clips, join_owned, orient, remove_degenerate,
    remove_floaters, repair, repair_owned, split_non_manifold, weld,
};
pub use thicken::{Thickened, thicken};
pub use unwrap::{Unwrap, UnwrapError, Uvs, unwrap};
pub use uvview::{UvImage, UvView, uv_view};
