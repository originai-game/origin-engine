//! og-worldgen's contract: a sample's value depends on its lattice index
//! alone, so adjacent tiles share their edge exactly and a halo computes
//! the neighbour's samples (the review's reproduction 1, raw noise in the
//! world frame).

use og_core::noise::{Fbm, NoiseKind};
use og_worldgen::sample::{self, Noise};
use og_worldgen::{Lattice, Region};

/// Perlin fbm at a 1.8 km wavelength in metres, on a lattice whose
/// spacing is not a power of two, far from the origin.
fn setup() -> (Lattice, Noise, Region) {
    let lattice = Lattice {
        spacing: [0.7, 1.3],
    };
    let noise = Noise {
        fbm: Fbm {
            seed: 11,
            kind: NoiseKind::Perlin,
            octaves: 6,
            frequency: 1.0 / 1800.0,
            lacunarity: 2.0,
            gain: 0.5,
        },
        amplitude: 450.0,
        offset: 120.0,
    };
    let tile = Region {
        start: [3_000_000, -1_750_000],
        size: [257, 257],
        halo: 0,
    };
    (lattice, noise, tile)
}

#[test]
fn adjacent_tiles_share_their_edges_and_a_halo_reaches_the_neighbour() {
    let (lattice, noise, a) = setup();
    let fa = sample::noise(&lattice, a, &noise);
    let east = sample::noise(&lattice, a.neighbour([1, 0]), &noise);
    let south = sample::noise(&lattice, a.neighbour([0, 1]), &noise);
    let last = 256;
    let mut moved = 0.0f32;
    for k in 0..257 {
        assert_eq!(
            fa.at(last, k).to_bits(),
            east.at(0, k).to_bits(),
            "east edge, row {k}"
        );
        assert_eq!(
            fa.at(k, last).to_bits(),
            south.at(k, 0).to_bits(),
            "south edge, column {k}"
        );
        moved = moved.max((fa.at(last, k) - fa.at(last - 1, k)).abs());
    }
    // The edge is real terrain, not a constant: neighbouring samples differ.
    assert!(moved > 0.0);

    // A halo of 8 computes the same interior and the neighbour's first
    // columns past the shared edge.
    let haloed = sample::noise(&lattice, a.with_halo(8), &noise);
    assert_eq!(haloed.interior(), fa);
    for k in 0..257 {
        for d in 0..=8 {
            assert_eq!(
                haloed.at(8 + last + d, 8 + k).to_bits(),
                east.at(d, k).to_bits()
            );
        }
    }
}
