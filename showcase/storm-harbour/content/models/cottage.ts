import { file } from "@origingame/engine/author";

// A harbour cottage, 9 by 6 m: limewashed walls, a slate roof, a chimney at
// either end and lamps lit behind the windows that face the water (+z).
const WALL = 3.2, RISE = 2.5, DEPTH = 6, LONG = 9;
const box = (width: number, height: number, depth: number) => ({ kind: "boxGeometry", desc: { width, height, depth } }) as const;
const at = (...position: [number, number, number]) => ({ transform: { position } });
const pitch = Math.atan2(RISE, DEPTH / 2);
const slope = (side: number) => ({ transform: { position: [0, WALL + RISE / 2 + 0.08, side * DEPTH / 4], quaternion: [Math.sin(side * pitch / 2), 0, 0, Math.cos(pitch / 2)] } }) as { transform: { position: [number, number, number]; quaternion: [number, number, number, number] } };
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "lime", input: { kind: "material", desc: { color: [0.5, 0.48, 0.43], roughness: 0.9, grime: 0.6, grimeColor: [0.16, 0.14, 0.1], grimeHeight: 1.6 } } },
      { name: "slate", input: { kind: "material", desc: { color: [0.05, 0.055, 0.065], roughness: 0.55 } } },
      { name: "wood", input: { kind: "material", desc: { color: [0.05, 0.1, 0.12], roughness: 0.6 } } },
      { name: "lit", input: { kind: "material", desc: { color: [0.02, 0.02, 0.02], roughness: 0.2, emissive: [1, 0.6, 0.26], emissiveIntensity: 0.006 } } },
      { name: "walls", input: { kind: "part", desc: { material: "lime", geometry: box(LONG, WALL + 1, DEPTH), placements: [at(0, (WALL - 1) / 2, 0)] } } },
      { name: "gables", input: { kind: "part", desc: { material: "lime", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.01, radiusBottom: DEPTH / 2, height: RISE, radialSegments: 4 } }, placements: [-1, 1].map((s) => at(s * (LONG / 2 - 1.6), WALL + RISE / 2, 0)) } } },
      { name: "roof", input: { kind: "part", desc: { material: "slate", geometry: box(LONG + 0.5, 0.16, Math.hypot(RISE, DEPTH / 2) + 0.35), placements: [slope(1), slope(-1)] } } },
      { name: "chimneys", input: { kind: "part", desc: { material: "lime", geometry: box(0.7, 1.6, 0.7), placements: [-1, 1].map((s) => at(s * (LONG / 2 - 0.5), WALL + RISE + 0.4, 0)) } } },
      { name: "windows", input: { kind: "part", desc: { material: "lit", geometry: box(0.9, 1.1, 0.08), placements: [-3, 1.6, 3.3].map((x) => at(x, 1.7, DEPTH / 2 + 0.02)) } } },
      { name: "door", input: { kind: "part", desc: { material: "wood", geometry: box(0.95, 2, 0.1), placements: [at(-0.8, 1, DEPTH / 2 + 0.02)] } } },
    ],
  },
});
