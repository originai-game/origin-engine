//! Models: named parts, groups and assemblies, their placement, the joints
//! between them, their materials and pose.
//!
//! Entry: [`Model`]. A program adds parts (solids from `shape-gen`),
//! places them on frames it reads off other parts ([`Model::face`],
//! [`Model::bbox`], [`Model::local`], and the distributors in [`place`]),
//! edits them (booleans, holes, pockets, fillets…), groups them and
//! declares joints, then exports or previews the posed model through
//! `shape-tools` ([`Model::build`]). Frames are read at rest: a read of
//! a part a posed joint moves is refused ([`ModelError::Posed`]);
//! [`Model::measure_posed`] and [`Model::seating`] measure the pose and
//! how each joint holds.
//!
//! - [`place`]: frames on boxes, faces and edges, and grids, rings,
//!   paths and snaps of frames.
//! - [`loft`]: `shape-gen`'s loft, refused when its surface passes
//!   through itself (a curve overshooting between sections).
//! - [`program`]: the same API as JSON operations, applied one at a time;
//!   a binding records the operations that change the model as a program
//!   that replays to the same bytes.
//!
//! Units: the model's [`Unit`] (millimetres by default) in, metres on
//! export. Angles are radians.

mod checked;
pub mod constraints;
mod error;
pub mod part_id;
pub mod place;
pub mod program;
pub mod sdf_blend;
pub mod shape_ir;
mod tree;

pub use crate::boolean::{BoolOp, BoolReport};
pub use crate::math::Frame;
pub use crate::tools::{Interfering, JointKind, Material, Mimic, Placement, Preview};
pub use checked::loft;
pub use constraints::{ConstraintError, ConstraintGraph, PartState, SpatialConstraint};
pub use error::ModelError;
pub use part_id::{
    AnchorRef, COORD_UNIT, CoordFrame, EdgeKind, FRONT_AXIS, FaceKind, PartBounds3, PartId, UP_AXIS,
};
pub use place::Path;
pub use sdf_blend::{SdfBlendOp, SdfNode, SdfPrimitive, extract_sdf_blend, smax, smin};
pub use shape_ir::{ShapeAnchor, ShapeIr, ShapePart};
pub use tree::{
    BoolRecord, Built, Combine, Id, JointDesc, Key, Model, PartMeasures, Seating, Unit,
};
