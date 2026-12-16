import { file } from "@origingame/engine/author";

// Procedural triplanar panel seams, concrete weathering, and arctic frost
// accumulation for the unwrapped command bunker hull (armorSteel + concrete).
export default file.shader({
  code: `
fn bunker_hash(p: vec2<f32>) -> f32 {
  let h = dot(p, vec2<f32>(127.1, 311.7));
  return fract(sin(h) * 43758.5453);
}

fn bunker_noise(p: vec2<f32>) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  let a = bunker_hash(i);
  let b = bunker_hash(i + vec2<f32>(1.0, 0.0));
  let c = bunker_hash(i + vec2<f32>(0.0, 1.0));
  let d = bunker_hash(i + vec2<f32>(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let an = abs(h.normal);
  let uv = select(
    select(h.local.xy, h.local.zy, an.x > an.z),
    h.local.xz,
    an.y > 0.65
  );
  let cell = floor(vec2<f32>(uv.x / 1.35, uv.y / 1.05));
  let fuv = fract(vec2<f32>(uv.x / 1.35, uv.y / 1.05));
  let edge_x = min(fuv.x, 1.0 - fuv.x);
  let edge_y = min(fuv.y, 1.0 - fuv.y);
  let seam = 1.0 - smoothstep(0.012, 0.032, min(edge_x, edge_y));
  let panel_var = (bunker_hash(cell) - 0.5) * 0.14;
  let grain = (bunker_noise(uv * 3.8) - 0.5) * 0.12 + (bunker_noise(uv * 14.0) - 0.5) * 0.06;
  var col = c.rgb * (1.0 + panel_var + grain) * (1.0 - seam * 0.22);

  // Subtle frost buildup on upward faces and snow grime near the pad contact edge.
  let top_frost = smoothstep(0.55, 0.92, h.normal.y) * (0.45 + 0.55 * bunker_noise(uv * 1.9));
  let base_snow = smoothstep(0.72, 0.0, h.local.y) * (0.28 + 0.35 * bunker_noise(uv * 2.4));
  let frost = clamp(top_frost * 0.55 + base_snow * 0.38, 0.0, 0.72);
  col = mix(col, vec3<f32>(0.76, 0.85, 0.95), frost);
  return vec4<f32>(col, c.a);
}

fn surface_roughness(h: Hook, p: Params, r: f32) -> f32 {
  let an = abs(h.normal);
  let uv = select(
    select(h.local.xy, h.local.zy, an.x > an.z),
    h.local.xz,
    an.y > 0.65
  );
  let g = bunker_noise(uv * 5.2);
  let frost = smoothstep(0.55, 0.92, h.normal.y) * 0.18;
  return clamp(r + (g - 0.5) * 0.22 + frost, 0.18, 0.98);
}
`,
});
