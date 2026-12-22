struct SnowCaster {
  @builtin(position) clip: vec4f,
  @location(0) lift: f32,
};

@vertex
fn vs_shadow(@location(0) point: vec4f) -> SnowCaster {
  return SnowCaster(shadow_clip(vec4f(point.xyz, 1.0)), point.w);
}

// Snow thinner than this casts no shadow of its own (m): at its edge it lies on
// the surface whose dusting carries on beside it, and shadowed that in teeth.
const SNOW_CASTS: f32 = 0.012;

@fragment
fn fs_shadow(in: SnowCaster) {
  shadow_cut(in.lift <= SNOW_CASTS);
}
