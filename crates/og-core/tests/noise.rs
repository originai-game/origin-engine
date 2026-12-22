//! World-frame noise is as fine far from the origin as beside it, Worley
//! finds the nearest points there are, and the fractals keep their formulas.

use og_core::hash::{pcg, unit24};
use og_core::noise::{Fbm, NoiseKind, worley2_periodic, worley3_periodic};

const KINDS: [NoiseKind; 6] = [
    NoiseKind::Perlin,
    NoiseKind::Simplex,
    NoiseKind::Worley,
    NoiseKind::WorleyEdge,
    NoiseKind::Ridged,
    NoiseKind::Billow,
];

/// The largest step between samples a 256th of the finest octave's cell
/// apart, along a line from `at`, and the range they span.
fn walk(f: &Fbm, at: [f64; 3], flat: bool) -> (f32, f32) {
    let cell = 1.0 / (f64::from(f.frequency) * f64::from(1u32 << (f.octaves - 1)));
    let line: Vec<f32> = (0..4096)
        .map(|i| {
            let d = f64::from(i) * cell / 256.0;
            let [x, y, z] = [at[0] + d, at[1] + 0.7 * d, at[2] - 0.4 * d];
            if flat {
                f.at_world(x, y)
            } else {
                f.at_world3(x, y, z)
            }
        })
        .collect();
    let step = line.windows(2).map(|w| (w[1] - w[0]).abs());
    let (lo, hi) = line
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    (step.fold(0.0, f32::max), hi - lo)
}

/// The finest octave's cells pass an i32 there on both sides of zero: a
/// cell index that clamped would draw flat ground, a coordinate rounded
/// before it is split (or split before a simplex is skewed) steps.
#[test]
fn far_from_the_origin_noise_is_continuous_and_still_varies() {
    for kind in KINDS {
        let f = Fbm {
            seed: 11,
            kind,
            octaves: 9,
            frequency: 4.0,
            lacunarity: 2.0,
            // Every octave at one weight, so the finest one's steps show.
            gain: 1.0,
            ..Fbm::default()
        };
        for flat in [true, false] {
            let (near, _) = walk(&f, [3.3, -7.1, 5.9], flat);
            for far in [[4.1e6, -4.3e6, 5.0e6], [-4.1e6, 4.3e6, -5.0e6]] {
                let (step, range) = walk(&f, far, flat);
                assert!(
                    step < 2.0 * near,
                    "{kind:?} flat {flat} at {far:?}: steps of {step}, {near} near the origin"
                );
                assert!(range > 0.1, "{kind:?} flat {flat} at {far:?} spans {range}");
            }
        }
    }
}

/// Every cell around the sample visited, low to high: what Worley's search,
/// which skips cells too far to matter, must equal to the bit. Placed worlds
/// and cooked textures stand on these values.
fn every_cell(seed: u32, at: [f32; 3], period: i32, flat: bool) -> [u32; 3] {
    let cell = at.map(f32::floor);
    let (mut d1, mut d2, mut id) = (f32::MAX, f32::MAX, 0);
    for i in if flat { 9..18 } else { 0..27 } {
        let o = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
        let mut key = seed.wrapping_mul(0x9e37_79b9);
        for (k, prime) in [73_856_093, 19_349_663, 83_492_791].into_iter().enumerate() {
            if k < 2 || !flat {
                let c = (cell[k] as i32 + o[k]).rem_euclid(period) as u32;
                key ^= c.wrapping_mul(prime);
            }
        }
        let h0 = pcg(key);
        let h1 = pcg(h0 ^ 0x6c8e_9cf5);
        let h2 = pcg(h1 ^ 0x94d0_49bb);
        let mut d = 0.0;
        for (k, h) in [h0, h1, h2].into_iter().enumerate() {
            if k < 2 || !flat {
                let off = o[k] as f32 + 0.075 + 0.85 * unit24(h) - (at[k] - cell[k]);
                d += off * off;
            }
        }
        if d < d1 {
            (d2, d1, id) = (d1, d, h0);
        } else if d < d2 {
            d2 = d;
        }
    }
    [d1.sqrt().to_bits(), d2.sqrt().to_bits(), id]
}

