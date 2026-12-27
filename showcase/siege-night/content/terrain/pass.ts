import { file, ref } from "@origingame/engine/author";
import { groundHeight, pass, TERRAIN } from "../../lib/ground.ts";

// The mountain pass before the gate: lib/ground.ts's heights, trampled mud on
// the field, cobbles in the bailey and along the road, rock where it is steep
// and snow on the heights.
const { size, columns } = TERRAIN;
const step = size / (columns - 1);
const heights = Array.from({ length: columns * columns }, (_, i) => groundHeight((i % columns) * step - size / 2, Math.floor(i / columns) * step - size / 2));

const rect = (x0: number, z0: number, x1: number, z1: number) => ({ kind: "polygon" as const, points: [{ x: x0, y: z0 }, { x: x1, y: z0 }, { x: x1, y: z1 }, { x: x0, y: z1 }] });

/** The pass and its walls, from before the gate to past the camp. */
const run = { kind: "polygon" as const, points: ([[-10, -62], [170, -62], [170, 62], [-10, 62]] as const).map(([a, c]) => { const p = pass(a, c); return { x: p.x, y: p.z }; }) };

export default file.terrain({
  source: { kind: "heightfield", field: { columns, rows: columns, heights } },
  generate: {
    size: { x: size, y: size }, columns, rows: columns, seed: 5,
    stages: [
      // Bedded rock where the camera comes near it; the far heights keep their ground.
      { kind: "cliffs", layer: 2, slope: 42, height: 9, step: 4, bed: 3.6, joint: 7, batter: 14, relief: 0.8, disorder: 0.45, fracture: 0.1, wear: 0, talus: 0.25, apron: 2, mask: { areas: [run, rect(-76, -80, 76, 20)] } },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 24, fade: 6, breakup: 4 }] },
        { layer: 2, bands: [{ input: "slope", min: 24, max: 90, fade: 6, breakup: 4 }] },
        { layer: 3, weight: 3, bands: [{ input: "height", min: 62, fade: 16, breakup: 10 }, { input: "slope", max: 46, fade: 10 }] },
      ] },
      { kind: "edit", edits: [
        { kind: "paint", layer: 1, falloff: 1.2, area: rect(-34, -3, 34, 36) },
        { kind: "paint", layer: 1, falloff: 2.2, area: { kind: "path", points: [{ x: 0, y: 0 }, { x: 0, y: -16 }, { x: 2, y: -30 }], width: 5 } },
      ] },
    ],
  },
  heightBlend: 0.35,
  layers: [
    { albedo: ref("base/textures/mud-diff"), normal: ref("base/textures/mud-nor"), tile: 3.2, roughness: 0.62, displacement: 0.09, normalStrength: 1.1, detail: 5, detailStrength: 0.35 },
    { albedo: ref("base/textures/cobble-diff"), normal: ref("base/textures/cobble-nor"), tile: 3, roughness: 0.7, displacement: 0.06, antiTiling: 0.4 },
    { albedo: ref("base/textures/rock-diff"), normal: ref("base/textures/rock-nor"), tile: 6, roughness: 0.85, triplanar: true, normalStrength: 1.2, antiTiling: 0.5, detail: 7, detailStrength: 0.4 },
    { color: [0.55, 0.6, 0.68], roughness: 0.75 },
  ],
});
