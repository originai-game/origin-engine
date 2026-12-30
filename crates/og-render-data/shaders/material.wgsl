// The StandardMaterial bindings (group 1) and the dissolve, shared by the
// lit, prepass and shadow shaders. Prepended after noise.wgsl.

// `MaterialUniform` in material.rs (a StandardMaterial).
struct MaterialFactors {
  base_color: vec4<f32>,  // rgb: colour, a: opacity
  mr: vec4<f32>,          // x: metalness, y: roughness, zw: normal scale
  emissive: vec4<f32>,    // rgb: emissive x intensity, w: alpha cutoff (<0 = none)
  flags: vec4<f32>,       // x: normal map (0 none, 1 rgb, 2 two-channel), y: ao intensity (<0 no map), z: env intensity, w: mode bits (1 flat, 2 unlit, 4 blended, 2048 an alpha-hashed shadow, 4096 a solid transmissive body, 8192 a map drawn anew each frame)
  toon: vec4<f32>,        // x: toon (0 off, 1 gradient map, 2 built-in bands), y: rim intensity, z: rim power, w: flash amount
  rim: vec4<f32>,         // rgb: rim colour, w: dissolve amount
  flash: vec4<f32>,       // rgb: flash colour, w: dissolve edge width
  dissolve: vec4<f32>,    // rgb: dissolve edge colour, w: noise scale (<0: the dissolve map, minus its repeat)
  outline: vec4<f32>,     // x: its line's row in the line colours (lighting.wgsl outline_bytes), w: outline width (px)
  coat: vec4<f32>,        // x: clearcoat (0 none), y: clearcoat roughness, z: leaf translucency, w: optical depth scale
  grime: vec4<f32>,       // rgb: dirt colour, w: cover
  variation: vec4<f32>,   // x: grime fade height (m), y: dry stains and twice the 64ths of the scuffs, z: stochastic tiling, w: the light its shadow lets through (transmission)
  uv: array<vec4<f32>, 10>,  // per slot (UV_MAP and on): [a, b, c, d], [tx, ty, 0, 0]; uv[1].zw holds base/normal array layers, uv[3].z paintDetail, uv[3].w weathering and twice the 64ths of its own snow (weather_surface.wgsl weather_share), uv[5].z minWidth, uv[5].w detailRepeat, uv[9].zw the detail normal's strength and the relief's depth
  custom: array<vec4<f32>, 8>,  // a material shader's parameters (hooks.rs)
  previous_custom: array<vec4<f32>, 8>,  // the parameters the frame before `stamp.x` drew, not the last simulation tick
  stamp: vec4<u32>,  // x: the drawn frame the material was last written in (frame.wgsl `params_moved`), y: heightRepeat's bits, z: carPaint's, w unused
};

//#if !BINDLESS
@group(1) @binding(0) var<uniform> material: MaterialFactors;
//#else
//#hook bindless_material_bindings
//#endif

// The normal of a clear coat with the waviness sprayed lacquer dries with
// (carPaint): `n` leaning by the slopes of two noises over the mesh's own
// place `local` (m), 6 cm and 14 mm across, each gone where a pixel, `footprint`
// across it (m), no longer shows it. The slopes are taken as they are in the
// mesh's own axes: they only have to differ from place to place.
fn coat_peel(n: vec3<f32>, local: vec3<f32>, footprint: f32) -> vec3<f32> {
  let paint = bitcast<f32>(material.stamp.z);
  if (paint <= 0.0) { return n; }
  let wide = 1.0 - smoothstep(0.01, 0.03, footprint);
  let fine = 1.0 - smoothstep(0.0025, 0.007, footprint);
  if (wide <= 0.0) { return n; }
  var lean = 0.006 * wide * grad_noise3_deriv(local / 0.06, 0x51u).yzw;
  if (fine > 0.0) { lean += 0.009 * fine * grad_noise3_deriv(local / 0.014, 0x9du).yzw; }
  return normalize(n + paint * lean);
}

