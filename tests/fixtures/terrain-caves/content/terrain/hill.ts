import { file } from "@origingame/engine/author";
import { SAMPLES, SIZE, carve, heights } from "../../lib/cave.ts";

// The hill with its caves cut out: the heightfield draws, collides and is
// walked everywhere but the cells the cave mesh replaces (the volume's
// hole mask). Grass where level, rock where steep.
const h = heights();
const cave = carve(h);

export default file.terrain({
  source: { kind: "heightfield", field: { columns: SAMPLES, rows: SAMPLES, heights: Array.from(h) }, holes: Array.from(cave.holes) },
  size: [SIZE, SIZE],
  process: { biomes: [{ layer: 0, slope: [0, 30] }, { layer: 1, slope: [30, 90] }] },
  layers: [
    { color: [0.3, 0.42, 0.2], roughness: 0.95 },
    { color: [0.46, 0.42, 0.36], roughness: 1, projectSlope: 45 },
  ],
});
