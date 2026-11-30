//! The facade split and the roofs of the building generator
//! (`super::building`): splits in the manner of CGA shape (Müller, Wonka,
//! Haegler, Ulmer and Van Gool, *Procedural Modeling of Buildings*,
//! SIGGRAPH 2006) and roofs over the straight skeleton, written here from
//! the papers; no code is taken from an implementation.
//!
//! - [`face`]: a planar polygon in a frame of its own, with the mapping
//!   that gives its texture coordinates (metres, `v` written negated as
//!   og-render's uvs run down the image), and the polygon operations.
//! - [`split`]: how a wall's length is shared among its parts.
//! - [`roof`]: every roof kind on a face.
//!
//! f64 throughout, basic arithmetic, `tan` through
//! `og_core::math::double`, so every host makes the same bytes.

pub(crate) mod face;
pub(crate) mod roof;
pub(crate) mod split;

/// How a split part takes its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Exactly its size (`part`).
    Abs,
    /// Its size, stretched with the others to fill what the absolute parts
    /// leave (`fill`, CGA's `~`).
    Fill,
    /// As many copies of its size as fit, stretched to fill (`repeat`,
    /// CGA's `*`): at least one.
    Repeat,
}

/// Which roof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoofKind {
    /// The face itself.
    Flat,
    /// Slopes from the long sides and a gable on each end: an edge whose
    /// two corners turn convex and that is shorter than both neighbours
    /// (an oblong's short sides, each wing's end of an L, T or U); a face
    /// with none takes slopes all round.
    Gable,
    /// A slope rising from every edge (the face's straight skeleton).
    Hip,
    /// A gable roof whose slopes break at `rise` to the `upper` pitch.
    Gambrel,
    /// A hip roof whose slopes break at `rise` to the `upper` pitch (0: a
    /// flat top).
    Mansard,
    /// One slope rising from the face's first edge, a wall under it on
    /// the others.
    Shed,
}
