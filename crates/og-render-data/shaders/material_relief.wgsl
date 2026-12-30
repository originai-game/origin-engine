// A material's detail up close: a height map that shifts its maps with the
// view, as the relief they show would (parallax occlusion), and shades its
// hollows from the sun (`relief_sun`), and a finer normal map over its own.
// After the material's textures, whose `relief_texel` reads their pack
// (physical.rs `relief_plan`): g the height, ba the detail normal's x and y.

// Whether a pipeline has either (a material's `heightMap` or
// `detailNormalMap`: pipeline_features.rs).
override OG_RELIEF: bool = true;

// How far the relief moved the fragment's uv.
var<private> relief_shift: vec2<f32>;

// Where the eye's ray met the relief, for `relief_sun`: the uv, how deep (0
// its top, 1 its floor), the maps' level, and the uv a ray towards the sun
// crosses from the floor to the top.
var<private> relief_met: vec2<f32>;
var<private> relief_deep: f32;
var<private> relief_mip: f32;
var<private> relief_sunward: vec2<f32>;

// Slot `slot`'s uv as the mesh has it: what a map's level is taken from,
// for the shifted one jumps where the relief hides itself.
fn relief_flat(slot: u32, uv: vec2<f32>) -> vec2<f32> {
  if (!OG_RELIEF) { return material_uv(slot, uv); }
  return material_uv(slot, uv - relief_shift);
}

// The height at `uv` in the pack's `level`.
fn relief_height(uv: vec2<f32>, level: f32) -> f32 {
  return relief_level(material_uv(UV_MAP, uv) * bitcast<f32>(material.stamp.y), level).g;
}

// `uv` (its change across the pixel `dx`, `dy`) where the eye's ray meets
// the relief under the surface at `p`. The ray goes down in even steps, more
// of them the flatter it comes in, and meets the relief between the last
// two. The relief sinks away as its depth spans fewer pixels.
fn relief_uv(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, normal: vec3<f32>, tangent: vec4<f32>, p: vec3<f32>) -> vec2<f32> {
  let depth = material.uv[9].w * frame.texture_lod.w;
  if (depth <= 0.0) { return uv; }
  let m = material.uv[UV_MAP * 2u];
  let gx = vec2<f32>(dot(m.xy, dx), dot(m.zw, dx));
  let gy = vec2<f32>(dot(m.xy, dy), dot(m.zw, dy));
  let shown = smoothstep(1.5, 5.0, depth / max(max(length(gx), length(gy)), 1e-8));
  let n = safe_normalize(normal, vec3<f32>(0.0, 1.0, 0.0));
  let t = tangent.xyz - n * dot(n, tangent.xyz);
  let v = toward_eye(p);
  let up = dot(v, n);
  if (shown <= 0.0 || up <= 0.0 || dot(t, t) <= 1e-12) { return uv; }
  let along = normalize(t);
  // The bitangent runs up the image, against v (Vertex::tangent).
  let across = cross(n, along) * select(1.0, -1.0, tangent.w < 0.0);
  // The uv the ray crosses from the top of the relief to its floor: what
  // comes in flatter than about 11 degrees crosses no more.
  let repeats = sqrt(max(abs(m.x * m.w - m.y * m.z), 1e-12));
  let reach = vec2<f32>(-dot(v, along), dot(v, across)) * (depth * shown / (repeats * max(up, 0.2)));
  let steps = mix(24.0, 8.0, up);
  let count = i32(steps);
  let stride = 1.0 / f32(count);
  // One level for the march, by the pixel's area on the map: the maps' own
  // anisotropic reads would be paid at every step.
  let texels = relief_size() * bitcast<f32>(material.stamp.y) * texture_grad_scale();
  let level = 0.5 * log2(max(abs(gx.x * gy.y - gx.y * gy.x) * texels.x * texels.y, 1e-12));
  var over = 1.0 - relief_height(uv, level);
  var at = 0.0;
  for (var i = 0; i < count && over > 0.0; i++) {
    at += stride;
    let under = 1.0 - relief_height(uv + reach * at, level) - at;
    if (under <= 0.0) {
      at -= stride * under / min(under - over, -1e-6);
      break;
    }
    over = under;
  }
  let l = normalize(frame.light_dir.xyz);
  relief_met = uv + reach * at;
  relief_deep = at;
  relief_mip = level;
  relief_sunward = vec2<f32>(dot(l, along), -dot(l, across)) * (depth * shown / (repeats * max(dot(l, n), 0.2)));
  return relief_met;
}

// How much of the sun the relief's own heights let through to where the
// eye's ray met it: a ray from there up to the relief's top, dimmed by how
// far the highest stone in its way stands over it.
fn relief_sun() -> f32 {
  if (!OG_RELIEF || relief_deep <= 0.0) { return 1.0; }
  var over = 0.0;
  for (var i = 1; i <= 8; i++) {
    let rise = relief_deep * f32(i) / 8.0;
    let ground = 1.0 - relief_height(relief_met + relief_sunward * rise, relief_mip);
    over = max(over, relief_deep - rise - ground);
  }
  return 1.0 - smoothstep(0.0, 0.15, over);
}

// The tangent-space normal `map` with the detail's over it, `at` the normal
// map's uv and `dx`, `dy` its change across the pixel: the detail's slopes
// added, which its mips flatten with distance.
fn relief_normal(map: vec3<f32>, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
  if (!OG_RELIEF || material.uv[9].z <= 0.0) { return map; }
  let k = material.uv[5].w;
  let scale = k * texture_grad_scale();
  let fine = relief_texel(at * k, dx * scale, dy * scale).ba * 2.0 - 1.0;
  return vec3<f32>(map.xy + fine * material.uv[9].z, map.z);
}

// Whether the fragment's normal comes from its maps.
fn maps_normal() -> bool {
  return material.flags.x > 0.5 || (OG_RELIEF && material.uv[9].z > 0.0);
}
