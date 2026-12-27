import { file } from "@origingame/engine/author";

// A 20-foot container about its middle, 6.06 m along z: corrugated steel, its paint worn to rust, between a frame of
// posts and rails. Its doors face aft (-z), where the lifeboat sees them.
const W = 2.44, H = 2.59, L = 6.06, POST = 0.16;
/** A corrugation: how deep it is, and how long one is. */
const DEEP = 0.07, PITCH = 0.28;
type V3 = [number, number, number];
const box = (width: number, height: number, depth: number) => ({ kind: "boxGeometry", desc: { width, height, depth } }) as const;
const at = (...position: V3) => ({ transform: { position } });
const both = [-1, 1];
const part = <G>(name: string, material: string, geometry: G, placements: ReturnType<typeof at>[]) =>
  ({ name, input: { kind: "part", desc: { material, geometry, placements } } }) as const;

/** A corrugated wall `wide` by `tall`: `place` puts what lies `x` along it, `y` up it and `out` of it. The paint runs along it and back, so it has no seam. */
function wall(wide: number, tall: number, place: (x: number, y: number, out: number) => V3) {
  const folds = Math.round(wide / PITCH);
  const positions: number[] = [], uvs: number[] = [], indices: number[] = [];
  for (let i = 0; i <= folds * 4; i++) {
    const share = (Math.floor(i / 4) + [0, 0.35, 0.5, 0.85][i % 4]!) / folds;
    const out = i % 4 < 2 ? 0 : -DEEP;
    const u = wide > 3 ? 1 - Math.abs(2 * share - 1) : share;
    for (const top of [0, 1]) {
      positions.push(...place((share - 0.5) * wide, (top - 0.5) * tall, out));
      uvs.push(u, 1 - top);
    }
    if (i > 0) indices.push(2 * i - 2, 2 * i, 2 * i - 1, 2 * i - 1, 2 * i, 2 * i + 1);
  }
  return { kind: "bufferGeometry", desc: { positions, uvs, indices, crease: 0.3 } } as const;
}

const IN = 0.03;
const HANDLES = [-0.82, -0.36, 0.36, 0.82];
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "paint", input: { kind: "material", desc: { map: "assets/textures/container.jpg", roughness: 0.7, stains: 0.5 } } },
      { name: "frame", input: { kind: "material", desc: { color: [0.13, 0.05, 0.025], roughness: 0.8, stains: 0.6 } } },
      { name: "zinc", input: { kind: "material", desc: { color: [0.42, 0.41, 0.38], roughness: 0.6, stains: 0.3 } } },
      { name: "rubber", input: { kind: "material", desc: { color: [0.012, 0.012, 0.012], roughness: 0.9 } } },
      part("starboard", "paint", wall(L, H, (x, y, out) => [W / 2 - IN + out, y, -x]), [at(0, 0, 0)]),
      part("port", "paint", wall(L, H, (x, y, out) => [-W / 2 + IN - out, y, x]), [at(0, 0, 0)]),
      part("roof", "paint", wall(L, W, (x, y, out) => [-y, H / 2 - IN + out, -x]), [at(0, 0, 0)]),
      part("front", "paint", wall(W, H, (x, y, out) => [x, y, L / 2 - IN + out]), [at(0, 0, 0)]),
      part("floor", "frame", box(W - 0.1, 0.08, L - 0.1), [at(0, -H / 2 + 0.08, 0)]),
      part("door", "paint", box((W - 2 * POST - 0.08) / 2, H - 2 * POST, 0.06), both.map((x) => at((x * (W - 2 * POST + 0.08)) / 4, 0, -L / 2 + 0.09))),
      part("door-seal", "rubber", box(W - 0.1, H - 0.1, 0.03), [at(0, 0, -L / 2 + 0.11)]),
      part("door-bars", "zinc", box(0.07, H - 0.22, 0.06), HANDLES.map((x) => at(x, 0, -L / 2 + 0.025))),
      part("bar-guides", "zinc", box(0.14, 0.07, 0.07), HANDLES.flatMap((x) => [-0.95, -0.4, 0.4, 0.95].map((y) => at(x, y, -L / 2 + 0.03)))),
      part("handles", "zinc", box(0.36, 0.05, 0.04), [-0.66, -0.2, 0.52, 0.98].map((x) => at(x - 0.16, -0.2, -L / 2))),
      part("posts", "frame", box(POST, H, POST), both.flatMap((x) => both.map((z) => at((x * (W - POST)) / 2, 0, (z * (L - POST)) / 2)))),
      part("long-rails", "frame", box(POST, POST, L), both.flatMap((x) => both.map((y) => at((x * (W - POST)) / 2, (y * (H - POST)) / 2, 0)))),
      part("end-rails", "frame", box(W, POST, POST), both.flatMap((y) => both.map((z) => at(0, (y * (H - POST)) / 2, (z * (L - POST)) / 2)))),
    ],
  },
});
