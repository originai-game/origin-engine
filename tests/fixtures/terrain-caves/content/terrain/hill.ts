import { file } from "@origingame/engine/author";
import { SAMPLES, SIZE, carve, heights } from "../../lib/cave.ts";

// The hill (lib/cave.ts's recipe) with its caves cut out: the heightfield
// draws, collides and is walked everywhere but the cells the cave mesh
// replaces (the volume's hole mask). Grass where level, rock where steep,
// the edge broken up by noise; grass is surface-only, so the cave's floor
// and walls are rock.
const h = heights();
const cave = carve(h);

export default file.terrain({
  source: { kind: "heightfield", field: { columns: SAMPLES, rows: SAMPLES, heights: Array.from(h) }, holes: Array.from(cave.holes) },
  generate: {
    size: { x: SIZE, y: SIZE }, columns: SAMPLES, rows: SAMPLES,
    stages: [
      { kind: "materials", breakup: { wavelength: 12 }, rules: [
        { layer: 0, bands: [{ input: "slope", max: 30, fade: 4, breakup: 5 }] },
        { layer: 1, bands: [{ input: "slope", min: 30, max: 90, fade: 4, breakup: 5 }] },
      ] },
    ],
  },
  layers: [
    { color: [0.08, 0.12, 0.045], roughness: 0.95, surfaceOnly: true },
    { color: [0.2, 0.18, 0.15], roughness: 1, projectSlope: 45 },
  ],
});
