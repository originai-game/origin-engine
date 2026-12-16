import { ref } from "@origingame/engine/author";
import { procgen } from "@origingame/engine/generate";
import type { TerrainEditOp } from "@origingame/engine";
import { ASPHALT, ROAD, START, TURNTABLE } from "./circuit.ts";

const tex = (name: string) => ref(`base/textures/${name}`);

const hills = {
  size: { x: 160, y: 160 }, columns: 129, rows: 129, seed: 7,
  noise: { minHeight: 0, maxHeight: 6, octaves: 3, frequency: 1.5, gain: 0.4 },
};
const raw = procgen.heightmap(hills);
if (!raw.ok) throw new Error(raw.reason);
// START lies on a sample. The practice straight sits 10 cm above it.
const row = (START.z / hills.size.y + 0.5) * (hills.rows - 1);
const col = (START.x / hills.size.x + 0.5) * (hills.columns - 1);
const height = raw.value.heights[row * hills.columns + col]! + 0.1;
// Overlapping passes keep the run-off towards the barrier level too.
const straight: TerrainEditOp[] = [];
for (let y = ROAD.z0; y <= ROAD.z1; y += 5) {
  straight.push({ kind: "flatten", height, area: { kind: "circle", centre: { x: START.x, y }, radius: 8.4 }, falloff: 5.6 });
}
const points = [ROAD.z0, ROAD.z1].map(y => ({ x: START.x, y }));
const centre = { x: TURNTABLE.x, y: TURNTABLE.z };

export const makeHills = (race: readonly TerrainEditOp[] = []) => ({
  generate: {
    ...hills,
    stages: [
      { kind: "edit", edits: [
        ...straight,
        { kind: "paint", layer: 1, strength: 0.54, falloff: 2.4, area: { kind: "path", width: 11, points } },
        { kind: "paint", layer: ASPHALT, area: { kind: "path", width: 8.25, points }, falloff: 1.375 },
        { kind: "flatten", area: { kind: "circle", centre, radius: 6.5 }, falloff: 3.5 },
        { kind: "paint", layer: ASPHALT, area: { kind: "circle", centre, radius: 5.6 }, falloff: 2.4 },
        ...race,
      ] },
      { kind: "materials", breakup: { wavelength: 16, octaves: 4 }, rules: [
        { layer: 0, bands: [{ input: "height", max: 4.6, fade: 2, breakup: 1.2 }] },
        { layer: 1, weight: 0.48, bands: [{ input: "noise", min: 0.32, fade: 0.36 }] },
        { layer: 1, bands: [
          { input: "height", min: 5, fade: 2.2, breakup: 1.2 },
          { input: "slope", min: 6, fade: 5, breakup: 3 },
        ] },
      ] },
    ],
  },
  layers: [
    {
      albedo: tex("grass-diff"),
      normal: tex("grass-nor"),
      color: [0.21, 0.51, 0.37],
      roughness: 0.92,
      tile: 7,
      antiTiling: 0.65,
      macroTint: 0.45,
      macroRelief: 0.4,
    },
    {
      albedo: tex("gravel-diff"),
      normal: tex("gravel-nor"),
      color: [0.34, 0.63, 0.89],
      roughness: 0.94,
      tile: 6,
      antiTiling: 0.6,
      macroTint: 0.35,
      macroRelief: 0.35,
    },
    {
      albedo: tex("tarmac-diff"),
      normal: tex("asphalt-nor"),
      color: [0.88, 0.90, 0.94],
      roughness: 0.78,
      tile: 3.0,
      antiTiling: 0.45,
      macroTint: 0.42,
      macroRelief: 0.45,
      normalStrength: 1.4,
    },
  ],
} as const);
