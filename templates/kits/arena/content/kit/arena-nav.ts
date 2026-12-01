import { file } from "@origingame/engine/author";

// Baked colosseum navmesh matching the sand floor, perimeter walls, and four pillars.
export default file.navmesh({
  agents: [{ radius: 0.45, height: 1.6, climb: 0.3, slope: 45 }],
  cellSize: 0.25,
  tileSize: 32,
  bounds: { min: [-10.5, -1, -8.5], max: [10.5, 3.5, 8.5] },
  boxes: [
    // Colosseum sand floor (top at y = 0).
    { center: [0, -0.15, 0], size: [20, 0.3, 16] },
    // Perimeter walls.
    { center: [0, 0.85, -8.1], size: [20.6, 1.7, 0.6] },
    { center: [0, 0.85, 8.1], size: [20.6, 1.7, 0.6] },
    { center: [-10.1, 0.85, 0], size: [0.6, 1.7, 16.6] },
    { center: [10.1, 0.85, 0], size: [0.6, 1.7, 16.6] },
    // Four symmetrical colosseum pillars.
    { center: [-4.8, 1.5, -3.6], size: [1.35, 3.0, 1.35] },
    { center: [4.8, 1.5, -3.6], size: [1.35, 3.0, 1.35] },
    { center: [-4.8, 1.5, 3.6], size: [1.35, 3.0, 1.35] },
    { center: [4.8, 1.5, 3.6], size: [1.35, 3.0, 1.35] },
  ],
});
