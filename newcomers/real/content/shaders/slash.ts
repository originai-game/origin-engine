import { file } from "@origingame/engine/author";

// The wake of a blade on a ring: u 0 is where the blade has got to, 1 where it came from; the ring's
// `band` line is v 0.5, so with band 1 the edge is there and the wake runs in from it to v 1.
// A white-hot edge, scratches of light behind it, eaten away from the tail to the head.
export default file.shader({
  params: [{ kind: "color", name: "edge", default: [20, 13, 7] }, { kind: "color", name: "body", default: [4.2, 1.15, 0.14] }],
  code: `
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let life = effect_life();
  let v = clamp(h.uv.y * 2.0 - 1.0, 0.0, 1.0);
  let s = hook_texel(vec2<f32>(h.uv.x * 0.6 + life * 0.25, v * 0.45)).r;
  let left = 1.0 - smoothstep(0.12, 1.0, life);
  let tail = 1.0 - smoothstep(left * 1.25 - 0.45, left * 1.25, h.uv.x + (s - 0.5) * 0.35);
  let edge = 1.0 - smoothstep(0.05, 0.16, v + 0.1 * h.uv.x);
  let deep = pow(1.0 - v, 1.5) * smoothstep(0.42, 0.95, s + 0.38 * (1.0 - v));
  let a = clamp((edge + 0.7 * deep) * tail, 0.0, 1.0);
  return vec4<f32>(mix(p.body, p.edge, clamp(edge + deep * deep * 0.35, 0.0, 1.0)), a);
}
`,
});
