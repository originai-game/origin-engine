// What walls keep out of the dust and sand the wind blows along
// (media/weather/shelter.rs). After frame.wgsl.

// What gets in through every crack.
const DUST_INSIDE: f32 = 0.15;

// The share of what the wind blows along that reaches `p`: 1 in the open,
// little where something stands both over it and upwind of it. Both maps
// lie round the eye, and what is near their edges counts for less, so that
// neither a snap of theirs nor walking up to a house clears it at once.
fn blown_in(p: vec3f) -> f32 {
  let lee = frame.weather_lee;
  if (lee.x < 0.5) { return 1.0; }
  let off = abs((frame.weather_lee_view * vec4f(p - frame.view_pos.xyz, 0.0)).xyz) * vec3f(1.0, 1.0, lee.z);
  let near = lee.y * min(shelter_weight(p), 1.0 - smoothstep(0.6, 0.82, max(off.x, max(off.y, off.z))));
  if (near <= 0.0) { return 1.0; }
  let roofed = 1.0 - unhidden(frame.weather_view_proj, frame.weather_shelter, p);
  if (roofed <= 0.0) { return 1.0; }
  let walled = 1.0 - unhidden(frame.weather_lee_view, lee, p);
  return 1.0 - (1.0 - DUST_INSIDE) * near * roofed * walled;
}

// Whether nothing lies before `p` along a weather map's view: one
// comparison (`map` its row in the frame: x its layer + 1, w its bias).
fn unhidden(view: mat4x4f, map: vec4f, p: vec3f) -> f32 {
  let at = (view * vec4f(p, 1.0)).xyz;
  return textureSampleCompareLevel(shadow_atlas, shadow_compare, at.xy * vec2f(0.5, -0.5) + 0.5, u32(map.x) - 1u, at.z - map.w);
}
