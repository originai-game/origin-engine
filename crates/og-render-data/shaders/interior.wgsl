// Trace from the window into a unit box. The horizontal normal follows each
// wall of a rotated proxy. Project the exit point back into the room photo.
fn hook_interior(h: Hook, uv: vec2<f32>, size: vec3<f32>) -> vec4<f32> {
  let window = fract(uv);
  let n = h.normal.xz / max(length(h.normal.xz), 1e-6);
  let ray = select(h.world - h.eye, hook_parallel_ray, any(hook_parallel_ray != vec3<f32>(0.0)));
  let inward = -dot(ray.xz, n);
  if (inward <= 0.0 || any(size <= vec3<f32>(0.0))) { return vec4<f32>(window, 0.0, 0.0); }
  let d = vec3<f32>(dot(ray.xz, vec2<f32>(n.y, -n.x)), -ray.y, inward) / size;
  let edge = select(window, 1.0 - window, d.xy > vec2<f32>(0.0));
  let back = 1.0 / d.z;
  let speed = abs(d.xy);
  let moving = speed > vec2<f32>(0.0);
  let sides = select(vec2<f32>(back), edge / select(vec2<f32>(1.0), speed, moving), moving);
  let hit = vec3<f32>(window, 0.0) + d * min(back, min(sides.x, sides.y));
  let border = min(window, 1.0 - window) * size.xy;
  return vec4<f32>(0.5 + (hit.xy - 0.5) / (1.0 + hit.z), hit.z, min(border.x, border.y));
}
