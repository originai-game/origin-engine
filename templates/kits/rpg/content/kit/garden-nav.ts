import { file } from "@origingame/engine/author";

// Baked courtyard navigation mesh matching the 22m x 18m garden floor and perimeter walls.
export default file.navmesh({
  agents: [{ radius: 0.45, height: 1.6, climb: 0.3, slope: 45 }],
  cellSize: 0.3,
  tileSize: 32,
  bounds: { min: [-11, -1, -9], max: [11, 3.5, 9] },
  boxes: [
    // Courtyard floor (top at y = 0).
    { center: [0, -0.15, 0], size: [22, 0.3, 18] },
    // Perimeter walls.
    { center: [0, 0.6, -8.8], size: [22, 1.2, 0.5] },
    { center: [0, 0.6, 8.8], size: [22, 1.2, 0.5] },
    { center: [-10.8, 0.6, 0], size: [0.5, 1.2, 18] },
    { center: [10.8, 0.6, 0], size: [0.5, 1.2, 18] },
  ],
});