// How much of the light a blended or transmissive caster (mode 2048, its
// shadow alpha-hashed: shadow_pass.wgsl `shadow_hashed`) keeps out where
// its alpha is `alpha` and the light meets its surface at `facing` (the
// cosine): its alpha less what its transmission lets through two faces at
// that angle (Schlick, F0 0.04), and through a solid body (mode 4096: a
// thickness) only as much as its curved face does not bend out of its
// shadow (the cosine again: a glass ball's shadow dark at its rim, light
// at its middle).
fn material_shadow_coverage(alpha: f32, facing: f32) -> f32 {
  let mode = u32(material.flags.w);
  let c = clamp(facing, 0.0, 1.0);
  var kept = 1.0 - (0.04 + 0.96 * pow(1.0 - c, 5.0));
  if ((mode & 4096u) != 0u) { kept *= c; }
  return alpha * (1.0 - material.variation.w * kept * kept);
}

// Only a double-sided material reverses its shading normal on the back
// of a triangle. A smooth normal can point past the silhouette without
// changing which side of the triangle is drawn (mode 32: single-sided).
fn material_face(front: f32) -> f32 {
  return select(front, 1.0, (u32(material.flags.w) & 32u) != 0u);
}

fn leaf_cutout() -> bool {
  return material.emissive.w >= 0.0 && leaf_lit();
}

// Whether light passes through the surface, a leaf's, cut or solid.
fn leaf_lit() -> bool {
  return material.coat.z > 0.0 && (u32(material.flags.w) & 4u) == 0u;
}

// Imported masked leaves opt in only with real multisampling. At one
// sample keep the prepass cutoff, including for equal-depth shading.
fn uses_coverage(samples: f32) -> bool {
  return material.emissive.w >= 0.0 && ((u32(material.flags.w) & 16u) != 0u || (samples > 1.0 && leaf_cutout()));
}

// The cook raises the last covered texel to eight alpha bytes over the
// cutoff (texture.rs COVERAGE_MARGIN). Keep that texel fully covered:
// a pixel-wide ramp here punched sky through overlapping needle cards
// because hardware A2C selects the same samples on every layer.
fn cutout_coverage(alpha: f32, slope: f32, samples: f32) -> f32 {
  let cut = material.emissive.w;
  var width = max(slope, 1e-4);
  if (samples > 1.0 && leaf_cutout()) {
    width = max(1e-4, 2.0 * min(8.0 / 255.0, min(cut, 1.0 - cut)));
  }
  return clamp((alpha - cut) / width + 0.5, 0.0, 1.0);
}

// A leaf can share a pixel with several other depth layers. Mark it for
// TAA without spending another attachment: subtracting 2^24 preserves
// all 24 integer bits (SSR reads modulo 65536, paint reads the next byte).
// Adding it marks a surface whose colour moves by itself (`moving`,
// hooks.rs `colour_moves`), at the cost of the gloss's last bit. (A gloss of
// 255 would carry over: the materials keep roughness at 0.04 or more. Below
// that, take the low byte even before adding.)
fn prepass_material(packed: f32, moving: bool) -> f32 {
  if (leaf_cutout()) { return packed - 16777216.0; }
  return select(packed, packed + 16777216.0, moving);
}

// The texture slots' uv transforms (KHR_texture_transform, three.js
// Texture.offset/repeat/rotation): StandardMaterial::uv_transforms' order.
const UV_MAP: u32 = 0u;
const UV_METALNESS: u32 = 1u;  // metalness and roughness, and a physical material's packed maps
const UV_NORMAL: u32 = 2u;
const UV_EMISSIVE: u32 = 3u;
const UV_AO: u32 = 4u;

// `uv` as texture slot `slot` samples it.
fn material_uv(slot: u32, uv: vec2<f32>) -> vec2<f32> {
  let m = material.uv[slot * 2u];
  let t = material.uv[slot * 2u + 1u];
  return vec2<f32>(m.x * uv.x + m.y * uv.y, m.z * uv.x + m.w * uv.y) + t.xy;
}

// Autumn replaces the material and vertex colour, not their opacity.
fn season_mix(own: vec4<f32>, season: vec4<f32>) -> vec4<f32> {
  if (season.a <= 0.0) { return own; }
  return vec4<f32>(mix(own.rgb, season.rgb, season.a), own.a);
}
