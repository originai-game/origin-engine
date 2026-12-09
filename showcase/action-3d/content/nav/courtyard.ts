import { file } from "@origingame/engine/author";

// The courtyard's walkable ground for the revenant: the flagstones inside the
// walls, minus the corner columns and braziers (src/courtyard.ts places the
// same solids; crates and barrels move, so the agent steers round them).
export default file.navmesh({
  agents: [{ radius: 0.45, height: 1.9, climb: 0.3, slope: 40 }],
  cellSize: 0.2,
  cellHeight: 0.05,
  tileSize: 48,
  bounds: { min: [-12, -1, -12], max: [12, 4, 12] },
  boxes: [
    { center: [0, -0.25, 0], size: [24, 0.5, 24] },
    // Columns.
    { center: [-9.2, 2.25, -9.2], size: [1.3, 4.5, 1.3] },
    { center: [9.2, 2.25, -9.2], size: [1.3, 4.5, 1.3] },
    { center: [-9.2, 2.25, 9.2], size: [1.3, 4.5, 1.3] },
    { center: [9.2, 2.25, 9.2], size: [1.3, 4.5, 1.3] },
    // Braziers.
    { center: [-8, 0.5, -8], size: [1.1, 1, 1.1] },
    { center: [8, 0.5, -8], size: [1.1, 1, 1.1] },
    { center: [-8, 0.5, 8], size: [1.1, 1, 1.1] },
    { center: [8, 0.5, 8], size: [1.1, 1, 1.1] },
  ],
});
