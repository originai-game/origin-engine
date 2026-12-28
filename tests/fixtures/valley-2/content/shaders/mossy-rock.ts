import { file } from "@origingame/engine/author";

// River stone: each its own grey, moss over what looks up and stays shaded, lichen in pale crusts.
export default file.shader({
  params: [
    { kind: "float", name: "moss", default: 0.6 },
    { kind: "float", name: "lichen", default: 0.3 },
    { kind: "color", name: "green", default: [0.05, 0.082, 0.016] },
  ],
  code: `
fn cushions(h: Hook, p: Params) -> f32 {
  let at = h.world + h.origin;
  let broad = value_noise3(at * 1.7, 3u);
  let fine = value_noise3(at * 9.0, 5u) * 0.6 + value_noise3(at * 31.0, 7u) * 0.4;
  let up = h.normal.y + (broad - 0.5) * 0.9 + (fine - 0.5) * 0.85;
  return smoothstep(1.02 - p.moss, 1.55 - p.moss, up);
}
fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let at = h.world + h.origin;
  let tone = 0.68 + 0.6 * value_noise3(at * 0.55, 11u);
  let warm = value_noise3(at * 0.8, 13u);
  var rgb = c.rgb * tone * mix(vec3<f32>(0.94, 0.98, 1.05), vec3<f32>(1.1, 1.0, 0.86), warm);
  let spots = smoothstep(0.63, 0.72, value_noise3(at * 13.0, 17u) * 0.65 + value_noise3(at * 41.0, 19u) * 0.35);
  rgb = mix(rgb, vec3<f32>(0.34, 0.35, 0.29), spots * p.lichen);
  let m = cushions(h, p);
  let leaf = 0.55 + 0.9 * value_noise3(at * 70.0, 23u) * value_noise3(at * 23.0, 29u) * 1.6;
  let green = mix(p.green, p.green * vec3<f32>(1.75, 1.3, 0.8), value_noise3(at * 2.6, 31u));
  return vec4<f32>(mix(rgb, green * leaf, m), c.a);
}
fn surface_roughness(h: Hook, p: Params, r: f32) -> f32 {
  return mix(r, 0.97, cushions(h, p));
}`,
});
