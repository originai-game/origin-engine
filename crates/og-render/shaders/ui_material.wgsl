// A UI material's prelude (og-ui-paint's material.rs), after
// ui_common.wgsl: a paint group's subtree drawn offscreen, read through a
// material into a target of the subtree's size. The built-in materials
// (ui_builtin.wgsl) and a game's `type ui-material` follow it with their
// `Params` and `fn material(m: MaterialInput, p: Params)`.

struct LayerParams {
  // The subtree's rectangle: x, y, width, height in CSS px.
  rect: vec4<f32>,
  params: array<vec4<f32>, 4>,
  // x: the built-in material (ui_builtin.wgsl's `switch`), z: the UI
  // clock in seconds.
  info: vec4<f32>,
  // Used UV extent (xy) and half a target texel (zw).
  sample_uv: vec4<f32>,
};
@group(1) @binding(0) var layer_tex: texture_2d<f32>;
@group(1) @binding(1) var layer_sampler: sampler;
@group(1) @binding(2) var<uniform> layer_params: LayerParams;

struct MaterialInput {
  // 0..1 over the subtree's rectangle from its top left.
  uv: vec2<f32>,
  // CSS px from the rectangle's top left.
  pixel: vec2<f32>,
  // The rectangle's size, CSS px.
  size: vec2<f32>,
  // The UI clock, seconds.
  time: f32,
};

// The layer at `uv`, premultiplied (what was drawn into it).
fn layer_premultiplied(uv: vec2<f32>) -> vec4<f32> {
  // Clamp to the used texels, just as an exact-size target's sampler
  // clamps to its edge: neither padding nor the preceding frame can bleed in.
  let r = layer_params.sample_uv;
  let c = textureSampleLevel(layer_tex, layer_sampler, clamp(uv * r.xy, r.zw, r.xy - r.zw), 0.0);
  // Retained paint blends encoded, premultiplied colours. Materials always
  // read linear light: divide before decoding, never decode premultiplied RGB.
  return vec4<f32>(srgb_decode(c.rgb / max(c.a, 1e-5)) * c.a, c.a);
}

// The layer at `uv`: linear colour, straight alpha.
fn layer(uv: vec2<f32>) -> vec4<f32> {
  let c = layer_premultiplied(uv);
  return vec4<f32>(c.rgb / max(c.a, 1e-5), c.a);
}

// The uv of one CSS px of the layer.
fn layer_texel() -> vec2<f32> {
  return 1.0 / max(layer_params.rect.zw, vec2<f32>(1.0));
}

// A lattice point's value in [0, 1), from integer operations only: PCG
// nested per axis, `pcg(x + pcg(y))`. The float hash this replaces
// (`fract(p * vec2(123.34, 456.21))`, a dot and `fract(q.x * q.y)`) kept the
// last bits of products that each GPU's compiler fuses and rounds its own
// way, so a dissolve's cells differed between DX12 and Metal (Windows/DX12).
// Mixing the axes with one XOR before a single PCG
// left the dissolve with thin vertical slivers; nesting keeps the blobs.
// Every caller passes whole numbers (the value noise's lattice, the
// glitch's slice and tick), so `p` is read as its integer cell.
fn hash12(p: vec2<f32>) -> f32 {
  let c = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
  return hash_unit(c.x + pcg(c.y));
}

// Smooth value noise, 0..1.
fn value_noise(p: vec2<f32>) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  let a = hash12(i);
  let b = hash12(i + vec2<f32>(1.0, 0.0));
  let c = hash12(i + vec2<f32>(0.0, 1.0));
  let d = hash12(i + vec2<f32>(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The material pass: a fullscreen triangle over the target, the material
// at each texel, written encoded and premultiplied as retained paint
// blends.
struct MaterialVertex {
  @builtin(position) position: vec4<f32>,
  @location(0) uv: vec2<f32>,
};

@vertex
fn vs_paint_material(@builtin(vertex_index) index: u32) -> MaterialVertex {
  let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
  var out: MaterialVertex;
  out.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
  out.uv = uv;
  return out;
}

@fragment
fn fs_paint_material(in: MaterialVertex) -> @location(0) vec4<f32> {
  var m: MaterialInput;
  m.uv = in.uv;
  m.size = layer_params.rect.zw;
  m.pixel = m.uv * m.size;
  m.time = layer_params.info.z;
  let c = material(m, material_params());
  let alpha = clamp(c.a, 0.0, 1.0);
  return vec4<f32>(srgb_encode(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0))) * alpha, alpha);
}
