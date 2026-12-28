import { file, ref } from "@origingame/engine/author";

// Two metres of a dry stone wall, along +Z: courses of field stones, no two of
// a size, each over a joint of the course below, about a core of small stuff
// that lets no light through.
// Also known as: stone wall, dry stone wall, field wall, garden wall.
const spot = (n: number) => { const s = Math.sin(n * 12.9898) * 43758.5453; return s - Math.floor(s) - 0.5; };
const lay = (courses: number[]) => courses.flatMap((c) => {
  const count = 5 + c % 3, top = c === 4;
  return Array.from({ length: count }, (_, i) => {
    const n = i + c * 37, half = (spot(n + 5) * 0.7 + (spot(n) > 0 ? Math.PI : 0)) / 2;
    return { transform: {
      position: [spot(n + 1) * 0.1, 0.06 + c * 0.19 + spot(n + 2) * 0.07, ((i + 0.5 + spot(n + 3) * 0.4) / count - 0.5) * 2] as [number, number, number],
      quaternion: [0, Math.sin(half), 0, Math.cos(half)] as [number, number, number, number],
      scale: [0.6 - c * 0.05, (top ? 0.24 : 0.33) + spot(n + 4) * 0.1, (3.1 + spot(n + 6)) / count] as [number, number, number],
    } };
  });
});
const stone = (seed: number) => ({ kind: "rockGeometry" as const, desc: { size: { x: 1, y: 1, z: 1 }, seed, detail: 2, physics: false } });

export default file.model({ kind: "geometry", desc: { items: [
  { name: "field-stone", input: { kind: "material", desc: { surface: ref("base/textures/rock") } } },
  { name: "core", input: { kind: "part", desc: { material: "field-stone", geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 0.85, depth: 2, tile: 1 } }, placements: [{ transform: { position: [0, 0.38, 0] } }] } } },
  { name: "even", input: { kind: "part", desc: { material: "field-stone", geometry: stone(3), placements: lay([0, 2, 4]) } } },
  { name: "odd", input: { kind: "part", desc: { material: "field-stone", geometry: stone(8), placements: lay([1, 3]) } } },
] } });
