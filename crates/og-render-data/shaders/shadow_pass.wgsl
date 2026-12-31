// The shadow pass's slot (group 0) and what a caster does with it, shared
// by every caster's shader (shadow.wgsl, custom_shadow.wgsl,
// terrain_shadow.wgsl, scatter_shadow.wgsl, impostor_shadow.wgsl,
// crowd_card_shadow.wgsl, meshlet_shadow.wgsl, cover_blades_shadow.wgsl). A
// shadow pass writes depth alone into the shadow atlas (shading/
// shadow_atlas.rs): a caster projects with `shadow_clip` (or its own
// `mul_point` of the slot's view and projection), and only a caster that
// cuts texels (alpha-tested, dissolving, blended or transmissive and so
// alpha-hashed by `shadow_hashed`, a card standing for a surface off its
// plane) has a fragment stage, which discards with `shadow_cut`
// and, for a card, writes the depth of the surface it stands for
// (`shadow_card_depth`). The slot is a cascade's view, the weather
// occlusion map's, a spot light's, a cube face's or a rect light's.
// Selected with a dynamic offset.
struct ShadowPass {
  view_proj: mat4x4<f32>,
  light: vec4<f32>,       // xyz: the local light's position, w: its range (0: the sun or a map)
  time: vec4<f32>,        // x: the scene clock in seconds (the hooks' h.time), yzw: the scene's origin (h.origin)
  params: vec4<f32>,      // x: caster slope bias, y: dither turn (turn % 64), z: 1 where foliage stands at rest (shadow_at_rest), w: 1 under a toon style
  foliage_wind: array<vec4f, 8>, // current deformation only; FoliageWind
};
@group(0) @binding(0) var<uniform> shadow_pass: ShadowPass;

fn shadow_dither_turn() -> u32 {
  return u32(shadow_pass.params.y);
}

// Whether the pass draws its foliage at rest, whatever the wind: the
// weather occlusion map and the ground's height map, kept over many frames.
fn shadow_at_rest() -> bool {
  return shadow_pass.params.z > 0.0;
}

// A caster draws no motion: `previous_shader_params()` (hooks.rs) reads the current parameters (frame.wgsl's
// `params_moved` in the modules that draw motion).
fn params_moved(stamp: u32) -> bool {
  return false;
}

// A caster reads its maps at the shadow map's own gradients (frame.wgsl's `texture_grad_scale` in the modules that
// draw the camera's view).
fn texture_grad_scale() -> f32 {
  return 1.0;
}

// The clip position of a world point in this pass.
fn shadow_clip(world: vec4<f32>) -> vec4<f32> {
  return shadow_pass.view_proj * world;
}

// A caster's texel that casts no shadow: the single discard of its
// fragment stage.
fn shadow_cut(cut: bool) {
  if (cut) { discard; }
}

// Material masks use their authored cutoff; baked coverage maps use half coverage.
fn shadow_alpha_cut(alpha: f32, cutoff: f32) -> bool {
  return cutoff >= 0.0 && alpha < cutoff;
}

const BAKED_CUTOFF = 0.5;

// The direction from a caster's point `world` towards the pass's light: a
// local light's position, else (the sun, the maps) against its view's
// depth.
fn shadow_toward_light(world: vec3<f32>) -> vec3<f32> {
  if (shadow_pass.light.w > 0.0) { return normalize(shadow_pass.light.xyz - world); }
  let m = shadow_pass.view_proj;
  return -normalize(vec3<f32>(m[0].z, m[1].z, m[2].z));
}

// A blended or transmissive caster's texel the shadow leaves out where it
// keeps only `coverage` of the light (Wyman and McGuire, "Hashed Alpha
// Testing", 2017): kept where `coverage` reaches a threshold hashed from
// its object-space position `local` on a lattice of about a texel's
// pitch, so the threshold sticks to the caster as the view moves, the two
// octaves round that pitch blended with the CDF of their sum kept
// uniform. The threshold turns by the golden ratio with the frame's
// dither turn, so under TAA the receivers' history averages the texels
// into a shadow of that density, with no texture of its own. A toon style
// draws a shadow or none, and its bands would make spots of the threshold:
// there what lets most of the light through casts none. Derivatives first:
// call it in uniform control flow.
fn shadow_hashed(local: vec3<f32>, coverage: f32) -> bool {
  let pitch = max(length(dpdx(local)), length(dpdy(local)));
  let scale = log2(1.0 / max(pitch, 1e-9));
  let lo = floor(exp2(floor(scale)) * local);
  let hi = floor(exp2(ceil(scale)) * local);
  let a = lattice3(vec3<i32>(lo), 0x5eedu);
  let b = lattice3(vec3<i32>(hi), 0x5eedu);
  let t = fract(scale);
  let x = mix(a, b, t);
  let m = clamp(min(t, 1.0 - t), 1e-6, 0.5);
  var h = (x - 0.5 * m) / (1.0 - m);
  if (x < m) {
    h = x * x / (2.0 * m * (1.0 - m));
  } else if (x > 1.0 - m) {
    h = 1.0 - (1.0 - x) * (1.0 - x) / (2.0 * m * (1.0 - m));
  }
  let turned = fract(clamp(h, 1e-6, 1.0) + 0.618034 * f32(shadow_dither_turn()));
  let threshold = select(turned, 0.5, shadow_pass.params.w > 0.5);
  return coverage < max(threshold, 1e-6);
}

// The depth a card's fragment writes for the surface it stands for, `flat`
// (that point through the pass's view and projection).
fn shadow_card_depth(flat: vec4<f32>) -> f32 {
  let z = flat.z / flat.w;
  return clamp(z + shadow_pass.params.x * max(abs(dpdx(z)), abs(dpdy(z))), 0.0, 1.0);
}
