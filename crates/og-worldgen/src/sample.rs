//! Sources sampled in the world frame: a sample's value depends on its
//! lattice index alone, never on the region it is computed in, so adjacent
//! tiles and a tile's halo agree with their neighbours by construction.

use crate::region::{Field, Lattice, Region};
use og_core::noise::Fbm;

/// Fractal noise in metres: `offset + amplitude · fbm(position)`, where
/// `fbm.frequency` is in cycles per metre. Nothing is normalised to the
/// region's own range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    pub fbm: Fbm,
    pub amplitude: f32,
    pub offset: f32,
}

/// `noise` over every sample of `region`, its halo included.
pub fn noise(lattice: &Lattice, region: Region, noise: &Noise) -> Field<f32> {
    Field::from_fn(region, |c, r| {
        let [x, z] = lattice.position(region.index(c, r));
        noise.offset + noise.amplitude * noise.fbm.at_world(x, z)
    })
}
