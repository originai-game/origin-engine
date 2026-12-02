// What the lines read as a surface's facing (fxpost.wgsl fs_outline,
// stylise.wgsl's depth ink, contours and the halftone's facing): the
// prepass's shading normal, and the shape's own facing rebuilt from the
// view depths round the texel. A crease needs both to turn: the shading
// normal past the threshold, as a mesh's hard edges and fine forms draw
// it pixel for pixel, and the shape by a tenth of it, so a normal map, a
// puddle's ripples or a cobble's relief, which turn the shading normal
// where the shape is one smooth face, draw no line. The shape's facing is
// exact on a plane however steeply it recedes, so a floor seen at a
// grazing angle stays one face to the horizon; where a face is too thin
// on the screen to rebuild (a step a pixel high) it reads as turned, and
// the shading normal decides.

// The view-space point at prepass texel `t` of view depth `d` (`depth`'s
// texel centre through `inv_proj`).
fn texel_point(depth: texture_2d<f32>, inv_proj: mat4x4<f32>, t: vec2<i32>, d: f32) -> vec3<f32> {
  return view_point(inv_proj, (vec2<f32>(t) + 0.5) / vec2<f32>(textureDimensions(depth)), d);
}

// The step from `at` (texel `t`, view depth `d`) to its neighbour along
// `e`, towards +e: to the side whose depth is nearer `d`, so a silhouette
// beside the texel does not count, and inwards at the image's edge.
fn texel_step(depth: texture_2d<f32>, inv_proj: mat4x4<f32>, t: vec2<i32>, d: f32, at: vec3<f32>, e: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(depth));
  let tp = clamp(t + e, vec2<i32>(0), size - 1);
  let tm = clamp(t - e, vec2<i32>(0), size - 1);
  let dp = textureLoad(depth, tp, 0).r;
  let dm = textureLoad(depth, tm, 0).r;
  if (any(tp != t) && (abs(dp - d) <= abs(dm - d) || all(tm == t))) {
    return texel_point(depth, inv_proj, tp, dp) - at;
  }
  return at - texel_point(depth, inv_proj, tm, dm);
}

// The shape's facing at prepass texel `t`, in view space, towards the
// camera: the face the depths there lie on.
fn shape_normal(depth: texture_2d<f32>, inv_proj: mat4x4<f32>, t: vec2<i32>) -> vec3<f32> {
  let d = textureLoad(depth, t, 0).r;
  let at = texel_point(depth, inv_proj, t, d);
  let dx = texel_step(depth, inv_proj, t, d, at, vec2<i32>(1, 0));
  let dy = texel_step(depth, inv_proj, t, d, at, vec2<i32>(0, 1));
  // Across and down the screen (y down): +x and -y in view space, whose
  // cross towards the camera is dy x dx.
  let n = cross(dy, dx);
  return n / max(length(n), 1e-30);
}

// A surface's facing at a prepass texel: the shading normal (the
// G-buffer's, world space) and the shape's (view space).
struct LineFacing {
  shade: vec3<f32>,
  shape: vec3<f32>,
};

fn line_facing(depth: texture_2d<f32>, gbuffer: texture_2d<f32>, inv_proj: mat4x4<f32>, t: vec2<i32>) -> LineFacing {
  var f: LineFacing;
  f.shade = oct_decode(textureLoad(gbuffer, t, 0).xy);
  f.shape = shape_normal(depth, inv_proj, t);
  return f;
}

// Whether the surface turns from `a` to the one at prepass texel `t` past
// `threshold` (1 - cos): a crease. The shape is rebuilt only where the
// shading normal turns.
fn line_turned(a: LineFacing, depth: texture_2d<f32>, gbuffer: texture_2d<f32>, inv_proj: mat4x4<f32>, t: vec2<i32>, threshold: f32) -> bool {
  let shade = oct_decode(textureLoad(gbuffer, t, 0).xy);
  if (1.0 - dot(a.shade, shade) <= threshold) { return false; }
  return 1.0 - dot(a.shape, shape_normal(depth, inv_proj, t)) > 0.1 * threshold;
}
