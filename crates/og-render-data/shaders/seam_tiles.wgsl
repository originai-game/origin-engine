// The small tiles holding a pixel of the band where objects meet the
// terrain (seam_band.wgsl), listed for the draw's indirect quads
// (seam_ground.wgsl `vs_seam`): most of a frame is not in it, and the
// ground's shader is long. A pixel an invocation, a workgroup 8x8 of them.
// After seam_band.wgsl.

@group(2) @binding(5) var<storage, read_write> seam_tiles_out: array<u32>;
// The draw's DrawIndirectArgs: 6 vertices, the tiles listed, 0, 0.
@group(2) @binding(6) var<storage, read_write> seam_args: array<atomic<u32>, 4>;

// The workgroup's tiles along a side, and a bit for each in the band.
const SEAM_ACROSS = 8u / SEAM_TILE;
var<workgroup> seam_found: atomic<u32>;

@compute @workgroup_size(8, 8)
fn pick_seam_tiles(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_id) local: vec3<u32>, @builtin(local_invocation_index) index: u32) {
  if (all(id.xy < textureDimensions(seam_depth))) {
    let px = vec2<i32>(id.xy);
    let mark = seam_mark(px);
    if (mark.x > 0.0 && mark.y > 0.0) {
      let depth = textureLoad(seam_depth, px, 0).x;
      if (seam_band(seam_point(px, depth), depth, mark.x).share > 0.0) {
        let tile = local.xy / SEAM_TILE;
        atomicOr(&seam_found, 1u << (tile.y * SEAM_ACROSS + tile.x));
      }
    }
  }
  workgroupBarrier();
  if (index < SEAM_ACROSS * SEAM_ACROSS && (atomicLoad(&seam_found) & (1u << index)) != 0u) {
    let tile = (id.xy - local.xy) / SEAM_TILE + vec2<u32>(index % SEAM_ACROSS, index / SEAM_ACROSS);
    seam_tiles_out[atomicAdd(&seam_args[1], 1u)] = tile.x | (tile.y << 16u);
  }
}
