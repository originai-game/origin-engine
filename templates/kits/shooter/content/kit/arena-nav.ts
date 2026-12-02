import { file } from "@origingame/engine/author";

// Baked arena navigation mesh matching the deck, perimeter walls and all four cover blocks.
export default file.navmesh({
  agents: [{ radius: 0.45, height: 1.5, climb: 0.3, slope: 45 }],
  cellSize: 0.25,
  tileSize: 32,
  bounds: { min: [-11, -1, -9], max: [11, 3, 9] },
  boxes: [
    // Arena deck floor (top at y = 0).
    { center: [0, -0.15, 0], size: [22, 0.3, 18] },
    // Perimeter walls (west, east, north, south).
    { center: [-10.8, 0.7, 0], size: [0.4, 1.4, 18] },
    { center: [10.8, 0.7, 0], size: [0.4, 1.4, 18] },
    { center: [0, 0.7, -8.8], size: [21.2, 1.4, 0.4] },
    { center: [0, 0.7, 8.8], size: [21.2, 1.4, 0.4] },
    // Tactical cover obstacles (cover-0..3).
    { center: [-4.0, 0.65, 1.6], size: [2.6, 1.3, 0.75] },
    { center: [4.0, 0.65, 1.6], size: [2.6, 1.3, 0.75] },
    { center: [-3.2, 0.65, -2.8], size: [2.6, 1.3, 0.75] },
    { center: [3.2, 0.65, -2.8], size: [2.6, 1.3, 0.75] },
  ],
});
