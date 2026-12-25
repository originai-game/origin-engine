import { file } from "@origingame/engine/author";

// A projection: fine lines that crawl up, one bright band that sweeps, and rows that drop out now and then.
export default file.shader({ code: `
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let t = h.time;
  let lines = 0.55 + 0.45 * smoothstep(0.2, 0.8, abs(fract(h.world.y * 38.0 - t * 1.5) * 2.0 - 1.0));
  let sweep = smoothstep(0.93, 1.0, fract(h.world.y * 0.45 - t * 0.55));
  let row = value_noise3(vec3<f32>(floor(h.world.y * 14.0), floor(t * 9.0), 3.0), 7u);
  let lost = 1.0 - 0.8 * step(0.86, row);
  return vec4<f32>(c.rgb * (lines + sweep * 2.5) * lost, c.a * lost);
}` });
