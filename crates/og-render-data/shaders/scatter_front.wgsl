// Keep exact view depth for the card fragments, and the farthest depth of
// each 4x4 tile for the camera list. A single uncovered pixel opens a tile.
@group(0) @binding(0) var front: texture_2d<f32>;
@group(0) @binding(1) var snapshot: texture_storage_2d<rg32float, write>;

// The last three rows and columns overlap the next group. Each of the
// first 13x5 lanes also reduces the 4x4 tiles starting at its tile.
var<workgroup> depths: array<f32, 128>;
@compute @workgroup_size(16, 8)
fn snapshot_front(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) id: vec3u) {
  let start = (group.xy * vec2u(13u, 5u) + id.xy) * 4u;
  let size = textureDimensions(front);
  var far = 0.0;
  var pixels: array<f32, 16>;
  for (var i = 0u; i < 16u; i++) {
    let p = start + vec2u(i % 4u, i / 4u);
    pixels[i] = textureLoad(front, min(p, size - 1u), 0).x;
    far = max(far, pixels[i]);
  }
  let lane = id.y * 16u + id.x;
  depths[lane] = far;
  workgroupBarrier();
  if (any(id.xy >= vec2u(13u, 5u)) || any(start >= size)) { return; }
  var block = far;
  for (var y = 0u; y < 4u; y++) {
    let row = lane + y * 16u;
    block = max(block, max(max(depths[row], depths[row+1u]), max(depths[row+2u], depths[row+3u])));
  }
  for (var i = 0u; i < 16u; i++) {
    let p = start + vec2u(i % 4u, i / 4u);
    if (all(p < size)) { textureStore(snapshot, p, vec4f(pixels[i], select(far, block, i == 1u), 0.0, 0.0)); }
  }
}
