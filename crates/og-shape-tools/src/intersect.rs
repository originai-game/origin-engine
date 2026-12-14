//! Exact intersection tests between triangles, in 3D (self-intersections
//! of a surface) and in 2D (overlapping UV triangles). Every side is
//! decided by Shewchuk's predicates; no tolerance is used.
//!
//! The 3D tests are `og_shape::boolean::selfcheck`'s, shared with the booleans'
//! operand check and self-union; the 2D test is `og_shape::scene::uv`'s:
//! one implementation.

pub use og_shape::boolean::selfcheck::{box_pairs, degenerate, tris_meet};
pub use og_shape::scene::uv::tris_overlap_2d;

/// Pairs of triangles `(i, j)`, `i < j`, that share no vertex index and
/// still meet: a surface passing through (or touching) itself. Degenerate
/// triangles are left out (they are counted on their own).
pub fn self_intersections(
    positions: &[og_shape::math::DVec3],
    triangles: &[[u32; 3]],
) -> Vec<(u32, u32)> {
    og_shape::boolean::selfcheck::touching_pairs(positions, triangles)
}
