import { file } from "@origingame/engine/author";

// Baked valley navigation mesh matching the 32m x 28m ground, perimeter ridges, ruins columns and watchtower keep.
export default file.navmesh({
  agents: [{ radius: 0.45, height: 1.6, climb: 0.3, slope: 45 }],
  cellSize: 0.35,
  tileSize: 32,
  bounds: { min: [-16, -1, -14], max: [16, 4, 14] },
  boxes: [
    // Valley floor (top at y = 0).
    { center: [0, -0.15, 0], size: [32, 0.3, 28] },
    // Perimeter ridges.
    { center: [0, 1.2, -13.6], size: [32, 2.4, 0.8] },
    { center: [0, 1.2, 13.6], size: [32, 2.4, 0.8] },
    { center: [-15.6, 1.2, 0], size: [0.8, 2.4, 28] },
    { center: [15.6, 1.2, 0], size: [0.8, 2.4, 28] },
    // Ancient Ruins columns.
    { center: [-3.4, 1.8, -4.6], size: [0.9, 3.6, 0.9] },
    { center: [3.4, 1.8, -4.6], size: [0.9, 3.6, 0.9] },
    { center: [-3.4, 1.8, -9.2], size: [0.9, 3.6, 0.9] },
    { center: [3.4, 1.8, -9.2], size: [0.9, 3.6, 0.9] },
    // Watchtower keep.
    { center: [11.2, 2.6, 0.6], size: [3.1, 5.2, 2.6] },
  ],
});
