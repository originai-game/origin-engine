// The split-sum BRDF table (brdf_table.rs) in probe_data's header from
// BRDF_AT: BRDF_SIDE² nodes over n·v (fastest) and perceptual roughness,
// each 0 to 1, x the GGX lobe's Fresnel scale, y its bias (its directional
// albedo is f0 x + y), z the sheen's directional albedo (sheen.wgsl). Every
// lit pipeline binds probe_data already: the table takes no texture.
const BRDF_AT: u32 = 103u;
const BRDF_SIDE: u32 = 32u;

// The table at `n_dot_v` and `roughness`, bilinear between its nodes.
fn brdf_table(n_dot_v: f32, roughness: f32) -> vec3<f32> {
  let g = clamp(vec2<f32>(finite_or(n_dot_v, 0.0), finite_or(roughness, 0.0)), vec2<f32>(0.0), vec2<f32>(1.0)) * f32(BRDF_SIDE - 1u);
  let i = min(vec2<u32>(floor(g)), vec2<u32>(BRDF_SIDE - 2u));
  let f = g - vec2<f32>(i);
  let at = BRDF_AT + i.y * BRDF_SIDE + i.x;
  let a = probe_data.v[at].xyz;
  let b = probe_data.v[at + 1u].xyz;
  let c = probe_data.v[at + BRDF_SIDE].xyz;
  let d = probe_data.v[at + BRDF_SIDE + 1u].xyz;
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
