// Use the longest transformed axis for both projected error and culling.
fn scatter_extent(x: vec3f, y: vec3f, z: vec3f) -> f32 {
  return sqrt(max(dot(x, x), max(dot(y, y), dot(z, z))));
}

// A copy shrinks over its own half of the fade. Hash its terrain-relative
// position so moving the terrain never changes which copies disappear.
fn scatter_size(d: f32, start: f32, end: f32, at: vec2f) -> f32 {
  if (d > end) { return 0.0; }
  if (d <= start || end <= start) { return 1.0; }
  let f = 1.0 - smoothstep(start, end, d);
  let own = hash_to_unit(hash_lowbias(bitcast<u32>(at.x) ^ hash_lowbias(bitcast<u32>(at.y))));
  return clamp(2.0 * f - own, 0.0, 1.0);
}

// Brightness and warmth stay attached to the terrain as it moves.
fn scatter_tone(at: vec2f) -> vec2f {
  let h = hash_lowbias(bitcast<u32>(at.x) ^ hash_lowbias(bitcast<u32>(at.y) ^ 0x68e31da4u));
  return vec2f(hash_to_unit(h), hash_to_unit(hash_lowbias(h))) * 2.0 - 1.0;
}

fn scatter_lean(base: vec3f, tall: f32, sway: f32, recovery: f32, wind: WindField, grid: vec4f, previous: bool) -> vec2f {
  let lean = wind_lean(scatter_wind_tex, wind, base.xz, previous, true);
  let tr = vegetation_trample(scatter_trample_tex, grid, base, tall, recovery, previous);
  return lean * sway * (1.0 - clamp(tr.z, 0.0, 1.0)) + tr.xy * 1.2;
}
