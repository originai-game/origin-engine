// Keep exact view depth for the card fragments, and the farthest depth of
// each 4x4 tile for the camera list. A single uncovered pixel opens a tile.
@group(0) @binding(0) var front: texture_2d<f32>;
@group(0) @binding(1) var snapshot: texture_storage_2d<rg32float, write>;

@compute @workgroup_size(8, 8)
fn snapshot_front(@builtin(global_invocation_id) id: vec3u) {
  let start = id.xy * 4u;
  let size = textureDimensions(front);
  if (any(start >= size)) { return; }
  var far = 0.0;
  var pixels: array<f32, 16>;
  for (var i = 0u; i < 16u; i++) {
    let p = start + vec2u(i % 4u, i / 4u);
    pixels[i] = textureLoad(front, min(p, size - 1u), 0).x;
    far = max(far, pixels[i]);
  }
  for (var i = 0u; i < 16u; i++) {
    let p = start + vec2u(i % 4u, i / 4u);
    if (all(p < size)) { textureStore(snapshot, p, vec4f(pixels[i], far, 0.0, 0.0)); }
  }
}
