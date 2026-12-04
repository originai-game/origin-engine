import { file } from "@origingame/engine/author";

// The courtyard's walkable ground for the revenants: the cobbles inside the
// walls, minus the colonnade's columns and the braziers (src/courtyard.ts
// places the same solids; crates and barrels move, so the agents steer round
// them instead).
export default file.navmesh({
  agents: [{ radius: 0.45, height: 1.9, climb: 0.3, slope: 40 }],
  cellSize: 0.2,
  tileSize: 48,
  bounds: { min: [-12, -1, -12], max: [12, 4, 12] },
  boxes: [
    { center: [0, -0.25, 0], size: [22, 0.5, 22] },
    // Columns.
    { center: [-6.5, 2, -6], size: [1.3, 4, 1.3] },
    { center: [-6.5, 2, 0], size: [1.3, 4, 1.3] },
    { center: [-6.5, 2, 6], size: [1.3, 4, 1.3] },
    { center: [6.5, 2, -6], size: [1.3, 4, 1.3] },
    { center: [6.5, 2, 0], size: [1.3, 4, 1.3] },
    { center: [6.5, 2, 6], size: [1.3, 4, 1.3] },
    // Braziers.
    { center: [-3.2, 0.5, -7.8], size: [1.1, 1, 1.1] },
    { center: [3.2, 0.5, -7.8], size: [1.1, 1, 1.1] },
    { center: [-9, 0.5, 8.6], size: [1.1, 1, 1.1] },
    { center: [9, 0.5, 8.6], size: [1.1, 1, 1.1] },
  ],
});
