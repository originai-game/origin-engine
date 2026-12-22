//! World-frame noise is as fine far from the origin as beside it.

use og_core::noise::{Fbm, NoiseKind};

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
