W='/tmp/wl/crates/og-render/src/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
sub(W+'frame/mod.rs',[("""    /// The seabed sea's wet shore over its seabed (64 × 64 4-bit texels,
    /// `water::shore_wet_mask`): the share of the shore's wet height each
    /// reaches, none inland of the sea-connected water (basins below sea
    /// level stay dry).
    pub shore_mask: [[u32; 4]; 128],
""","""    /// The seabed sea's beaches over its seabed (64 × 64 8-bit texels,
    /// `water::shore_mask`): the square root of the slope the swash runs up
    /// at each, none inland of the sea-connected water (basins below sea
    /// level stay dry).
    pub shore_mask: [[u32; 4]; 256],
    /// Its shore trains (`water::shore_trains`): x their wavenumber
    /// (rad/m), y amplitude (m), z phase now (rad).
    pub shore_trains: [f32; 4],
""")])
f=W+'systems/water/shore.rs'
s=open(f).read()
a=s.index("/// The seabed `field`'s wet shore under"); b=s.index("fn sea_mask_of(")
s=s[:a]+"""/// The seabed `field`'s wet shore under `trains`: over a 64 × 64 grid on
/// it, the slope of each cell's beach (what og_env runs the swash up); the
/// cells inland of the water connected to the grid's edge (the sea's own)
/// none, fading over the distance the wet can reach at the gentlest slope:
/// the damp sand's, and that of the `soaked` metres over its level the sea
/// stood at.
"""+s[b:]
open(f,'w').write(s)
sub(f,[
("""/// 64 × 64 × 4 bits = 2048 bytes).""","""/// 64 × 64 bytes)."""),
("""/// The seabed sea's mask (`FrameUniform::shore_mask`): 64 × 64 4-bit
/// shares of its wet height, zero without one.
pub(crate) fn shore_wet_mask(bodies: &[WaterBody]) -> [[u32; 4]; 128] {
    masked_sea(bodies).map_or([[0; 4]; 128], |(i, s)| sea_mask(s, bodies[i].soaked).packed)
}
""","""/// The seabed sea's mask (`FrameUniform::shore_mask`): the square roots of
/// its beaches' slopes, 64 × 64 bytes, zero without one.
pub(crate) fn shore_mask(bodies: &[WaterBody]) -> [[u32; 4]; MASK_ROWS] {
    masked_sea(bodies).map_or([[0; 4]; MASK_ROWS], |(i, s)| {
        sea_mask(s, bodies[i].soaked).packed
    })
}

/// The masked sea's shore trains at `seconds` (`FrameUniform::shore_trains`),
/// their phase the surface's own (waves/block.rs).
pub(crate) fn shore_trains(bodies: &[WaterBody], seconds: f64) -> [f32; 4] {
    masked_sea(bodies).map_or([0.0; 4], |(_, s)| {
        let t = &s.trains;
        [t.k, t.amplitude, Ocean::train_phase(t, seconds), 0.0]
    })
}
"""),
("""    packed: [[u32; 4]; 128],
    film: f32,""","""    packed: [[u32; 4]; MASK_ROWS],
    film: f32,"""),
("        packed: [[0; 4]; 128],","        packed: [[0; 4]; MASK_ROWS],"),
("const MASK_RES: usize = 64;\n","const MASK_RES: usize = 64;\n/// Its rows of the uniform.\nconst MASK_ROWS: usize = MASK_RES * MASK_RES / 16;\n"),
("use og_env::ocean::{Shore, ShoreTrains};","use og_env::ocean::{Ocean, Shore, ShoreTrains};"),
("    // Each cell's film, and its distance (m) from the sea's water.\n","    // Each cell's beach, and its distance (m) from the sea's water.\n"),
("""    let film: [f32; N * N] = std::array::from_fn(|k| {
        let at = field.origin + Vec2::new((k % N) as f32, (k / N) as f32) * step;
        let slope = field.sample(at).map_or(0.0, |sp| sp.slope);
        trains.run_up(height, slope)
    });
""","""    let slope: [f32; N * N] = std::array::from_fn(|k| {
        let at = field.origin + Vec2::new((k % N) as f32, (k / N) as f32) * step;
        field.sample(at).map_or(0.0, |sp| sp.slope)
    });
"""),
("""    let highest = film.iter().copied().fold(0.0f32, f32::max);
""","""    let steepest = slope.iter().copied().fold(0.0f32, f32::max);
    let highest = trains.run_up(height, steepest);
"""),
])
s=open(f).read()
a=s.index("    let mut packed = [[0u32; 4]; 128];"); b=s.index("    SeaMask {\n        packed,")
s=s[:a]+"""    let mut packed = [[0u32; 4]; MASK_ROWS];
    for k in 0..N * N {
        let reached = 1.0 - smoothstep(0.6 * reach, reach, dist[k]);
        let root = (slope[k] * reached).clamp(0.0, 1.0).sqrt();
        packed[k >> 4][(k >> 2) & 3] |= ((root * 255.0).round() as u32) << ((k & 3) * 8);
    }
"""+s[b:]
a=s.index("    let share = |mask: &SeaMask, z: f32| {"); b=s.index("    let trains = |height: f32|")
s=s[:a]+"""    let slope = |mask: &SeaMask, z: f32| {
        let k = (z / 128.0 * 63.0).round() as usize * MASK_RES + MASK_RES / 2;
        let root = (mask.packed[k >> 4][(k >> 2) & 3] >> ((k & 3) * 8)) & 255;
        (root as f32 / 255.0).powi(2)
    };
"""+s[b:]
s=s.replace("""        // (The shader takes a quarter's share for all of what it left.)
        assert!(share(&left, 100.0 - 12.9) >= 4, "waves of {height} m");
        assert_eq!(share(&left, 4.0), 0, "waves of {height} m");""","""        // (The shader takes the gentlest beach's hundredth for all of what it left.)
        assert!(slope(&left, 100.0 - 12.9) >= 0.01, "waves of {height} m");
        assert_eq!(slope(&left, 4.0), 0.0, "waves of {height} m");""")
s=s.replace("assert_eq!(share(&sea_mask_of(&field, &trains(0.0), 0.0), 100.0), 0);","assert_eq!(slope(&sea_mask_of(&field, &trains(0.0), 0.0), 100.0), 0.0);")
open(f,'w').write(s)
