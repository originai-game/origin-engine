/// The most irradiance regions (baked or live boxes of probes) a frame
/// draws.
pub const IRRADIANCE_REGIONS: usize = 8;

/// The WGSL of the lightmap's hook over the field's light, placed after
/// lighting.wgsl in the lit shaders.
pub fn ambient_wgsl() -> &'static str {
    AMBIENT_WGSL
}

const AMBIENT_WGSL: &str = r#"
// The baked lightmap texel of this fragment (fs_lightmap sets it through
// lightmap_texel; a: 1), irradiance over π.
var<private> baked_lightmap: vec4<f32>;
// The direction its light arrives from (xyz: world space, length 0 to 1,
// og-bake's `lightmap`), and w what weighs it along the normal it was baked
// for ([`lightmap_lean`]).
var<private> baked_direction: vec4<f32>;

// How much of a lightmap texel's irradiance a surface turned to `n` takes,
// before the rebalance: a half-Lambert lobe about the light's mean
// direction `d` (Unity's and Enlighten's directional lightmaps), widened
// by how spread that light is (|d| < 1). A lightmap was baked along the
// surface's interpolated normal: the lobe there (`baked_direction.w`)
// divides it, so a flat surface takes the bake unchanged and only a
// normal map's bumps move it, lighter towards where the light comes from
// and darker away.
fn lightmap_lean(d: vec3<f32>, n: vec3<f32>) -> f32 {
  return max(0.5 + 0.5 * dot(d, n), 0.05);
}

// The baked irradiance over π along `n` (lightmap_lean).
fn lightmap_along(n: vec3<f32>) -> vec3<f32> {
  return baked_lightmap.rgb * (lightmap_lean(baked_direction.xyz, n) / baked_direction.w);
}

// The diffuse light of a lit fragment along `n`, irradiance over π: its
// baked lightmap where it has one, else `field` (the irradiance field's
// light there: frame.wgsl `ambient_light_from`).
fn ambient_irradiance(field: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
  if (baked_lightmap.a > 0.5) { return lightmap_along(n); }
  return field;
}
"#;
