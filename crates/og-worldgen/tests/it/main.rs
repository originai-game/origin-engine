//! og-worldgen's contract: a sample's value depends on its lattice index
//! alone, so adjacent tiles share their edge exactly and a halo computes
//! the neighbour's samples (the review's reproduction 1, raw noise in the
//! world frame and after erosion), and erosion keeps its books
//! (reproduction 8).

mod grid;

mod place;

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

mod graph {
    //! The stage graph's contract: editing a late stage re-runs only that
    //! stage, and a local stage's reach is covered by halo, so a tile
    //! computes the samples a larger region computes.
    use super::setup;
    use og_core::hash::StableHasher;
    use og_worldgen::graph::{Context, Graph, Layer, MemoryStore, Reach, Stage};
    use og_worldgen::sample::{self, Noise};
    use og_worldgen::{Field, Region};

    struct Source(Noise);
    impl Stage for Source {
        fn kind(&self) -> &'static str {
            "noise"
        }
        fn reads(&self) -> &'static [&'static str] {
            &[]
        }
        fn writes(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn params(&self, h: &mut StableHasher) {
            h.write_u32(self.0.fbm.seed);
            h.write_u32(self.0.amplitude.to_bits());
        }
        fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
            Ok(vec![Layer::F32(sample::noise(
                cx.lattice, cx.region, &self.0,
            ))])
        }
    }

    /// A 3 × 3 box blur: reach 1.
    struct Blur;
    impl Stage for Blur {
        fn kind(&self) -> &'static str {
            "blur"
        }
        fn reads(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn writes(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn reach(&self) -> Reach {
            Reach::Local(1)
        }
        fn params(&self, _: &mut StableHasher) {}
        fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
            let f = i[0].f32()?;
            Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
                let mut s = 0.0;
                for dr in 0..3 {
                    for dc in 0..3 {
                        s += f.at(c + dc, r + dr);
                    }
                }
                s / 9.0
            }))])
        }
    }

    struct Offset(f32);
    impl Stage for Offset {
        fn kind(&self) -> &'static str {
            "offset"
        }
        fn reads(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn writes(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn params(&self, h: &mut StableHasher) {
            h.write_u32(self.0.to_bits());
        }
        fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
            let f = i[0].f32()?;
            Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
                f.at(c, r) + self.0
            }))])
        }
    }

    fn recipe(offset: f32) -> (Graph, og_worldgen::graph::Port) {
        let (_, noise, _) = setup();
        let mut g = Graph::new();
        let a = g.add(Source(noise), &[]).unwrap();
        let b = g.add(Blur, &[g.port(a, "height").unwrap()]).unwrap();
        let c = g
            .add(Offset(offset), &[g.port(b, "height").unwrap()])
            .unwrap();
        let out = g.port(c, "height").unwrap();
        (g, out)
    }

    #[test]
    fn a_late_edit_reruns_only_that_stage() {
        let (lattice, _, tile) = setup();
        let mut store = MemoryStore::default();
        let (g, out) = recipe(2.0);
        let first = g.eval(&lattice, tile, 7, &[out], &mut store).unwrap();
        assert_eq!(first.ran, [0, 1, 2]);
        assert!(
            g.eval(&lattice, tile, 7, &[out], &mut store)
                .unwrap()
                .ran
                .is_empty()
        );
        let (g, out) = recipe(5.0);
        let edited = g.eval(&lattice, tile, 7, &[out], &mut store).unwrap();
        assert_eq!(edited.ran, [2]);
        let (a, b) = (
            first.layers[0].f32().unwrap(),
            edited.layers[0].f32().unwrap(),
        );
        assert_eq!(a.at(10, 10) + 3.0, b.at(10, 10));
    }

    #[test]
    fn halo_covers_a_local_stage_reach() {
        let (lattice, _, tile) = setup();
        let (g, out) = recipe(0.0);
        let east = tile.neighbour([1, 0]);
        let big = Region {
            start: tile.start,
            size: [513, 257],
            halo: 0,
        };
        let mut store = MemoryStore::default();
        let a = g
            .eval(&lattice, tile, 7, &[out], &mut store)
            .unwrap()
            .layers
            .remove(0);
        let b = g
            .eval(&lattice, east, 7, &[out], &mut store)
            .unwrap()
            .layers
            .remove(0);
        let whole = g
            .eval(&lattice, big, 7, &[out], &mut store)
            .unwrap()
            .layers
            .remove(0);
        let (a, b, whole) = (a.f32().unwrap(), b.f32().unwrap(), whole.f32().unwrap());
        for r in 0..257 {
            for c in 0..257 {
                assert_eq!(a.at(c, r).to_bits(), whole.at(c, r).to_bits());
                assert_eq!(b.at(c, r).to_bits(), whole.at(256 + c, r).to_bits());
            }
        }
    }

    /// Reproduction 1 after erosion: noise, fluvial and thermal erosion
    /// through the graph on two adjacent tiles share their edges bit for
    /// bit (the stages' reach is the halo they need), and the erosion's
    /// blocks give the same bits with lanes on and off.
    #[test]
    fn eroded_tiles_share_their_edges_with_lanes_on_and_off() {
        use og_worldgen::simulate::{Fluvial, Thermal};
        let (lattice, noise, _) = setup();
        let mut g = Graph::new();
        let a = g.add(Source(noise), &[]).unwrap();
        let fluvial = Fluvial {
            steps: 20,
            erosion: 2e-2,
            tile: 64,
            overlap: 16,
            ..Fluvial::default()
        };
        let b = g.add(fluvial, &[g.port(a, "height").unwrap()]).unwrap();
        let thermal = Thermal {
            iterations: 6,
            ..Thermal::default()
        };
        let c = g.add(thermal, &[g.port(b, "height").unwrap()]).unwrap();
        let (before, after) = (g.port(a, "height").unwrap(), g.port(c, "height").unwrap());
        let tile = Region {
            start: [3_000_000, -1_750_000],
            size: [129, 129],
            halo: 0,
        };
        let eval = |region: Region| {
            let mut store = MemoryStore::default();
            let mut out = g
                .eval(&lattice, region, 7, &[before, after], &mut store)
                .unwrap()
                .layers;
            let after = out.pop().unwrap().f32().unwrap().clone();
            (out.pop().unwrap().f32().unwrap().clone(), after)
        };
        let (input, fa) = eval(tile);
        let (_, east) = eval(tile.neighbour([1, 0]));
        let (_, south) = eval(tile.neighbour([0, 1]));
        let mut moved = 0.0f32;
        for k in 0..129 {
            assert_eq!(
                fa.at(128, k).to_bits(),
                east.at(0, k).to_bits(),
                "east edge, row {k}"
            );
            assert_eq!(
                fa.at(k, 128).to_bits(),
                south.at(k, 0).to_bits(),
                "south edge, column {k}"
            );
            for c in 0..129 {
                moved = moved.max((fa.at(c, k) - input.at(c, k)).abs());
            }
        }
        // Erosion did something to the tile.
        assert!(moved > 1.0, "largest change {moved} m");
        let (_, serial) = og_lanes::with_enabled(false, || eval(tile));
        assert_eq!(serial, fa);
    }
}

