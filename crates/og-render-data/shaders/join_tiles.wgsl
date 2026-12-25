// The tiles near a joint, where two objects that join meet
// (join_marks.wgsl), listed for the draw's indirect quads (join_draw.wgsl
// `vs_join`). A workgroup looks at a tile's pixels for a border between two
// such objects at about one depth, and lists the tiles within its reach.
// After join_marks.wgsl.

@group(1) @binding(2) var<storage, read_write> join_tiles_out: array<u32>;
// The draw's DrawIndirectArgs: 6 vertices, the tiles listed, 0, 0.
@group(1) @binding(3) var<storage, read_write> join_args: array<atomic<u32>, 4>;
// Whether each tile of the screen is listed: cleared before the pass.
@group(1) @binding(4) var<storage, read_write> join_listed: array<atomic<u32>>;

// How far (px) the workgroup's borders reach; 0: it has none.
var<workgroup> join_far: atomic<u32>;

@compute @workgroup_size(8, 8)
fn pick_join_tiles(@builtin(global_invocation_id) id: vec3<u32>, @builtin(workgroup_id) tile: vec3<u32>, @builtin(local_invocation_index) index: u32) {
  let size = textureDimensions(join_depth);
  if (all(id.xy < size)) {
    let px = vec2<i32>(id.xy);
    let a = join_mark(px);
    if (a.reach > 0.0) {
      for (var k = 0; k < 2; k++) {
        let next = px + vec2<i32>(1 - k, k);
        let b = join_mark(next);
        if (b.reach <= 0.0 || b.object == a.object) { continue; }
        let depth = textureLoad(join_depth, px, 0).x;
        let pixel = join_pixel(px, depth);
        // Looser than the draw's own test: it leaves out silhouettes alone.
        let reach = min(a.reach, b.reach);
        if (abs(textureLoad(join_depth, next, 0).x - depth) < reach + 16.0 * pixel) {
          atomicMax(&join_far, u32(ceil(min(reach / pixel, JOIN_FAR))));
        }
      }
    }
  }
  workgroupBarrier();
  let far = atomicLoad(&join_far);
  if (far == 0u) { return; }
  let reach = i32((far + JOIN_TILE - 1u) / JOIN_TILE);
  let side = u32(2 * reach + 1);
  let across = (size + JOIN_TILE - 1u) / JOIN_TILE;
  for (var i = index; i < side * side; i += 64u) {
    let at = vec2<i32>(tile.xy) + vec2<i32>(vec2<u32>(i % side, i / side)) - reach;
    if (any(at < vec2<i32>(0)) || any(at >= vec2<i32>(across))) { continue; }
    let t = vec2<u32>(at);
    if (atomicExchange(&join_listed[t.y * across.x + t.x], 1u) == 0u) {
      join_tiles_out[atomicAdd(&join_args[1], 1u)] = t.x | (t.y << 16u);
    }
  }
}
