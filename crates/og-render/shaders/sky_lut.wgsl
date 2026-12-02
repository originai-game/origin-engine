// Hillaire (EGSR 2020 §5.3) Sky-View LUT compute shader (`media/sky_lut.rs`):
// precomputes the 32-step spherical physical atmosphere scattering (sun + moon) of the air alone (no ground term)
// into a 192x108 rgba16float lookup texture with non-linear horizon-focused
// elevation mapping continuous through the ground/sky horizon, including the
// bilinear footprint straddling it (Hillaire's Sky-View parameterization).
//
// Prepended by `common.wgsl` and `sky_scatter.wgsl` (with `SCATTER` rewritten
// to `lut.scatter`).

struct SkyLutParams {
  scatter: array<vec4<f32>, 38>,
  // xyz: unit sun direction, w: viewer altitude h0 (km)
  sun_dir: vec4<f32>,
  // rgb: sun light above air (at illuminance 1)
  sun_light: vec4<f32>,
  // xyz: unit moon direction, w: moon enabled (> 0.5)
  moon_dir: vec4<f32>,
  // rgb: moon light above air
  moon_light: vec4<f32>,
};

@group(0) @binding(0) var<uniform> lut: SkyLutParams;
@group(0) @binding(1) var sky_lut_out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn cs_sky_lut(@builtin(global_invocation_id) id: vec3<u32>) {
  let dims = textureDimensions(sky_lut_out);
  if (id.x >= dims.x || id.y >= dims.y) { return; }

  let bottom = lut.scatter[3].x;
  let h0 = max(lut.sun_dir.w, 0.001);
  let horizon = -atan2(sqrt(h0 * (2.0 * bottom + h0)), bottom);

  // Periodic azimuth with duplicated endpoints (id.x = 0 and dims.x - 1 both
  // map to +-PI) so ClampToEdge filtering never introduces an azimuth seam.
  let phi = (f32(id.x) / f32(max(dims.x - 1u, 1u))) * (2.0 * PI) - PI;

  // Pixel centres span [-1, 1]. The horizon is the boundary between the two
  // middle rows, not a skipped row or an angular gap. The inverse lookup uses
  // this same continuous coordinate so the hardware filters across the limb.
  let adj = 2.0 * f32(id.y) / f32(max(dims.y - 1u, 1u)) - 1.0;
  let extent = select(-0.5 * PI - horizon, 0.5 * PI - horizon, adj >= 0.0);
  let beta = horizon + extent * adj * adj;

  let cb = cos(beta);
  let d = normalize(vec3<f32>(cb * cos(phi), sin(beta), cb * sin(phi)));
  let sun = normalize(lut.sun_dir.xyz);
  let moon = select(sun, normalize(lut.moon_dir.xyz), lut.moon_dir.w > 0.5);
  let moon_light = select(vec3<f32>(0.0), lut.moon_light.rgb, lut.moon_dir.w > 0.5);

  // The air alone, its ground left out: under the horizon the sky pass lights the ground per pixel
  // (sky.wgsl `sky_ground`), as the world's ground is lit under the clouds.
  let rad = physical_sky_lit(d, sun, lut.sun_light.rgb, moon, moon_light, vec4<f32>(0.0), h0, 32u);
  // In the sky's stored scale (sky_clear.rs `stored_scale`), its inverse square root in the alpha: sky.wgsl
  // `sky_view_lut_sample` multiplies by it twice.
  let scale = lut.sun_light.w;
  textureStore(
    sky_lut_out,
    vec2<i32>(id.xy),
    vec4<f32>(clamp(rad * scale, vec3<f32>(0.0), vec3<f32>(65504.0)), inverseSqrt(scale)),
  );
}