#[test]
fn worley_finds_the_two_nearest_points_to_the_bit() {
    let check = |seed: u32, at: [f32; 3], period: u32| {
        let [x, y, z] = at;
        let flat = worley2_periodic(seed, x, y, period, period);
        let deep = worley3_periodic(seed, x, y, z, period, period, period);
        for (s, flat) in [(flat, true), (deep, false)] {
            assert_eq!(
                [s.f1.to_bits(), s.f2.to_bits(), s.cell],
                every_cell(seed, at, period as i32, flat),
                "seed {seed} at {at:?}, period {period}, flat {flat}"
            );
        }
    };
    for i in 0..60_000u32 {
        let draw = |k: u32| pcg(pcg(i) ^ k);
        // On cell borders, at their middles and anywhere.
        let at = [0, 1, 2].map(|k| {
            let x = (unit24(draw(k)) - 0.5) * 60.0;
            match draw(k + 3) % 4 {
                0 => x.floor(),
                1 => x.floor() + 0.5,
                _ => x,
            }
        });
        check(i, at, 1 + draw(6) % 9);
    }
    // Two cells' points exactly as near as each other: the lower cell's id.
    for seed in [12_239_839, 39_751_676, 44_984_774] {
        check(seed, [0.0; 3], 9);
    }
}

/// Points off any lattice, a few cells of the coarsest octave apart.
fn places() -> impl Iterator<Item = [f32; 3]> {
    (0..400).map(|i| {
        let i = i as f32;
        [0.137 + i * 0.731, -5.3 + i * 0.317, 2.9 - i * 0.173]
    })
}

#[test]
fn ping_pong_folds_and_height_weight_quiets_hollows() {
    let base = Fbm {
        seed: 5,
        kind: NoiseKind::Simplex,
        octaves: 1,
        frequency: 0.7,
        ..Fbm::default()
    };
    let fine = Fbm {
        seed: base.seed.wrapping_add(0x9e37_79b9),
        frequency: 1.4,
        ..base
    };
    for [x, y, z] in places() {
        for flat in [true, false] {
            // Folded once, a noise is its ridges.
            let folded = Fbm {
                ping_pong: 1.0,
                ..base
            };
            let ridged = Fbm {
                kind: NoiseKind::Ridged,
                ..base
            };
            let (a, b) = (folded.at(x, y, z, flat), ridged.at(x, y, z, flat));
            assert!((a - b).abs() < 1e-5, "{a} is not the ridge {b}");
            // The second octave counts by how high the first stands.
            let weighted = Fbm {
                octaves: 2,
                height_weight: 0.6,
                ..base
            };
            let (n0, n1) = (base.at(x, y, z, flat), fine.at(x, y, z, flat));
            let share = 0.4 + 0.6 * (n0 + 1.0) / 2.0;
            let want = (n0 + 0.5 * share * n1) / 1.5;
            let got = weighted.at(x, y, z, flat);
            assert!((got - want).abs() < 1e-5, "{got} for {want}");
        }
    }
}

/// The analytic gradient follows the fold and the weights: each octave's
/// weight has slopes of its own.
#[test]
fn a_folded_weighted_fractal_has_its_own_gradient() {
    let f = Fbm {
        seed: 9,
        octaves: 4,
        frequency: 0.5,
        ping_pong: 1.3,
        height_weight: 0.8,
        ..Fbm::default()
    };
    const H: f32 = 1.0 / 512.0;
    let mut off = 0;
    for [x, y, z] in places() {
        let d = f.deriv3(x, y, z);
        assert!((d[0] - f.at(x, y, z, false)).abs() < 1e-6);
        let g = f.deriv2(x, y);
        assert!((g[0] - f.at(x, y, 0.0, true)).abs() < 1e-6);
        let slope = |a: [f32; 3], b: [f32; 3], flat| {
            (f.at(a[0], a[1], a[2], flat) - f.at(b[0], b[1], b[2], flat)) / (2.0 * H)
        };
        for (got, want) in [
            (d[1], slope([x + H, y, z], [x - H, y, z], false)),
            (d[2], slope([x, y + H, z], [x, y - H, z], false)),
            (d[3], slope([x, y, z + H], [x, y, z - H], false)),
            (g[1], slope([x + H, y, z], [x - H, y, z], true)),
            (g[2], slope([x, y + H, z], [x, y - H, z], true)),
        ] {
            off += u32::from((got - want).abs() > 0.05);
        }
    }
    // A difference that straddles a crease has no slope to agree with.
    assert!(off < 100, "{off} of 2000 slopes are off");
}
