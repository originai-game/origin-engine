//! Mesh booleans and split.
//!
//! [`csg`] is exact-predicate CSG with winding numbers per region;
//! [`fracture`] cuts a mesh into cells with it. [`selfcheck`] finds triangles of
//! one surface that cross, for the operand check and the self-union.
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
pub mod selfcheck;
mod sliver;
mod uncross;
mod winding;

pub use csg::{
    CsgOp, CsgOutput, OperandError, SelfUnion, csg, csg_points, csg_points_repaired,
    csg_points_traced, csg_traced, self_union_points, uncross_output,
};
#[cfg(feature = "authoring")]
pub use named::{
    BoolError, BoolOp, BoolReport, Boolean, boolean, boolean_report, check_operands, components,
    crossing_pairs, fuse, self_union,
};
#[cfg(feature = "authoring")]
pub use sliver::drop_slivers;
pub use uncross::Uncrossed;