/// Reproduction 8: erosion's books. Fluvial erosion never digs below the
/// outlet a sample drains to, so the field's minimum is its floor; per
/// sample the height moves by the sediment it gained less what it wore;
/// thermal erosion only moves material between samples.
#[test]
fn erosion_keeps_its_floor_and_its_volume() {
    use og_worldgen::simulate::{self, Fluvial, Thermal};
    let (lattice, noise, _) = setup();
    let region = Region {
        start: [0, 0],
        size: [257, 257],
        halo: 0,
    };
    let input = sample::noise(&lattice, region, &noise);
    let (eroded, flow) = simulate::fluvial(
        &input,
        &lattice,
        &Fluvial {
            erosion: 2e-3,
            tile: 128,
            overlap: 32,
            ..Fluvial::default()
        },
    );
    let floor = input.data.iter().copied().fold(f32::MAX, f32::min);
    for i in 0..region.len() {
        let h = eroded.height.data[i];
        assert!(h >= floor, "sample {i}: {h} below the floor {floor}");
        let books = input.data[i] + eroded.sediment.data[i] - eroded.wear.data[i];
        assert!((h - books).abs() <= 1e-3, "sample {i}: {h} against {books}");
        assert!(flow.data[i] >= (0.7 * 1.3) * 0.999);
    }
    let sum = |f: &[f32]| f.iter().map(|&x| f64::from(x)).sum::<f64>();
    let worn = sum(&eroded.wear.data);
    assert!(worn > 0.0 && sum(&eroded.sediment.data) > 0.0);

    let slumped = simulate::thermal(&eroded.height, &lattice, &Thermal::default());
    let (before, after) = (sum(&eroded.height.data), sum(&slumped.height.data));
    assert!(sum(&slumped.wear.data) > 0.0);
    assert!(
        (after - before).abs()
            <= 1e-6 * sum(&input.data.iter().map(|x| x.abs()).collect::<Vec<_>>()),
        "thermal moved the volume by {} m·samples",
        after - before
    );
}

mod volume;
