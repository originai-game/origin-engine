//! Origin Engine environment fields: what the world is at a point, as data
//! and pure functions. The renderer draws a field and the simulation reads
//! it through the same function, so the two cannot disagree; nothing here
//! holds a world, runs a system or touches the GPU.
//!
//! | module | what it owns |
//! |---|---|
//! | [`ocean`] | [`ocean::Ocean`], a wind's sea of Gerstner waves, its displacement and its height at a point |
//! | [`shore`] | [`shore::Shore`], a sea's seabed: its depth and distance to the waterline, and the trains rolling in |
//! | [`river`] | a river's course and its surface along it |
//! | [`air`] | [`air::Air`], the world's wind and the local pushes on it, as one function of a point |
//! | [`volume`] | [`volume::Volume`], the one shape of a region: a box or a sphere on its entity, with a fade |
//! | [`draft`] | [`draft::Draft`], the water a body pushes aside under its footprint |
//! | [`force`] | [`force::Forces`], the world's force fields: an acceleration inside a region, as one function of a point |
//! | [`marks`] | [`marks::Marks`], what wheels, feet and dragged bodies left in soft ground |
//! | [`weather`] | the kinds of weather as physical facts (cover, visibility, precipitation, wind, lightning), the weather drawn following the game's, and what it leaves on the ground: wetness, puddles, snow and dust |
//! | [`day`] | the time of day at a tick |
//! | [`season`] | the time of year at a tick, and what a date, a latitude and a climate make of it: the sun's place, the day's length, the temperature, the leaves' year |
//! | [`sight`] | [`sight::SightMap`], fog of war: the cells of the ground each team sees and has seen |
//!
//! Invariants are og-core's: no global mutable state, no wall clock, and
//! the transcendentals are [`og_core::math`]'s, so every host computes the
//! same field.

pub mod air;
pub mod day;
pub mod draft;
pub mod force;
pub mod marks;
pub mod ocean;
pub mod river;
pub mod season;
pub mod shore;
pub mod sight;
pub mod stir;
pub mod volume;
pub mod water;
pub mod water_mesh;
pub mod weather;

pub use water::{Breaking, WaterShape};
pub use water_mesh::WaterMesh;
