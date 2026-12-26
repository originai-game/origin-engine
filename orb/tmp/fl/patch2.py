p='crates/og-env/src/shore.rs';s=open(p).read()
a=s.index("    // Two sweeps over the grid, each sample from the neighbours before it.");b=s.index("    out\n}\n",a)
s=s[:a]+'''    // Over the grid and back, each sample from its neighbours before it.
    for way in [-1isize, 1] {
        for n in 0..out.len() {
            let i = if way < 0 { n } else { out.len() - 1 - n };
            for (dx, dz) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let x = (i % columns).wrapping_add_signed(way * dx);
                let z = (i / columns).wrapping_add_signed(way * dz);
                if x < columns && z < rows {
                    let far = REACH_GROWTH * cell * Vec2::new(dx as f32, dz as f32).length();
                    out[i] = out[i].min(out[z * columns + x] + far);
                }
            }
        }
    }
'''+s[b:]
s+='''
/// The trains' sweep never lays the water over itself, bar a sliver: neither
/// where a bay's two shores meet nor before a steep one.
#[test]
fn the_trains_do_not_fold_the_surface_over_itself() {
    let still = crate::ocean::Ocean {
        waves: [Default::default(); crate::ocean::OCEAN_WAVES],
    };
    let trains = ShoreTrains::new(0.6, 1.0, 40.0);
    for slopes in [[0.07, 0.07], [0.7, 0.07]] {
        let (shore, _) = bay(slopes, 0.08);
        let (mut wet, mut folded) = (0, 0);
        for phase in (0..8).map(|i| i as f32 * std::f32::consts::FRAC_PI_4) {
            let swept = |p: Vec2| {
                let at = still.shoaling(shore.sample(p), &trains, phase);
                let (s, c) = og_core::math::sin_cos(at.phase);
                p + at.inshore * (at.lean * c + at.skew * s)
            };
            for i in 0..200 * 200 {
                let p = Vec2::new((i % 200) as f32, (i / 200) as f32) * 0.4 + 20.0;
                if shore.sample(p).unwrap().depth < 0.05 {
                    continue;
                }
                let along = |d: Vec2| (swept(p + d) - swept(p - d)) / 0.2;
                wet += 1;
                folded += usize::from(along(Vec2::X * 0.1).perp_dot(along(Vec2::Y * 0.1)) < 0.0);
            }
        }
        println!("{slopes:?}: {folded} of {wet}");
        assert!(folded * 500 < wet, "{slopes:?}: {folded} of {wet}");
    }
}
'''
open(p,'w').write(s)
