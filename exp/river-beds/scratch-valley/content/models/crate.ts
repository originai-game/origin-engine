import { file } from "@origingame/engine/author";

// A shipping crate 0.8 m each way, nailed together as one is: four boards a
// side with gaps between them over a dark inside, battens round the edges and
// one across each side. Two woods, so that no two neighbours are one tone,
// dirty towards the ground and stained where water ran.
const size = 0.8, thick = 0.022, batten = 0.09, boards = 4;
const wood = (color: [number, number, number]) => ({ color, roughness: 0.85, grime: 0.55, grimeHeight: 0.25, grimeColor: [0.05, 0.04, 0.03] as [number, number, number], stains: 0.4 });
const turn = (axis: "x" | "y", degrees: number): [number, number, number, number] => {
  const half = degrees * Math.PI / 360;
  return axis === "x" ? [Math.sin(half), 0, 0, Math.cos(half)] : [0, Math.sin(half), 0, Math.cos(half)];
};
// The six sides: each a turn of the one facing +Z.
const sides = [turn("y", 0), turn("y", 90), turn("y", 180), turn("y", 270), turn("x", 90), turn("x", -90)];
const pitch = size / boards;
const box = (width: number, height: number, depth: number) => ({ kind: "boxGeometry" as const, desc: { width, height, depth, tile: 0.8 } });
// A piece on every side, at x and y of it and so far out from the crate's middle.
const every = (x: number, y: number, out: number) => sides.map((q) => {
  const [a, b, , w] = q;
  // (x, y, out) turned by q, a turn about x or y alone.
  const at: [number, number, number] = a === 0
    ? [x * (1 - 2 * b * b) + out * 2 * b * w, y, out * (1 - 2 * b * b) - x * 2 * b * w]
    : [x, y * (1 - 2 * a * a) - out * 2 * a * w, y * 2 * a * w + out * (1 - 2 * a * a)];
  return { transform: { position: at, quaternion: q } };
});
const board = (i: number) => every(0, (i + 0.5) * pitch - size / 2, size / 2 - 1.5 * thick);

export default file.model({ kind: "geometry", desc: { items: [
  { name: "pale", input: { kind: "material", desc: wood([0.36, 0.25, 0.14]) } },
  { name: "brown", input: { kind: "material", desc: wood([0.27, 0.175, 0.095]) } },
  { name: "dark", input: { kind: "material", desc: { color: [0.02, 0.015, 0.01], roughness: 1 } } },
  { name: "inside", input: { kind: "part", desc: { material: "dark", geometry: box(size - 4 * thick, size - 4 * thick, size - 4 * thick) } } },
  { name: "boards", input: { kind: "part", desc: { material: "pale", geometry: box(size - 2 * thick, pitch - 0.008, thick), placements: [...board(0), ...board(2)] } } },
  { name: "boards-between", input: { kind: "part", desc: { material: "brown", geometry: box(size - 2 * thick, pitch - 0.011, thick), placements: [...board(1), ...board(3)] } } },
  { name: "rails", input: { kind: "part", desc: { material: "brown", geometry: box(size, batten, thick), placements: [...every(0, (size - batten) / 2, (size - thick) / 2), ...every(0, (batten - size) / 2, (size - thick) / 2)] } } },
  { name: "posts", input: { kind: "part", desc: { material: "pale", geometry: box(batten, size - 2 * batten, thick), placements: [...every((size - batten) / 2, 0, (size - thick) / 2), ...every((batten - size) / 2, 0, (size - thick) / 2), ...every(0, 0, (size - thick) / 2)] } } },
] } });
