p='/tmp/wl/crates/og-env/src/shore.rs'
s=open(p).read()
a="""// (`x + k·x₋₁ + k²·x₋₂ …` from one side, then of that from the other: the
    // two-sided weight, but for a factor every sample shares.)"""
assert a in s
s=s.replace(a,"""// (`x + k·x₋₁ + k²·x₋₂ …` from one side, then of that from the other: the
    // two-sided weight, times what the slopes and the weights share.)""")
s+='''
/// Two beaches, of `slopes` (along x, along z), meeting in a bay's corner at
/// 40 m, 40 m of a 128 m seabed, over bumps `bump` metres high and 5 m long.
#[cfg(test)]
fn bay(slopes: [f32; 2], bump: f32) -> (Shore, impl Fn(Vec2) -> f32) {
    let (n, cell) = (257u32, 0.5);
    let depth = move |p: Vec2| {
        let wave = |x: f32| og_core::math::sin(std::f32::consts::TAU / 5.0 * x);
        slopes[0] * (p.x - 40.0).min((p.y - 40.0) * slopes[1] / slopes[0])
            - bump * wave(p.x) * wave(p.y)
    };
    let samples: Vec<f32> = (0..n * n)
        .map(|i| depth(Vec2::new((i % n) as f32, (i / n) as f32) * cell))
        .collect();
    (Shore::new(Vec2::ZERO, cell, n, n, &samples).unwrap(), depth)
}

/// The swash's edge lies along the ground's contours: it climbs to one height
/// over a beach's bumps and hollows, not to one distance.
#[test]
fn the_swash_climbs_to_one_height_over_a_beachs_bumps() {
    let bump = 0.08;
    let (shore, depth) = bay([0.07, 0.07], bump);
    let trains = ShoreTrains::new(1.0, 1.0, 40.0);
    // Where the water ends up the beach at x (from the land out), and how high
    // the ground is there.
    let edge = |x: f32| {
        (0..3000)
            .map(|i| Vec2::new(x, 20.0 + 0.01 * i as f32))
            .find(|&p| depth(p) + trains.run_up(0.5, shore.sample(p).unwrap().slope) > 0.0)
            .map(|p| (-depth(p), p.y))
            .unwrap()
    };
    let edges: Vec<(f32, f32)> = (0..100).map(|i| edge(70.0 + 0.2 * i as f32)).collect();
    let span = |of: fn(&(f32, f32)) -> f32| {
        let of = || edges.iter().map(of);
        of().fold(f32::MIN, f32::max) - of().fold(f32::MAX, f32::min)
    };
    let (height, reach) = (span(|e| e.0), span(|e| e.1));
    assert!(height < 0.25 * bump, "{height} m of height, {reach} m in and out");
    assert!(reach > 1.0, "{reach}");
}

/// A beach's slope changes smoothly round a corner and from a steep shore to a
/// gentle one, and leaves the steep one steep.
#[test]
fn a_beachs_slope_has_no_step_and_a_steep_shore_stays_steep() {
    for slopes in [[0.07, 0.07], [0.7, 0.07]] {
        let (shore, _) = bay(slopes, 0.02);
        let c = shore.columns as usize;
        let most = slopes[0].max(slopes[1]);
        for (i, &s) in shore.slopes.iter().enumerate() {
            for next in [(i % c + 1 < c).then_some(i + 1), Some(i + c)] {
                let Some(&next) = next.and_then(|n| shore.slopes.get(n)) else {
                    continue;
                };
                assert!((s - next).abs() < 0.1 * most, "{slopes:?} at {i}");
            }
        }
        for along in [70.0, 100.0] {
            let [a, b] = [Vec2::new(38.0, along), Vec2::new(along, 38.0)]
                .map(|p| shore.sample(p).unwrap().slope);
            assert!((a / slopes[0] - 1.0).abs() < 0.15, "{a} {slopes:?}");
            assert!((b / slopes[1] - 1.0).abs() < 0.15, "{b} {slopes:?}");
        }
    }
}
'''
open(p,'w').write(s)
