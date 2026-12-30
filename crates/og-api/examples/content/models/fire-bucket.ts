import { file } from "@origingame/engine/author";

// A painted steel bucket with chipped paint, worn edges, scratches, grime round
// its fittings and dirt where a hand takes it. One zone says where an
// `sdfGeometry` is worn, and what ages it is held to that zone.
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

// 5. Texels: half as many a metre for the inside and the underside, the rest for what is left.
fn texels_at(p: vec3f) -> f32 {
  let inside = length(p.xz) < 0.093 + 0.2 * p.y && p.y < 0.215;
  return select(1.0, 0.5, inside);
}

fn paint(p: vec3f, n: vec3f, under: Layer, beneath: Layer) -> Layer {
  let big = fbm3(p, 16.0, 4, 1u);
  let fine = fbm3(p, 170.0, 4, 2u);
  var coat = under;
  coat.color = vec3f(0.42, 0.02, 0.015);

  // 1. The zone, 0 to 1: metres from an edge, from what is fitted on and from the ground. far is noise wider than
  // a chip, 0.3 to 2: each reach times it, so the worn strip along an edge is broad here and thin there.
  let far = clamp(1.0 + 5.0 * fbm3(p, 9.0, 3, 3u), 0.3, 2.0);
  let edge = edge_at(p, n, 0.005 * far);
  let zone = max(edge, max(smoothstep(0.04 * far, 0.0, fittings(p)), smoothstep(0.05 * far, 0.0, p.y)));

  // 2. Chips and scratches: noise has to pass a bar, which the zone lowers, an edge most; out of it the noise is a third as strong.
  let chipped = smoothstep(0.0, 0.03, 0.4 * max(edge, 0.5 * zone) + (0.7 * big + 0.5 * fine) * mix(0.33, 1.0, zone) - 0.33);
  let scratched = smoothstep(0.2, 0.4, scratches(p, n, 0.04, 0.002, zone, 4u));
  var out = mix_layer(coat, beneath, max(chipped, scratched));

  // 3. Grime: round fittings by their own distance, its rim broken by noise; in a corner of the shape; in blots, times the zone.
  let near = smoothstep(0.02, 0.0, fittings(p) + 0.02 * big + 0.01 * fine) * step(pail(p), fittings(p));
  let blots = 0.7 * zone * smoothstep(0.0, 0.25, 0.5 * fine - big);
  let grime = Layer(vec3f(0.018, 0.013, 0.01), 0.9, 0.0, n, 1.0);
  out = mix_layer(out, grime, 0.85 * max(max(near, blots), hollow_at(p, n, 0.008)));

  // 4. Hands: a place only the author knows, and how far round it they reach.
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
