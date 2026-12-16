// The froxel light grid (froxel_light.rs) as the effects read it, after frame.wgsl: what a medium of unit albedo
// takes at a point of the main camera's view. The grid is the effect group's binding 8, read with the frame
// group's `ibl_sampler`.

@group(3) @binding(8) var fx_light_grid: texture_3d<f32>;

// The light at `p` (frame coordinates; `frag` its pixel in the frame's full size): rgb the mean radiance of the
// light arriving from every side and of the local lights through their shadows and cookies, which a medium of unit
// albedo scatters evenly each way; a the sun's visibility (its cascades × the clouds' shadow), which times
// `sun_radiance_at(p)` and the medium's phase is the sun's light it scatters. Averaged over a froxel and blended
// over frames. a < 0 (rgb 0) where the grid holds nothing: none this frame, behind the eye, past
// `frame.vol_light.x` of view depth, outside the frame.
fn froxel_light(p: vec3<f32>, frag: vec2<f32>) -> vec4<f32> {
  let grid = frame.vol_light;
  let d = dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
  let uv = frag * grid.zw;
  if (grid.x <= 0.0 || d <= 0.0 || d >= grid.x || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
    return vec4<f32>(0.0, 0.0, 0.0, -1.0);
  }
  // A froxel's slice spans view depths reach × f² over its share of f.
  let v = textureSampleLevel(fx_light_grid, ibl_sampler, vec3<f32>(uv, sqrt(d / grid.x)), 0.0);
  return vec4<f32>(unexposed(v.rgb), v.a);
}
