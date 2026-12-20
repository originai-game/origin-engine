struct SnowCaster {
  @builtin(position) clip: vec4f,
  @location(0) lift: f32,
};

@vertex
fn vs_shadow(@location(0) point: vec4f) -> SnowCaster {
  return SnowCaster(shadow_clip(vec4f(point.xyz, 1.0)), point.w);
}

@fragment
fn fs_shadow(in: SnowCaster) {
  shadow_cut(in.lift <= 0.0);
}
