import { file, ref } from "@origingame/engine/author";

// Where the town's people walk: its pavements, its streets (area 1, dearer,
// so they cross rather than walk along them) and the ground between houses.
const box = (center: [number, number, number], size: [number, number, number]) => ({ center, size });
export default file.navmesh({
  scene: ref("base/districts/town"),
  agents: [{ radius: 0.3, height: 1.8, climb: 0.3, slope: 40 }],
  cellSize: 0.15, cellHeight: 0.05, tileSize: 64,
  bounds: { min: [-130, -1, -92], max: [130, 3, 92] },
  boxes: [box([0, -0.5, 0], [260, 1, 184])],
  areas: [
    ...[-62, 0, 62].map((z) => ({ id: 1, shape: { kind: "box" as const, center: [0, 0, z] as [number, number, number], size: [260, 1, 6.8] as [number, number, number] } })),
    ...[-100, -35, 35, 100].map((x) => ({ id: 1, shape: { kind: "box" as const, center: [x, 0, 0] as [number, number, number], size: [6.8, 1, 184] as [number, number, number] } })),
  ],
});
