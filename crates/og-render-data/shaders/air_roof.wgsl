// How much of the sky a roof hides from a view's eye and how bright the day stands over that roof (roof.rs), after the
// frame group's text: one fragment, drawn with the view's own group. The first is copied into its frame uniform
// (`frame.vol_light.y`), where its air is marched (aerial.wgsl `air_under_roof`).

@vertex
fn vs_air_roof(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

// x: by the irradiance field at the eye; none where it does not reach. y: the log2 luminance of a level grey card (18%)
// out in the open, under the sky and the sun or the moon: what a window shows (exposure.wgsl `glare`).
@fragment
fn fs_air_roof() -> @location(0) vec4<f32> {
  if (!OG_GI || probe_data.v[GI_HEADER_AT].x < 0.5) { return vec4<f32>(0.0); }
  let s = gi_gather(frame.view_pos.xyz, vec3<f32>(0.0), vec3<f32>(0.0), 0.0, true);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let day = sky_irradiance(up) * frame.params.x
    + sun_radiance_at(frame.view_pos.xyz) * (max(normalize(frame.light_dir.xyz).y, 0.0) / PI);
  return vec4<f32>(s.w * (1.0 - gi_open_sky(s)), log2(max(0.18 * dot(day, LUMA), 1e-12)), 0.0, 0.0);
}
