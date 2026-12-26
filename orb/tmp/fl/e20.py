W='/tmp/wl/crates/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
sub(W+'og-render-data/shaders/weather_surface.wgsl',[
("beach at one texel of its maps: x the square","beach at one texel of its mask: x the square"),
("""  let slopes = frame.shore_mask[k >> 4u][(k >> 2u) & 3u] >> ((k & 3u) * 8u);
  let rises = frame.shore_swash[k >> 5u][(k >> 3u) & 3u] >> ((k & 7u) * 4u);
  return vec2<f32>(vec2<u32>(slopes & 255u, rises & 15u)) / vec2<f32>(255.0, 15.0);
""","""  let beach = frame.shore_mask[k >> 3u][(k >> 1u) & 3u] >> ((k & 1u) * 16u);
  return vec2<f32>(vec2<u32>(beach & 255u, (beach >> 8u) & 255u)) / 255.0;
""")])
s=open(W+'og-render-data/shaders/frame.wgsl').read()
i=s.index("  // The seabed sea's beaches (64x64 8-bit"); j=s.index("  // Its shore trains (water/shore.rs")
s=s[:i]+"""  // The seabed sea's beaches (64x64 16-bit texels over its seabed, water/shore.rs shore_mask): the low byte the square
  // root of the slope its swash runs up at each (0 inland of the sea-connected water), the high byte how much of the
  // swash rises there (all of it on the beach, fading seaward and where two shores meet).
  shore_mask: array<vec4<u32>, 512>,
"""+s[j:]
open(W+'og-render-data/shaders/frame.wgsl','w').write(s)
s=open(W+'og-render/src/frame/mod.rs').read()
i=s.index("    /// The seabed sea's beaches over its seabed"); j=s.index("    /// Its shore trains (`water::shore_trains`)")
s=s[:i]+"""    /// The seabed sea's beaches over its seabed (64 × 64 16-bit texels,
    /// `water::shore_mask`): the square root of the slope the swash runs up
    /// at each (none inland of the sea-connected water: basins below sea
    /// level stay dry), then how much of the swash rises there (all of it on
    /// the beach, fading seaward).
    pub shore_mask: [[u32; 4]; 512],
"""+s[j:]
open(W+'og-render/src/frame/mod.rs','w').write(s)
sub(W+'og-render/src/renderer/render/frame_uniform.rs',[
("        let (shore_mask, shore_swash) = water::shore_mask(scene_water);\n",""),
("            shore_mask,\n            shore_swash,\n","            shore_mask: water::shore_mask(scene_water),\n")])
sub(W+'og-render/src/systems/water/shore.rs',[
("/// 64 × 64 bytes; `FrameUniform::shore_swash`: 4 bits).","/// 64 × 64 × 16 bits)."),
("MASK_RES * MASK_RES / 16;","MASK_RES * MASK_RES / 8;"),
("""/// slopes (`FrameUniform::shore_mask`) and how much of its swash rises there
/// (`FrameUniform::shore_swash`).
pub(crate) fn shore_mask(
    bodies: &[WaterBody],
) -> ([[u32; 4]; MASK_ROWS], [[u32; 4]; MASK_ROWS / 2]) {
    masked_sea(bodies).map_or(([[0; 4]; MASK_ROWS], [[0; 4]; MASK_ROWS / 2]), |(i, s)| {
        let m = sea_mask(s, bodies[i].soaked);
        (m.slopes, m.rises)
    })
}
""","""/// slopes and how much of its swash rises there (`FrameUniform::shore_mask`).
pub(crate) fn shore_mask(bodies: &[WaterBody]) -> [[u32; 4]; MASK_ROWS] {
    masked_sea(bodies).map_or([[0; 4]; MASK_ROWS], |(i, s)| {
        sea_mask(s, bodies[i].soaked).packed
    })
}
"""),
("""    slopes: [[u32; 4]; MASK_ROWS],
    rises: [[u32; 4]; MASK_ROWS / 2],
""","    packed: [[u32; 4]; MASK_ROWS],\n"),
("""        slopes: [[0; 4]; MASK_ROWS],
        rises: [[0; 4]; MASK_ROWS / 2],
""","        packed: [[0; 4]; MASK_ROWS],\n"),
("""    let mut slopes = [[0u32; 4]; MASK_ROWS];
    let mut rises = [[0u32; 4]; MASK_ROWS / 2];
""","    let mut packed = [[0u32; 4]; MASK_ROWS];\n"),
("""        slopes[k >> 4][(k >> 2) & 3] |= ((root * 255.0).round() as u32) << ((k & 3) * 8);
        rises[k >> 5][(k >> 3) & 3] |= ((beach[k].1 * 15.0).round() as u32) << ((k & 7) * 4);
""","""        let byte = |v: f32| (v * 255.0).round() as u32;
        let texel = byte(root) | byte(beach[k].1) << 8;
        packed[k >> 3][(k >> 1) & 3] |= texel << ((k & 1) * 16);
"""),
("        slopes,\n        rises,\n","        packed,\n"),
("(mask.slopes[k >> 4][(k >> 2) & 3] >> ((k & 3) * 8)) & 255","(mask.packed[k >> 3][(k >> 1) & 3] >> ((k & 1) * 16)) & 255"),
])
