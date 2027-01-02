// How much of the sky a roof hides from a view's eye (roof.rs), after the frame group's text: one fragment, drawn with
// the view's own group and copied into its frame uniform (`frame.vol_light.y`), where its air is marched
// (aerial.wgsl `air_under_roof`).

@vertex
fn vs_air_roof(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

// By the irradiance field at the eye; none where it does not reach.
@fragment
fn fs_air_roof() -> @location(0) vec4<f32> {
  if (!OG_GI || probe_data.v[GI_HEADER_AT].x < 0.5) { return vec4<f32>(0.0); }
  let s = gi_gather(frame.view_pos.xyz, vec3<f32>(0.0), vec3<f32>(0.0), 0.0, true);
  return vec4<f32>(s.w * (1.0 - gi_open_sky(s)), 0.0, 0.0, 0.0);
}
