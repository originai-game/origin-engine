import { file } from "@origingame/engine/author";

// A 20-foot container about its middle, 6.06 m along z: corrugated steel between a frame of posts and rails, doors aft.
const W = 2.44, H = 2.59, L = 6.06, POST = 0.16;
type At = [number, number, number];
const box = (width: number, height: number, depth: number) => ({ kind: "boxGeometry", desc: { width, height, depth } }) as const;
const at = (...position: At) => ({ transform: { position } });
const each = (n: number, span: number) => Array.from({ length: n }, (_, i) => ((i + 0.5) / n - 0.5) * span);
const both = [-1, 1];
const part = (name: string, material: string, geometry: ReturnType<typeof box>, placements: ReturnType<typeof at>[]) =>
  ({ name, input: { kind: "part", desc: { material, geometry, placements } } }) as const;

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "paint", input: { kind: "material", desc: { color: [0.62, 0.6, 0.53], roughness: 0.55, stains: 0.7 } } },
      { name: "frame", input: { kind: "material", desc: { color: [0.36, 0.15, 0.07], roughness: 0.7, stains: 0.8 } } },
      part("skin", "paint", box(W - 0.1, H - 0.1, L - 0.1), [at(0, 0, 0)]),
      part("side-ribs", "paint", box(W - 0.02, H - 0.3, 0.12), each(21, L - 0.4).map((z) => at(0, 0, z))),
      part("roof-ribs", "paint", box(W - 0.3, H - 0.03, 0.14), each(21, L - 0.4).map((z) => at(0, 0, z))),
      part("end-ribs", "paint", box(0.12, H - 0.3, L / 2), each(8, W - 0.4).map((x) => at(x, 0, L / 4 - 0.02))),
      part("posts", "frame", box(POST, H, POST), both.flatMap((x) => both.map((z) => at((x * (W - POST)) / 2, 0, (z * (L - POST)) / 2)))),
      part("long-rails", "frame", box(POST, POST, L), both.flatMap((x) => both.map((y) => at((x * (W - POST)) / 2, (y * (H - POST)) / 2, 0)))),
      part("end-rails", "frame", box(W, POST, POST), both.flatMap((y) => both.map((z) => at(0, (y * (H - POST)) / 2, (z * (L - POST)) / 2)))),
      part("door-bars", "frame", box(0.05, H - 0.2, 0.06), [-0.8, -0.35, 0.35, 0.8].map((x) => at(x, 0, -L / 2 + 0.03))),
    ],
  },
});
