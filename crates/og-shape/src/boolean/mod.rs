//! Mesh booleans and split.
//!
//! [`csg`] is exact-predicate CSG with winding numbers per region;
//! [`fracture`] cuts a mesh into cells with it. Offline authoring also
//! checks and repairs self-intersections and builds self-unions.
//! `drop_slivers` removes zero-area triangles on one line, exactly, as
//! booleans and moves can round them.
//! `exact` holds the expansion arithmetic that orders points on an edge
//! in the CSG's second pass (item 5).
//! `winding` sums winding numbers over a tree of triangle clusters, with
//! the direct sum's decisions.
#![allow(missing_docs)]

pub mod csg;
mod exact;
pub mod fracture;
#[cfg(feature = "authoring")]
pub mod named;
#[cfg(feature = "authoring")]
pub mod selfcheck;
mod sliver;
#[cfg(feature = "authoring")]
mod uncross;
mod winding;

pub use csg::{CsgOp, CsgOutput, OperandError, csg, csg_points, csg_points_traced, csg_traced};
#[cfg(feature = "authoring")]
pub use csg::{SelfUnion, csg_points_repaired, self_union_points, uncross_output};
#[cfg(feature = "authoring")]
pub use named::{
    BoolError, BoolOp, BoolReport, Boolean, boolean, boolean_report, check_operands, components,
    crossing_pairs, fuse, self_union,
};
#[cfg(feature = "authoring")]
pub use sliver::drop_slivers;
#[cfg(feature = "authoring")]
pub use uncross::Uncrossed;
pub use winding::count_inside;
