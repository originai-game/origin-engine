// The marks the prepass left of the objects that run into each other
// (common.wgsl `join_bits`), read alike by the tiles' pick (join_tiles.wgsl)
// and the draw (join_draw.wgsl). After the frame's group.

@group(1) @binding(0) var join_depth: texture_2d<f32>;  // the prepass's view depth
@group(1) @binding(1) var join_marks: texture_2d<f32>;  // its outline target

// A listed tile's side in pixels (shading/joins.rs `TILE`).
const JOIN_TILE = 8u;
// The farthest from a joint, in pixels, that it is looked for.
const JOIN_FAR = 128.0;

struct JoinMark {
  reach: f32,     // how far from the line it blends (m); 0: not at all
  object: u32,    // its id
  strength: f32,
};

// None off the screen.
fn join_mark(px: vec2<i32>) -> JoinMark {
  if (any(px < vec2<i32>(0)) || any(px >= vec2<i32>(textureDimensions(join_marks)))) { return JoinMark(0.0, 0u, 0.0); }
  let t = vec4<u32>(round(textureLoad(join_marks, px, 0) * 255.0));
  return JoinMark(join_of(t), t.a, seam_of(t).y);
}

fn join_point(px: vec2<i32>, depth: f32) -> vec3<f32> {
  let at = (vec2<f32>(px) + 0.5) / vec2<f32>(textureDimensions(join_depth)) * 2.0 - 1.0;
  return depth_point(vec2<f32>(at.x, -at.y), depth);
}

// The metres across a pixel at `depth`.
fn join_pixel(px: vec2<i32>, depth: f32) -> f32 {
  return max(distance(join_point(px, depth), join_point(px + vec2<i32>(0, 1), depth)), 1e-6);
}
