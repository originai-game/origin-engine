//! World generation: fields over regions of the world's sample lattice,
//! sources sampled in the world frame, analysis (slope, curvature, wetness,
//! exposure), classification (biomes,
//! materials, blend maps), the stage graph, the terrain generator's stages,
//! edit layers laid over generated results and the 2D generators over
//! integer grids.
//!
//! Everything here is a pure function of its inputs and the seed, with no
//! platform `libm`, no hash-map order and threads (og-lanes) only where
//! their order cannot show, so the same inputs give the same samples bit for
//! bit on native and wasm.
//!
//! The entry point is [`graph`]: a [`graph::Stage`] states what it reads,
//! writes and reaches, and [`graph::Graph::eval`] runs only the stages whose
//! key is missing from the store. `file.terrain` cooks to a
//! [`terrain::Recipe`]; noise is `og_core::noise`.

pub mod analyse;
pub mod caves;
pub mod classify;
pub mod cliffs;
pub mod climb;
pub mod corridor;
pub mod dress;
pub mod edit;
pub mod graph;
pub mod grid;
pub mod ground;
mod hydrology;
pub mod landmark;
pub mod litter;
pub mod pavement;
pub mod place;
pub mod region;
pub mod road;
pub mod sample;
pub mod settle;
pub mod simulate;
mod solid;
pub mod spline;
pub mod steep;
pub mod strata;
pub mod succession;
pub mod surface;
pub mod terrain;
pub mod tracks;
pub mod vary;
pub mod volume;
pub mod weathering;

pub use region::{Field, Lattice, Region};
