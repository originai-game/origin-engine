//! The placement kernel: where cover grows (grass blades, flowers,
//! stones, shrubs, trees) and where world generation stands its copies, by
//! one set of rules, the same bits on every host and on the GPU.
//!
//! - [`rules`]: a rule's chance at a point ([`rules::chance`]): the
//!   terrain layer it grows on by its lead over the others ([`rules::presence`]),
//!   its edge (a noise moves the edge as wide as it is), its clusters,
//!   density and masks; holes, clearings and water clear it.
//! - [`grid`]: Matérn's type II thinning on a grid fixed to the world,
//!   rules placed by priority, each clear of the earlier ones' footprints.
//! - [`copy`]: a kept copy's height, turn, lean and scale.
//! - [`gpu`]: the job and passes that place the same copies on the GPU,
//!   and the WGSL (`wgsl/*.wgsl`).
//!
//! Integers throughout (fixed point, 32-bit hashes, exact wide products,
//! no transcendental functions): positions in 1/256 m, heights in
//! 1/1024 m, shares in Q16. What decides a copy (whether it grows, where,
//! its rule, its draws) is the same bits on the CPU and the GPU; only its
//! rotation and scales, float arithmetic from those draws, may differ in
//! the last bits.

pub mod copy;
pub mod fixed;
pub mod gpu;
pub mod grid;
pub mod noise;
pub mod raster;
pub mod rules;
