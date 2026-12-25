import { file } from "@origingame/engine/author";

// Glows where it comes near the scene behind it, over a faint body.
export default file.shader({
  params: [{ name: "hot", kind: "vec3", default: [0.5, 1.6, 4] }, { name: "reach", kind: "float", default: 0.25 }],
  code: "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { let near = 1.0 - smoothstep(0.0, p.reach, effect_gap()); return vec4<f32>(p.hot * (0.35 + 3.0 * near), c.a * (0.12 + 0.88 * near)); }",
});
