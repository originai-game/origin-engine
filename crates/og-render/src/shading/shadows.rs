//! Local light shadows (`docs/design.md` §2.6): how many point, spot and
//! rect lights cast shadows in one frame. Their views are tiles of the
//! shadow atlas (`shadow_atlas.rs`): a spot light one, a point light six
//! cube faces (those the camera can see drawn), a rect light one a side.
//!
//! When more lights in view ask for shadows than [`MAX_SHADOWED_LIGHTS`],
//! the ones with the most radiance at the camera keep them (`clusters.rs`'s
//! score, ties in scene order); their views are handed out in scene order.

/// The most point, spot and rect lights that cast shadows in one frame:
/// [`crate::RenderInfo::shadowed_lights`].
pub const MAX_SHADOWED_LIGHTS: usize = 16;
/// The shadowed lights a frame keeps by default ([`crate::RenderQuality`];
/// the high preset keeps [`MAX_SHADOWED_LIGHTS`]).
pub const DEFAULT_SHADOWED_LIGHTS: usize = 8;
