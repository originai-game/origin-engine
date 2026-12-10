import { file, ref } from "@origingame/engine/author";

// The shore outside the grotto and its floor inside: the island (its holes
// left out) and the grotto's rock, baked for one walking agent.
export default file.navmesh({
  agents: [{ radius: 0.4, height: 1.8, climb: 0.5, slope: 40 }],
  cellSize: 0.25,
  cellHeight: 0.1,
  tileSize: 32,
  bounds: { min: [-24, -2, 80], max: [8, 30, 132] },
  terrains: [{ terrain: ref("base/terrain/island") }],
  models: [{ model: ref("base/models/grotto") }],
});
