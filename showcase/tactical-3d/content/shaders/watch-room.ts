import { file } from "@origingame/engine/author";

// The station's glass: every pane has its own 0..1 UV (top left to bottom right) and looks into
// a lit watch room 1.6 m deep, with a strip light under its ceiling and a row of consoles.
export default file.shader({ code: `
fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {
  let room = hook_interior(h, h.uv, vec3<f32>(0.9, 0.9, 1.6));
  let rear = smoothstep(0.97, 1.0, room.z);
  let strip = 1.0 - smoothstep(0.014, 0.028, abs(room.y - 0.3));
  let console = 1.0 - smoothstep(0.05, 0.07, abs(room.y - 0.66));
  let screens = 1.0 - smoothstep(0.28, 0.34, abs(fract(room.x * 3.0) - 0.5));
  let glow = 0.16 + room.z * 0.38 + rear * (0.23 + 2.8 * strip);
  return e * glow + vec3<f32>(0.08, 0.68, 1.0) * e.r * rear * screens * console;
}
` });
