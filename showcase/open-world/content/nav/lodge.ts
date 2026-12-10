import { file, ref } from "@origingame/engine/author";

// The warden's lodge (the village's house on plot 6, its door nearest level
// with the ground before it) and the road there: the island and the village's
// buildings, their doors sealed and linked, baked for one walking agent.
export default file.navmesh({
  agents: [{ radius: 0.35, height: 1.8, climb: 0.4, slope: 40 }],
  cellSize: 0.2,
  cellHeight: 0.1,
  tileSize: 32,
  bounds: { min: [16, 30, -2], max: [56, 54, 36] },
  terrains: [{ terrain: ref("base/terrain/island") }],
  scene: ref("base/buildings/village"),
});
