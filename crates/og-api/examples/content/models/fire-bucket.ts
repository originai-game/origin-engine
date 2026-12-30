import { file } from "@origingame/engine/author";

// A painted steel bucket with chipped paint, worn edges, grime round its
// fittings and dirt where a hand takes it. Four ways to age an `sdfGeometry`,
// each a few lines that work alone.
const code = `
const GRIP = vec3f(0.0, 0.345, 0.0);
fn pail(p: vec3f) -> f32 {
  let at = vec2f(length(p.xz), p.y);
  let side = sd_segment2(at, vec2f(0.095, 0.003), vec2f(0.14, 0.22)) - 0.002;
  let base = sd_segment2(at, vec2f(0.0, 0.015), vec2f(0.095, 0.015)) - 0.002;
  return join(min(side, base), sd_torus(p - vec3f(0.0, 0.22, 0.0), 0.141, 0.004), 0.003);
}
// What is fitted on: a plate on either side with two rivets, and the handle through it.
fn fittings(p: vec3f) -> f32 {
  let q = turn_z(vec3f(abs(p.x) - 0.138, p.y - 0.19, p.z), -0.2);
  let plate = sd_box(q, vec3f(0.0035, 0.024, 0.017), 0.001);
  let rivet = sd_ellipsoid(vec3f(q.x - 0.0035, abs(q.y) - 0.015, q.z), vec3f(0.003, 0.005, 0.005));
  let arch = max(sd_torus((p - vec3f(0.0, 0.195, 0.0)).xzy, 0.15, 0.0035), 0.19 - p.y);
  let grip = sd_cylinder(turn_z(p - GRIP, 1.5707963), 0.011, 0.045, 0.003);
  return min(min(plate, rivet), min(arch, grip));
}
fn shape(p: vec3f) -> f32 { return min(pail(p), fittings(p)); }

// 4. Texels: half as many a metre for the inside and the underside, the rest for what is left.
fn texels_at(p: vec3f) -> f32 {
  let inside = length(p.xz) < 0.093 + 0.2 * p.y && p.y < 0.215;
  return select(1.0, 0.5, inside);
}

fn paint(p: vec3f, n: vec3f, under: Layer, beneath: Layer) -> Layer {
  let big = fbm3(p, 16.0, 4, 1u);
  let fine = fbm3(p, 170.0, 4, 2u);
  var coat = under;
  coat.color = vec3f(0.42, 0.02, 0.015);

  // 1. Chipped paint: noise has to pass a bar, and an edge lowers it. 0.008: how far from the edge, in metres.
  let chipped = smoothstep(0.0, 0.03, 0.4 * edge_at(p, n, 0.008) + 0.7 * big + 0.5 * fine - 0.33);
  var out = mix_layer(coat, beneath, chipped);

  // 2. Grime round fittings: their own distance, 0.02 m out, its rim broken by noise; and what is in a corner of the shape.
  let near = smoothstep(0.02, 0.0, fittings(p) + 0.02 * big + 0.01 * fine) * step(pail(p), fittings(p));
  let grime = Layer(vec3f(0.018, 0.013, 0.01), 0.9, 0.0, n, 1.0);
  out = mix_layer(out, grime, 0.85 * max(near, hollow_at(p, n, 0.008)));

  // 3. Hands: a place only the author knows, and how far round it they reach.
  let held = smoothstep(0.07, 0.03, distance(p, GRIP)) * smoothstep(-0.25, 0.2, big + 0.5 * fine);
  out.color = mix(out.color, vec3f(0.05, 0.03, 0.02), 0.7 * held);
  out.roughness = mix(out.roughness, 0.35, held);
  return out;
}
`;

export default file.model({ kind: "geometry", desc: { items: [
  // White: `paint` gives the colour, and this one's would tint the steel too.
  { name: "coat", input: { kind: "material", desc: { color: [1, 1, 1], roughness: 0.5 } } },
  { name: "steel", input: { kind: "material", desc: { color: [0.3, 0.28, 0.26], roughness: 0.55, metalness: 0.8 } } },
  { name: "bucket", input: { kind: "part", desc: { material: "coat", geometry: { kind: "sdfGeometry", desc: {
    code, min: [-0.165, -0.005, -0.155], max: [0.165, 0.365, 0.155], cell: 0.002, error: 0.0003, texels: 1024, beneath: "steel",
  } } } } },
] } });
