// The view depth of a planar reflection (systems/water/mirror_depth.rs) from its depth buffer, whose near plane lies
// in the mirror: the view depth of a point is linear in its place over clip w, and so is one, so both come from the
// clip place by a row each.

struct Rows {
  depth: vec4f,
  one: vec4f,
};

@group(0) @binding(0) var<uniform> rows: Rows;
@group(0) @binding(1) var mirror_depth: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, 0.0, 1.0);
}

// Where it is open sky the clear's distance stays.
@fragment
fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let d = textureLoad(mirror_depth, vec2<i32>(at.xy), 0).r;
  if (d <= 0.0) { discard; }
  let uv = at.xy / vec2f(textureDimensions(mirror_depth));
  let clip = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
  return vec4f(dot(rows.depth, clip) / dot(rows.one, clip), 0.0, 0.0, 0.0);
}
