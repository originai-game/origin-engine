import { file, ref } from "@origingame/engine/author";

// The ground outside and the cave floor inside: the terrain (its holes
// left out) and the cave mesh, baked for one walking agent.
export default file.navmesh({
  agents: [{ radius: 0.4, height: 1.8, climb: 0.5, slope: 40 }],
  cellSize: 0.25,
  cellHeight: 0.1,
  tileSize: 32,
  bounds: { min: [-24, -4, -48], max: [24, 24, 24] },
  terrains: [{ terrain: ref("base/terrain/hill") }],
  models: [{ model: ref("base/models/cave") }],
});
