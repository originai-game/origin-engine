//! World generation: fields over regions of the world's sample lattice,
//! sources sampled in the world frame, and the terrain generator's stages.
//!
//! Everything here is a pure function of its inputs and the seed, with no
//! threads, no platform `libm` and no hash-map order, so the same inputs give
//! the same samples bit for bit on native and wasm.

pub mod graph;
pub mod region;
pub mod sample;
pub mod terrain;

pub use region::{Field, Lattice, Region};
