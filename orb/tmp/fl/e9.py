W='/tmp/wl/crates/og-render/src/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
sub(W+'frame/mod.rs',[("""    pub shore_mask: [[u32; 4]; 256],
""","""    pub shore_mask: [[u32; 4]; 256],
    /// How much of the swash still rises at each (64 × 64 4-bit texels: all
    /// of it on the beach, fading seaward).
    pub shore_swash: [[u32; 4]; 128],
""")])
sub(W+'renderer/render/frame_uniform.rs',[("            shore_mask: water::shore_mask(scene_water),\n","            shore_mask,\n            shore_swash,\n"),
])
sub(W+'systems/water/shore.rs',[
("/// 64 × 64 bytes).","/// 64 × 64 bytes; `FrameUniform::shore_swash`: 4 bits)."),
("""/// The seabed sea's mask (`FrameUniform::shore_mask`): the square roots of
/// its beaches' slopes, 64 × 64 bytes, zero without one.
pub(crate) fn shore_mask(bodies: &[WaterBody]) -> [[u32; 4]; MASK_ROWS] {
    masked_sea(bodies).map_or([[0; 4]; MASK_ROWS], |(i, s)| {
        sea_mask(s, bodies[i].soaked).packed
    })
}
""","""/// The seabed sea's mask, zero without one: the square roots of its beaches'
/// slopes (`FrameUniform::shore_mask`) and how much of its swash rises there
/// (`FrameUniform::shore_swash`).
pub(crate) fn shore_mask(
    bodies: &[WaterBody],
) -> ([[u32; 4]; MASK_ROWS], [[u32; 4]; MASK_ROWS / 2]) {
    masked_sea(bodies).map_or(([[0; 4]; MASK_ROWS], [[0; 4]; MASK_ROWS / 2]), |(i, s)| {
        let m = sea_mask(s, bodies[i].soaked);
        (m.slopes, m.rises)
    })
}
"""),
("""    packed: [[u32; 4]; MASK_ROWS],
    film: f32,""","""    slopes: [[u32; 4]; MASK_ROWS],
    rises: [[u32; 4]; MASK_ROWS / 2],
    film: f32,"""),
("        packed: [[0; 4]; MASK_ROWS],\n","        slopes: [[0; 4]; MASK_ROWS],\n        rises: [[0; 4]; MASK_ROWS / 2],\n"),
("""/// it, the slope of each cell's beach (what og_env runs the swash up); the
""","""/// it, the slope of each cell's beach (what og_env runs the swash up) and how
/// much of the swash rises there (its fade seaward at their mean group); the
"""),
("""    let slope: [f32; N * N] = std::array::from_fn(|k| {
        let at = field.origin + Vec2::new((k % N) as f32, (k / N) as f32) * step;
        field.sample(at).map_or(0.0, |sp| sp.slope)
    });
""","""    let beach: [(f32, f32); N * N] = std::array::from_fn(|k| {
        let at = field.origin + Vec2::new((k % N) as f32, (k / N) as f32) * step;
        let at = field.sample(at);
        at.map_or((0.0, 0.0), |sp| (sp.slope, sp.slope * sp.distance))
    });
"""),
("slope.iter().copied().fold(0.0f32, f32::max)","beach.iter().map(|b| b.0).fold(0.0f32, f32::max)"),
("    let mut packed = [[0u32; 4]; MASK_ROWS];\n","    let mut slopes = [[0u32; 4]; MASK_ROWS];\n    let mut rises = [[0u32; 4]; MASK_ROWS / 2];\n"),
("(slope[k] * reached)","(beach[k].0 * reached)"),
("""        packed[k >> 4][(k >> 2) & 3] |= ((root * 255.0).round() as u32) << ((k & 3) * 8);
""","""        slopes[k >> 4][(k >> 2) & 3] |= ((root * 255.0).round() as u32) << ((k & 3) * 8);
        let rise = 1.0 - smoothstep(0.0, height.max(1e-6), beach[k].1);
        rises[k >> 5][(k >> 3) & 3] |= ((rise * 15.0).round() as u32) << ((k & 7) * 4);
"""),
("    SeaMask {\n        packed,","    SeaMask {\n        slopes,\n        rises,"),
("(mask.packed[k","(mask.slopes[k"),
])
