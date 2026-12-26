import { file } from "@origingame/engine/author";

// Rock hot enough to glow, laid over the shape it is drawn with (its u runs
// from root to tip). custom[0]: how far along u the heat has run, 0 to 1.
// custom[1]: how hot it is, 0 cold to 1 white. Veins stay hot the longest.
export default file.shader({
  params: [
    // How much hotter the root is than the tip.
    { kind: "float", name: "root", default: 0.6 },
    // Veins to a metre.
    { kind: "float", name: "grain", default: 1.6 },
    // Heat between the veins, 0 to 1.
    { kind: "float", name: "body", default: 0.25 },
    // 1 on a crack: hot along its middle, its broken edges crusted over.
    { kind: "float", name: "seam", default: 0 },
  ],
  code: `
fn heat_color(t: f32) -> vec3<f32> {
  let x = clamp(t, 0.0, 1.0);
  let dark = vec3<f32>(0.35, 0.016, 0.002);
  let orange = vec3<f32>(2.0, 0.27, 0.018);
  let white = vec3<f32>(6.5, 2.7, 0.6);
  return mix(mix(dark, orange, smoothstep(0.08, 0.5, x)), white, smoothstep(0.55, 1.0, x)) * smoothstep(0.0, 0.14, x);
}

fn ridge(at: vec3<f32>, seed: u32) -> f32 {
  return 1.0 - abs(value_noise3(at, seed) * 2.0 - 1.0);
}

fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let run = effect_custom1().x;
  let heat = effect_custom1().y;
  let u = h.local.x;
  let at = (h.world + h.origin) * p.grain;
  let bend = value_noise3(at * 0.7, 5u) * 1.4;
  let wide = ridge(at + bend, 11u);
  let fine = ridge(at * 2.7 + bend, 23u);
  let vein = max(smoothstep(0.78, 0.98, wide), 0.45 * smoothstep(0.86, 0.99, fine) * smoothstep(0.55, 0.85, wide));
  let along = mix(1.0, pow(1.0 - u, 1.5), p.root);
  // The front of the heat is the hottest of it.
  let front = (1.0 - smoothstep(0.0, 0.12, run - u)) * step(run, 0.999);
  // Some of it has crusted over already.
  let live = mix(0.35, 1.15, smoothstep(0.3, 0.7, value_noise3(at * 0.55, 41u)));
  let t = heat * along * live * (p.body + (1.0 - p.body) * vein) + front * heat;
  let shown = step(u, run);
  let across = 1.0 - abs(fract(h.local.y) * 2.0 - 1.0);
  let crust = 0.55 * value_noise3(at * 4.0, 31u) + 0.35 * value_noise3(at * 11.0, 37u);
  let core = smoothstep(0.0, 0.5, across - crust * 0.75);
  let q = t * mix(1.0, core, p.seam);
  let rgb = heat_color(q);
  return vec4<f32>(rgb * c.rgb, c.a * shown * smoothstep(0.01, 0.12, q));
}
`,
});
