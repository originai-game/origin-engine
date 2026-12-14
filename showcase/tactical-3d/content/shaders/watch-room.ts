import { file } from "@origingame/engine/author";

// The unwrapped bunker has no UVs. Its five tower panes share one room,
// and each bank beside the gate looks into a separate watch station.
export default file.shader({ code: `
fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {
  let tower = h.local.y > 4.9 && h.local.y < 5.46;
  let bay = h.local.y > 1.77 && h.local.y < 2.73 && abs(h.local.x) > 1.54;
  if (!(tower || bay) || h.normal.z < 0.9) { return e; }
  let centre = select(vec2<f32>(sign(h.local.x) * 2.85, 2.25), vec2<f32>(-1.9, 5.18), tower);
  let size = select(vec3<f32>(2.8, 1.8, 1.6), vec3<f32>(3.9, 1.6, 1.35), tower);
  let window = (h.local.xy - centre) * vec2<f32>(1.0, -1.0) / size.xy + 0.5;
  let room = hook_interior(h, window, size);
  let rear = smoothstep(0.97, 1.0, room.z);
  let strip = 1.0 - smoothstep(0.014, 0.028, abs(room.y - 0.34));
  let console = 1.0 - smoothstep(0.04, 0.05, abs(room.y - 0.58));
  let screens = 1.0 - smoothstep(0.28, 0.34, abs(fract(room.x * 7.0) - 0.5));
  let glow = 0.16 + room.z * 0.38 + rear * (0.23 + 2.8 * strip);
  return e * glow + vec3<f32>(0.08, 0.68, 1.0) * e.r * rear * screens * console;
}
` });
