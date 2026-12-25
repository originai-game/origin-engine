import { file } from "@origingame/engine/author";

// Reads base/textures/blast: soot the scene lights, and the fire that shows through its gaps. It
// cools over the particle's life from white-yellow to deep red to nothing, each puff at its own pace.
export default file.shader({
  params: [{ kind: "color", name: "soot", default: [0.11, 0.098, 0.09] }, { kind: "float", name: "heat", default: 1 }, { kind: "float", name: "cool", default: 0.62 }],
  code: `
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let s = hook_texel(h.uv);
  return vec4<f32>(p.soot * (0.25 + 2.2 * s.r * s.r), c.a);
}
fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {
  let s = hook_texel(h.uv);
  let life = effect_life();
  let left = 1.0 - smoothstep(0.0, 1.0, life / (p.cool * mix(0.75, 1.2, effect_random())));
  let first = 1.0 - smoothstep(0.0, 0.1, life);
  let t = clamp(s.g * mix(0.35, 1.0, left) + first * 0.45 * s.r, 0.0, 1.0);
  let red = vec3<f32>(1.5, 0.13, 0.002) * smoothstep(0.05, 0.4, t);
  let orange = vec3<f32>(5.5, 1.35, 0.04) * smoothstep(0.3, 0.75, t) * smoothstep(0.05, 0.6, left);
  let core = vec3<f32>(9.0, 5.6, 1.2) * smoothstep(0.72, 1.0, t) * smoothstep(0.35, 0.9, left);
  let bounce = vec3<f32>(0.55, 0.06, 0.002) * s.b * s.r;
  return (red + orange + core + bounce) * p.heat * smoothstep(0.0, 0.12, left);
}
`,
});
