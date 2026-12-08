// The view depth under the bodies of water in a frame without a depth prepass (systems/water/under_depth.rs): the main
// pass's depth of what it drew before the water, read back as each pixel's view depth (metres along the view's
// forward axis; SKY_VIEW_DEPTH where it drew nothing) into `under-depth`, which the surface reads as the prepass's.
// under_depth.rs prepends `scene_depth_at` for a single-sampled or a multisampled depth (its nearest sample).

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
  let z = scene_depth_at(vec2<i32>(p.xy));
  if (z <= 0.0) { return vec4<f32>(SKY_VIEW_DEPTH, 0.0, 0.0, 1.0); }
  let uv = p.xy / vec2<f32>(textureDimensions(scene_depth));
  let ndc = (uv * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
  // Reverse-Z: the pixel's ray from its near point (z 1), at t along it clip z = 1 / near.w + t along.z and
  // clip w = 1 / near.w + t along.w, so the window depth z is reached at t = (z - 1) / (near.w (along.z - z along.w)).
  let near = frame.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
  let dir = pixel_ray(ndc);
  let along = frame.view_proj * vec4<f32>(dir, 0.0);
  let t = (z - 1.0) / (near.w * (along.z - z * along.w));
  let depth = dot(near.xyz / near.w - frame.view_pos.xyz, frame.view_forward.xyz) + t * dot(dir, frame.view_forward.xyz);
  return vec4<f32>(depth, 0.0, 0.0, 1.0);
}
